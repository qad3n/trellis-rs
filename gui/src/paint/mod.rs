use crate::context::Id;
use crate::pictures::{Picture, Pictures, Source};
use crate::text::{Face, FontSet};
use crate::theme::style::ShadeStyle;
pub use metrics::BoxMetrics;
pub(crate) use tape::{Snapshot, Tape, Touch};
use trellis_core::math::{Color, Rect, arcPoints};
use trellis_core::{FxHashMap, Vec2};
use trellis_render::{DrawList, Form, Sprite, Textures};

mod boxes;
mod frames;
pub mod grid;
mod metrics;
mod tape;

// draw order from back to front, each layer records on its own and flushes in this order
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    #[default]
    Background,
    Panels,
    Windows,
    Popups,
    Tooltips,
    Modals,
    // cursor drawn by host
    Pointer,
}

// a layer and the stacking depth inside it, floating windows and popups sort by depth within their layer
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Plane {
    pub m_layer: Layer,
    pub m_depth: u32,
}

const LAYERS: [Layer; 7] =
    [Layer::Background, Layer::Panels, Layer::Windows, Layer::Popups, Layer::Tooltips, Layer::Modals, Layer::Pointer];

// furthest an arc chord strays from the true curve in device pixels, the imgui default
const ARC_ERROR: f32 = 0.3;
// furthest a widget paints past its rect
const GLOW_REACH: f32 = 32.0;
// arrow barb lean in radians
const BARB: f32 = 0.5;

// recorded shapes are in device pixels with snapping already done
#[derive(Clone, Debug)]
enum Shape {
    Empty,
    Fill { rect: Rect, color: Color },
    Soft { rect: Rect, radius: f32, border: f32, color: Color },
    Line { from: Vec2, to: Vec2, thickness: f32, color: Color },
    Path { points: Vec<Vec2>, thickness: f32, color: Color, closed: bool },
    Text { text: String, face: Face, size: f32, position: Vec2, color: Color, wrap: Option<f32>, form: Form },
    Sprite { sprite: Sprite, rect: Rect, tint: Color },
    // a picture file turned into a sprite at flush where the gpu is at hand
    Picture { picture: Picture, rect: Rect, tint: Color },
    Gradient { rect: Rect, colors: [Color; 4] },
    // icon characters blended from top to foot of rect
    Art { text: String, size: f32, position: Vec2, rect: Rect, colors: [Color; 2] },
}

#[derive(Clone, Debug)]
struct Command {
    m_shape: Shape,
    m_clip: Option<Rect>,
    m_depth: u32,
}

// a reserved spot in a layer filled once its size is known, such as a group background
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    m_layer: Layer,
    m_index: usize,
}

// takes logical units, snaps them on the device grid and records device pixels per layer
#[derive(Debug)]
pub struct Painter {
    m_commands: [Vec<Command>; LAYERS.len()],
    m_clips: [Vec<Rect>; LAYERS.len()],
    m_deep: [bool; LAYERS.len()],
    m_layer: Layer,
    m_depth: u32,
    m_alpha: f32,
    // share of alpha from disabled controls
    m_dim: f32,
    m_scale: f32,
    // share of the scale that glyph sizes carry themselves
    m_zoom: f32,
    m_shade: ShadeStyle,
    m_origins: Vec<Vec2>,
    m_unsnapped: u32,
    // last frame's shapes in recorded order so a surface that stops drawing can fade out from them
    m_previous: [Vec<Command>; LAYERS.len()],
    m_tapes: FxHashMap<Id, Tape>,
    m_lastTapes: FxHashMap<Id, Tape>,
    m_order: Vec<usize>,
}

impl Painter {
    pub fn new() -> Self {
        Self {
            m_commands: std::array::from_fn(|_| Vec::new()),
            m_clips: std::array::from_fn(|_| Vec::new()),
            m_deep: [false; LAYERS.len()],
            m_layer: Layer::Panels,
            m_depth: 0,
            m_alpha: 1.0,
            m_dim: 1.0,
            m_scale: 1.0,
            m_zoom: 1.0,
            m_shade: ShadeStyle::default(),
            m_origins: Vec::new(),
            m_unsnapped: 0,
            m_previous: std::array::from_fn(|_| Vec::new()),
            m_tapes: FxHashMap::default(),
            m_lastTapes: FxHashMap::default(),
            m_order: Vec::new(),
        }
    }

    pub fn scale(&self) -> f32 { self.m_scale }

    pub(crate) fn shading(&self) -> ShadeStyle { self.m_shade }

    pub(crate) fn setShading(&mut self, shade: ShadeStyle) { self.m_shade = shade; }

    pub(crate) fn setScale(&mut self, scale: f32) { self.m_scale = scale; }

    // places in logical units keep their spot on the device
    pub(crate) fn rescale(&mut self, factor: f32) {
        self.m_scale *= factor;
        self.m_zoom *= factor;

        for clip in self.m_clips.iter_mut().flatten() {
            *clip = clip.scaled(1.0 / factor);
        }

        for origin in &mut self.m_origins {
            *origin /= factor;
        }
    }

    pub fn layer(&self) -> Layer { self.m_layer }

    // returns the layer it replaced so a scope can put it back
    pub fn setLayer(&mut self, layer: Layer) -> Layer {
        let previous: Layer = self.layer();

        self.m_layer = layer;
        previous
    }

    pub fn depth(&self) -> u32 { self.m_depth }

    // returns the depth it replaced, shapes at a greater depth draw above the rest of their layer
    pub fn setDepth(&mut self, depth: u32) -> u32 { std::mem::replace(&mut self.m_depth, depth) }

    pub fn plane(&self) -> Plane { Plane { m_layer: self.m_layer, m_depth: self.m_depth } }

    pub fn alpha(&self) -> f32 { self.m_alpha }

    pub fn setAlpha(&mut self, alpha: f32) -> f32 {
        let previous: f32 = self.alpha();

        self.m_alpha = alpha;
        previous
    }

    pub(crate) fn dim(&self) -> f32 { self.m_dim }

    // return previous dim and scale alpha along
    pub(crate) fn setDim(&mut self, dim: f32) -> f32 {
        if self.m_dim > 0.0 {
            self.m_alpha *= dim / self.m_dim;
        }
        std::mem::replace(&mut self.m_dim, dim)
    }

    // draw at full strength while disabled
    pub(crate) fn undimmed(&mut self, draw: impl FnOnce(&mut Self)) {
        let (alpha, dim): (f32, f32) = (self.m_alpha, self.setDim(1.0));

        draw(self);

        (self.m_alpha, self.m_dim) = (alpha, dim);
    }

    // where local coordinates start, such as a scrolled view, and the phase snapping follows
    pub fn origin(&self) -> Vec2 { self.m_origins.last().copied().unwrap_or(Vec2::ZERO) }

    pub fn pushOrigin(&mut self, offset: Vec2) {
        let origin: Vec2 = self.origin() + offset;
        self.m_origins.push(origin);
    }

    pub fn popOrigin(&mut self) {
        if self.m_origins.pop().is_none() {
            tracing::warn!("origin pop without a push");
        }
    }

    // for animated or sub pixel motion, shapes keep their place and strokes draw feathered
    pub fn pushUnsnapped(&mut self) { self.m_unsnapped += 1; }

    pub fn popUnsnapped(&mut self) {
        if self.m_unsnapped == 0 {
            tracing::warn!("unsnapped pop without a push");
            return;
        }
        self.m_unsnapped -= 1;
    }

    pub fn snapping(&self) -> bool { self.m_unsnapped == 0 }

    // the current clip in window logical units
    pub fn clip(&self) -> Option<Rect> { self.m_clips[self.layer() as usize].last().copied() }

    // rect in clip or close enough for its glow to show
    pub(crate) fn near(&self, rect: Rect) -> bool {
        let absolute: Rect = rect.translated(self.origin());
        self.clip().is_none_or(|clip| clip.inset(-GLOW_REACH).intersects(&absolute))
    }

    pub fn pushClip(&mut self, rect: Rect) {
        let absolute: Rect = rect.translated(self.origin());
        let clipped: Rect = match self.clip() {
            Some(parent) => parent.intersection(&absolute),
            None => absolute,
        };
        self.m_clips[self.layer() as usize].push(clipped);
    }

    // a clip that ignores the ones around it
    pub(crate) fn pushOpenClip(&mut self, rect: Rect) { self.m_clips[self.layer() as usize].push(rect); }

    pub fn popClip(&mut self) {
        if self.m_clips[self.layer() as usize].pop().is_none() {
            tracing::warn!(layer = ?self.layer(), "clip pop without a push");
        }
    }

    // the rect with its edges on the device grid, or as is while unsnapped
    pub fn snap(&self, rect: Rect) -> Rect {
        if !self.snapping() {
            return rect;
        }

        grid::snapRect(rect, self.m_scale, self.origin())
    }

    // side of art drawn on own pixel grid
    pub(crate) fn art(&self, size: f32) -> f32 { grid::snapArt(size, self.m_scale) }

    // thickness in whole device pixels
    pub fn whole(&self, size: f32) -> f32 {
        if self.snapping() {
            grid::snapSize(size, self.m_scale)
        } else {
            size
        }
    }

    // small mark with equal pixels on every row
    pub fn fixed(&self, rect: Rect) -> Rect {
        if !self.snapping() {
            return rect;
        }

        grid::snapFixed(rect, self.m_scale, self.origin())
    }

    // snapped outer rect and border
    pub fn metrics(&self, rect: Rect, border: f32) -> BoxMetrics {
        BoxMetrics::measure(self.snap(rect), border, self.m_scale)
    }

    pub fn rect(&mut self, rect: Rect, color: Color) {
        let snapped: Rect = self.snap(rect);
        self.fill(snapped, color);
    }

    // a border inside the rect edge in whole device pixels
    pub fn border(&mut self, rect: Rect, thickness: f32, color: Color) {
        let metrics: BoxMetrics = self.metrics(rect, thickness);
        if metrics.empty() || metrics.m_border <= 0.0 {
            return;
        }

        if !self.snapping() {
            self.soft(metrics.m_outer, 0.0, metrics.m_border, color);
            return;
        }

        let (outer, edge): (Rect, f32) = (metrics.m_outer, metrics.m_border);
        let side: f32 = (outer.h - edge * 2.0).max(0.0);

        self.fill(Rect::new(outer.x, outer.y, outer.w, edge), color);
        self.fill(Rect::new(outer.x, outer.bottom() - edge, outer.w, edge), color);
        self.fill(Rect::new(outer.x, outer.y + edge, edge, side), color);
        self.fill(Rect::new(outer.right() - edge, outer.y + edge, edge, side), color);
    }

    // a hairline, separator or accent bar as a band of whole device pixels across its short side
    pub fn stroke(&mut self, rect: Rect, color: Color) {
        if rect.w <= 0.0 || rect.h <= 0.0 || color.m_a <= 0.0 {
            return;
        }

        if self.snapping() {
            let band: Rect = grid::snapStroke(rect, self.m_scale, self.origin());
            self.fill(band, color);
            return;
        }

        let (band, alpha): (Rect, f32) = feathered(rect, self.m_scale);
        self.soft(band, 0.0, 0.0, color.withAlpha(color.m_a * alpha));
    }

    pub fn hline(&mut self, left: f32, right: f32, y: f32, thickness: f32, color: Color) {
        self.stroke(Rect::new(left.min(right), y - thickness * 0.5, (right - left).abs(), thickness), color);
    }

    pub fn vline(&mut self, x: f32, top: f32, bottom: f32, thickness: f32, color: Color) {
        self.stroke(Rect::new(x - thickness * 0.5, top.min(bottom), thickness, (bottom - top).abs()), color);
    }

    // axis aligned lines become snapped strokes, slanted ones draw with a one pixel fade
    pub fn line(&mut self, from: Vec2, to: Vec2, thickness: f32, color: Color) {
        if from.y == to.y {
            self.hline(from.x, to.x, from.y, thickness, color);
            return;
        }

        if from.x == to.x {
            self.vline(from.x, from.y, to.y, thickness, color);
            return;
        }

        let (from, to): (Vec2, Vec2) = (self.device(from), self.device(to));
        let thickness: f32 = thickness * self.m_scale;
        let color: Color = self.faded(color);
        self.push(Shape::Line { from, to, thickness, color });
    }

    // a line with an open head at its end, head the length of each barb
    pub fn arrow(&mut self, from: Vec2, to: Vec2, head: f32, thickness: f32, color: Color) {
        self.line(from, to, thickness, color);

        let back: Vec2 = (from - to).normalize_or_zero() * head;
        let barbs: [Vec2; 3] =
            [to + Vec2::from_angle(BARB).rotate(back), to, to + Vec2::from_angle(-BARB).rotate(back)];
        self.polyline(&barbs, thickness, color, false);
    }

    pub fn polyline(&mut self, points: &[Vec2], thickness: f32, color: Color, closed: bool) {
        let points: Vec<Vec2> = points.iter().map(|point| self.device(*point)).collect();
        let thickness: f32 = thickness * self.m_scale;
        let color: Color = self.faded(color);
        self.push(Shape::Path { points, thickness, color, closed });
    }

    // filled circle with analytic edge
    pub fn disc(&mut self, center: Vec2, radius: f32, color: Color) {
        let square: Rect = self.circle(center, radius);
        if square.w <= 0.0 {
            return;
        }

        self.soft(square, square.w * 0.5, 0.0, color);
    }

    // a circle outline inside the radius in whole device pixels while snapping
    pub fn ring(&mut self, center: Vec2, radius: f32, thickness: f32, color: Color) {
        let square: Rect = self.circle(center, radius);
        let edge: f32 = if self.snapping() {
            grid::snapSize(thickness, self.m_scale)
        } else {
            thickness
        };
        if square.w <= 0.0 || edge <= 0.0 {
            return;
        }

        self.soft(square, square.w * 0.5, edge.min(square.w * 0.5), color);
    }

    // a stroked arc from start turning by sweep, radians with y down, chords kept within a third of a pixel
    pub fn arc(&mut self, center: Vec2, radius: f32, start: f32, sweep: f32, thickness: f32, color: Color) {
        let error: f32 = ARC_ERROR / self.m_scale.max(f32::EPSILON);
        let points: Vec<Vec2> = arcPoints(center, radius, start, sweep, error);
        self.polyline(&points, thickness, color, false);
    }

    // a solid triangle, drawn as a stroke as wide as its middle is deep
    pub fn triangle(&mut self, corners: [Vec2; 3], color: Color) {
        let [first, second, third]: [Vec2; 3] = corners;
        let sides: [f32; 3] = [(second - third).length(), (third - first).length(), (first - second).length()];
        let around: f32 = sides.iter().sum();
        if around <= 0.0 {
            return;
        }

        let center: Vec2 = (first * sides[0] + second * sides[1] + third * sides[2]) / around;
        let depth: f32 = (second - first).perp_dot(third - first).abs() / around;
        let middle: [Vec2; 3] = corners.map(|corner| center.lerp(corner, 0.5));
        self.polyline(&middle, depth, color, true);
    }

    // a rect whose corner colours blend across it, corners clockwise from the top left
    pub fn gradient(&mut self, rect: Rect, colors: [Color; 4]) {
        let rect: Rect = self.deviceRect(self.snap(rect));
        if rect.w <= 0.0 || rect.h <= 0.0 {
            return;
        }

        let colors: [Color; 4] = colors.map(|color| self.faded(color));
        self.push(Shape::Gradient { rect, colors });
    }

    pub fn text(&mut self, position: Vec2, face: Face, size: f32, text: &str, color: Color) {
        self.glyphs(position, face, size, text, color, None);
    }

    // layer of icon font art in square slot, colours at top and foot
    pub(crate) fn stamp(&mut self, position: Vec2, slot: Rect, text: &str, colors: [Color; 2]) {
        let device: Vec2 = self.device(position);
        let position: Vec2 = Vec2::new(grid::roundHalfUp(device.x), grid::roundHalfUp(device.y));
        let rect: Rect = self.deviceRect(slot);
        let colors: [Color; 2] = colors.map(|color| self.faded(color));
        self.push(Shape::Art { text: text.to_string(), size: slot.w * self.m_zoom, position, rect, colors });
    }

    // text leaning to the right
    pub(crate) fn textSlanted(&mut self, position: Vec2, face: Face, size: f32, text: &str, color: Color) {
        self.formed(position, face, size, text, color, Form::Slanted);
    }

    // text over an edge one device pixel wide on every side
    pub fn textEdged(&mut self, position: Vec2, face: Face, size: f32, text: &str, color: Color, edge: Color) {
        self.formed(position, face, size, text, edge, Form::Edge);

        self.glyphs(position, face, size, text, color, None);
    }

    fn formed(&mut self, position: Vec2, face: Face, size: f32, text: &str, color: Color, shape: Form) {
        self.glyphs(position, face, size, text, color, None);

        let layer: usize = self.layer() as usize;
        if let Some(Command { m_shape: Shape::Text { form, .. }, .. }) = self.m_commands[layer].last_mut() {
            *form = shape;
        }
    }

    // a shadow one device pixel down and right drawn under the text
    pub fn textShadowed(&mut self, position: Vec2, face: Face, size: f32, text: &str, color: Color, shadow: Color) {
        let offset: f32 = 1.0 / self.m_scale.max(f32::EPSILON);
        self.glyphs(position + Vec2::splat(offset), face, size, text, shadow, None);
        self.glyphs(position, face, size, text, color, None);
    }

    pub fn textWrapped(&mut self, position: Vec2, face: Face, size: f32, width: f32, text: &str, color: Color) {
        self.glyphs(position, face, size, text, color, Some(width));
    }

    // a loaded sprite, or a picture file by path relative to the project root with an optional region or frame
    pub fn sprite(&mut self, source: impl Into<Source>, rect: Rect, tint: Color) {
        let rect: Rect = self.deviceRect(self.snap(rect));
        let tint: Color = self.faded(tint);
        let shape: Shape = match source.into() {
            Source::Sprite(sprite) => Shape::Sprite { sprite, rect, tint },
            Source::Picture(picture) => Shape::Picture { picture, rect, tint },
        };
        self.push(shape);
    }

    // a sprite cut in nine by a border in its own pixels, corners keep their size times the scale while the edges and
    // the middle stretch over the rect, the way games frame windows
    pub fn nine(&mut self, sprite: Sprite, rect: Rect, border: f32, scale: f32, tint: Color) {
        let half: f32 = 0.5;
        let size: Vec2 = sprite.m_size;
        let cut: f32 = border.clamp(0.0, size.x.min(size.y) * half);
        let edge: f32 = (cut * scale).min(rect.w.min(rect.h) * half);
        let sourceX: [f32; 4] = [0.0, cut, size.x - cut, size.x];
        let sourceY: [f32; 4] = [0.0, cut, size.y - cut, size.y];
        let placedX: [f32; 4] = [rect.x, rect.x + edge, rect.right() - edge, rect.right()];
        let placedY: [f32; 4] = [rect.y, rect.y + edge, rect.bottom() - edge, rect.bottom()];
        for row in 0..3 {
            for column in 0..3 {
                let source: Rect = Rect::new(
                    sourceX[column],
                    sourceY[row],
                    sourceX[column + 1] - sourceX[column],
                    sourceY[row + 1] - sourceY[row],
                );
                let placed: Rect = Rect::new(
                    placedX[column],
                    placedY[row],
                    placedX[column + 1] - placedX[column],
                    placedY[row + 1] - placedY[row],
                );
                let empty: bool = source.w <= 0.0 || source.h <= 0.0 || placed.w <= 0.0 || placed.h <= 0.0;
                if empty {
                    continue;
                }

                self.sprite(sprite.sub(source), placed, tint);
            }
        }
    }

    pub fn reserve(&mut self) -> Mark {
        let layer: Layer = self.layer();
        let index: usize = self.m_commands[layer as usize].len();

        self.push(Shape::Empty);
        Mark { m_layer: layer, m_index: index }
    }

    // draws into a reserved spot so the shapes land behind what was recorded after it
    pub fn fillMark(&mut self, mark: Mark, draw: impl FnOnce(&mut Self)) {
        let previous: Layer = self.setLayer(mark.m_layer);
        let commands: &[Command] = &self.m_commands[mark.m_layer as usize];
        let start: usize = commands.len();
        let reserved: bool = matches!(commands.get(mark.m_index), Some(Command { m_shape: Shape::Empty, .. }));

        draw(self);

        self.setLayer(previous);

        if !reserved {
            tracing::warn!(layer = ?mark.m_layer, index = mark.m_index, "fill on a mark that is not reserved");
            return;
        }

        let layer: &mut Vec<Command> = &mut self.m_commands[mark.m_layer as usize];
        let added: Vec<Command> = layer.drain(start..).collect();
        let grown: usize = added.len().saturating_sub(1);

        layer.splice(mark.m_index..=mark.m_index, added);

        self.shiftTapes(mark.m_layer, mark.m_index, grown);
    }

    pub(crate) fn clear(&mut self) {
        self.keep();

        for commands in &mut self.m_commands {
            commands.clear();
        }

        let open: usize = self.m_clips.iter().map(Vec::len).sum::<usize>() + self.m_origins.len();
        if open > 0 || self.m_unsnapped > 0 {
            tracing::warn!(open, unsnapped = self.m_unsnapped, "painter scopes left open at frame end");
        }

        for clips in &mut self.m_clips {
            clips.clear();
        }
        self.m_origins.clear();

        self.m_unsnapped = 0;
        self.m_zoom = 1.0;
        self.m_deep = [false; LAYERS.len()];
        self.m_layer = Layer::Panels;
        self.m_depth = 0;
        self.m_alpha = 1.0;
        self.m_dim = 1.0;
    }

    // turns recorded picture files into sprites, a picture that fails to load draws nothing
    pub(crate) fn resolve(&mut self, pictures: &mut Pictures, gpu: &mut dyn Textures) {
        for command in self.m_commands.iter_mut().flatten() {
            let Shape::Picture { picture, rect, tint } = &command.m_shape else {
                continue;
            };

            command.m_shape = match pictures.sprite(gpu, picture) {
                Some(sprite) => Shape::Sprite { sprite, rect: *rect, tint: *tint },
                None => Shape::Empty,
            };
        }
    }

    pub(crate) fn flush(&mut self, list: &mut DrawList, fonts: &mut FontSet) {
        for layer in LAYERS {
            // sorted through indices so the recorded order stays for next frame's snapshots
            let commands: &[Command] = &self.m_commands[layer as usize];

            self.m_order.clear();
            self.m_order.extend(0..commands.len());
            if self.m_deep[layer as usize] {
                self.m_order.sort_by_key(|index| commands[*index].m_depth);
            }

            let mut current: Option<Rect> = None;
            for command in self.m_order.iter().map(|index| &commands[*index]) {
                if command.m_clip != current {
                    if current.is_some() {
                        list.popClip();
                    }

                    if let Some(clip) = command.m_clip {
                        list.pushClip(clip);
                    }
                    current = command.m_clip;
                }
                draw(list, fonts, &command.m_shape);
            }

            if current.is_some() {
                list.popClip();
            }
        }
        self.clear();
    }

    // the square a circle sits in, a whole pixel diameter centred on the true centre while snapping
    fn circle(&self, center: Vec2, radius: f32) -> Rect {
        let diameter: f32 = radius * 2.0;
        if !self.snapping() {
            return Rect::centered(center, Vec2::splat(diameter));
        }

        let (scale, phase): (f32, Vec2) = (self.m_scale, self.origin());
        let side: f32 = grid::snapSize(diameter, scale);
        let x: f32 = grid::snapBand(center.x - radius, diameter, side, scale, phase.x);
        let y: f32 = grid::snapBand(center.y - radius, diameter, side, scale, phase.y);
        Rect::new(x, y, side, side)
    }

    fn device(&self, point: Vec2) -> Vec2 { (point + self.origin()) * self.m_scale }

    fn deviceRect(&self, rect: Rect) -> Rect {
        let origin: Vec2 = self.device(rect.pos());
        Rect::fromPosSize(origin, rect.size() * self.m_scale)
    }

    // a rect already on the grid, solid while snapping and with soft edges while unsnapped
    fn fill(&mut self, rect: Rect, color: Color) {
        if rect.w <= 0.0 || rect.h <= 0.0 {
            return;
        }

        if !self.snapping() {
            self.soft(rect, 0.0, 0.0, color);
            return;
        }

        let rect: Rect = self.deviceRect(rect);
        let color: Color = self.faded(color);
        self.push(Shape::Fill { rect, color });
    }

    fn soft(&mut self, rect: Rect, radius: f32, border: f32, color: Color) {
        let rect: Rect = self.deviceRect(rect);
        let (radius, border): (f32, f32) = (radius * self.m_scale, border * self.m_scale);
        let color: Color = self.faded(color);
        self.push(Shape::Soft { rect, radius, border, color });
    }

    // glyph origins sit on whole device pixels and glyphs rasterise at device size
    fn glyphs(&mut self, position: Vec2, face: Face, size: f32, text: &str, color: Color, wrap: Option<f32>) {
        let device: Vec2 = self.device(position);
        let position: Vec2 = Vec2::new(grid::roundHalfUp(device.x), grid::roundHalfUp(device.y));
        let wrap: Option<f32> = wrap.map(|width| width * self.m_scale);
        let color: Color = self.faded(color);
        let size: f32 = size * self.m_zoom;
        self.push(Shape::Text { text: text.to_string(), face, size, position, color, wrap, form: Form::Upright });
    }

    fn faded(&self, color: Color) -> Color { color.withAlpha(color.m_a * self.alpha()) }

    fn push(&mut self, shape: Shape) {
        let clip: Option<Rect> = self.clip().map(|clip| grid::outward(clip.scaled(self.m_scale)));
        let (layer, depth): (usize, u32) = (self.layer() as usize, self.m_depth);
        self.m_deep[layer] |= depth > 0;

        self.m_commands[layer].push(Command { m_shape: shape, m_clip: clip, m_depth: depth });
    }
}

impl Default for Painter {
    fn default() -> Self { Self::new() }
}

// an unsnapped stroke at least one device pixel thick that fades by what it lacked
fn feathered(rect: Rect, scale: f32) -> (Rect, f32) {
    let pixel: f32 = 1.0 / scale.max(f32::EPSILON);
    let upright: bool = rect.w <= rect.h;
    let thin: f32 = if upright { rect.w } else { rect.h };
    let alpha: f32 = (thin / pixel).min(1.0);
    let grow: f32 = (pixel - thin).max(0.0) * 0.5;
    let band: Rect = if upright {
        Rect::new(rect.x - grow, rect.y, rect.w + grow * 2.0, rect.h)
    } else {
        Rect::new(rect.x, rect.y - grow, rect.w, rect.h + grow * 2.0)
    };
    (band, alpha)
}

fn draw(list: &mut DrawList, fonts: &mut FontSet, shape: &Shape) {
    match shape {
        Shape::Empty | Shape::Picture { .. } => {}
        Shape::Fill { rect, color } => list.rect(*rect, *color),
        Shape::Soft { rect, radius, border, color } if *border > 0.0 => {
            list.roundBorder(*rect, *radius, *border, *color)
        }
        Shape::Soft { rect, radius, color, .. } => list.roundRect(*rect, *radius, *color),
        Shape::Line { from, to, thickness, color } => list.line(*from, *to, *thickness, *color),
        Shape::Path { points, thickness, color, closed } => list.polyline(points, *thickness, *color, *closed),

        Shape::Text { text, face, size, position, color, wrap, form: Form::Upright } => {
            fonts.draw(list, *face, *size, text, *position, *color, *wrap);
        }

        Shape::Text { text, face, size, position, color, form, .. } => {
            fonts.drawForm(list, *face, *size, text, *position, *color, *form);
        }

        Shape::Sprite { sprite, rect, tint } => list.sprite(sprite, *rect, *tint),
        Shape::Gradient { rect, colors } => list.gradient(*rect, *colors),

        Shape::Art { text, size, position, rect, colors } => list.blended(*rect, *colors, |list| {
            fonts.draw(list, Face::Sans, *size, text, *position, colors[0], None);
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCALE: f32 = 1.5;

    fn rects(painter: &Painter, layer: Layer) -> Vec<Rect> {
        painter.m_commands[layer as usize]
            .iter()
            .filter_map(|command| match command.m_shape {
                Shape::Fill { rect, .. } | Shape::Soft { rect, .. } => Some(rect),
                _ => None,
            })
            .collect()
    }

    fn whole(value: f32) -> bool { (value - value.round()).abs() < 0.0001 }

    #[test]
    fn layersRecordApartAndClipsStayPerLayer() {
        let mut painter: Painter = Painter::new();
        painter.pushClip(Rect::new(0.0, 0.0, 10.0, 10.0));
        painter.rect(Rect::new(1.0, 0.0, 1.0, 1.0), Color::WHITE);

        let previous: Layer = painter.setLayer(Layer::Popups);

        assert_eq!(painter.clip(), None);

        painter.rect(Rect::new(2.0, 0.0, 1.0, 1.0), Color::WHITE);
        painter.setLayer(previous);
        painter.pushClip(Rect::new(5.0, 5.0, 10.0, 10.0));

        assert_eq!(painter.clip(), Some(Rect::new(5.0, 5.0, 5.0, 5.0)));
        assert_eq!(rects(&painter, Layer::Panels)[0].x, 1.0);
        assert_eq!(rects(&painter, Layer::Popups)[0].x, 2.0);
    }

    #[test]
    fn fillMarkPutsShapesBehindLaterOnes() {
        let mut painter: Painter = Painter::new();
        let mark: Mark = painter.reserve();

        painter.rect(Rect::new(2.0, 0.0, 1.0, 1.0), Color::WHITE);
        painter.fillMark(mark, |painter| painter.rect(Rect::new(1.0, 0.0, 1.0, 1.0), Color::WHITE));

        let xs: Vec<f32> = rects(&painter, Layer::Panels).iter().map(|rect| rect.x).collect();
        assert_eq!(xs, vec![1.0, 2.0]);
    }

    #[test]
    fn rectsLandOnWholeDevicePixels() {
        let mut painter: Painter = Painter::new();
        painter.setScale(SCALE);
        painter.pushOrigin(Vec2::new(0.3, 0.0));
        painter.rect(Rect::new(1.1, 2.2, 3.3, 4.4), Color::WHITE);

        let rect: Rect = rects(&painter, Layer::Panels)[0];
        assert!(whole(rect.x) && whole(rect.y) && whole(rect.right()) && whole(rect.bottom()));
    }

    #[test]
    fn squareBordersAreFourWholePixelBands() {
        let mut painter: Painter = Painter::new();
        painter.setScale(SCALE);
        painter.border(Rect::new(0.0, 0.0, 20.0, 10.0), 0.5, Color::WHITE);

        let bands: Vec<Rect> = rects(&painter, Layer::Panels);
        assert_eq!(bands.len(), 4);

        assert!(bands.iter().all(|band| band.w.min(band.h) >= 1.0 && whole(band.w) && whole(band.h)));
    }

    #[test]
    fn unsnappedStrokesFeatherAndFadeBelowAPixel() {
        let (band, alpha): (Rect, f32) = feathered(Rect::new(0.0, 5.0, 10.0, 0.25), 2.0);
        assert_eq!((band.h, alpha), (0.5, 0.5));
        assert_eq!(band.y, 4.875);

        let mut painter: Painter = Painter::new();
        painter.pushUnsnapped();
        painter.stroke(Rect::new(0.0, 5.0, 10.0, 0.25), Color::WHITE);

        let soft: bool = matches!(painter.m_commands[Layer::Panels as usize][0].m_shape, Shape::Soft { .. });
        assert!(soft);
    }

    #[test]
    fn axisLinesBecomeStrokesAndSlantedOnesStayLines() {
        let mut painter: Painter = Painter::new();
        painter.line(Vec2::new(0.0, 3.0), Vec2::new(9.0, 3.0), 1.0, Color::WHITE);
        painter.line(Vec2::ZERO, Vec2::new(9.0, 3.0), 1.0, Color::WHITE);

        let shapes: &[Command] = &painter.m_commands[Layer::Panels as usize];
        assert!(matches!(shapes[0].m_shape, Shape::Fill { .. }));
        assert!(matches!(shapes[1].m_shape, Shape::Line { .. }));
    }

    #[test]
    fn clipsAndGlyphsSnapToDevicePixels() {
        let mut painter: Painter = Painter::new();
        painter.setScale(SCALE);
        painter.pushClip(Rect::new(0.3, 0.3, 5.1, 5.1));
        painter.text(Vec2::new(1.1, 2.3), Face::Sans, 14.0, "a", Color::WHITE);

        let command: &Command = &painter.m_commands[Layer::Panels as usize][0];
        assert_eq!(command.m_clip, Some(Rect::new(0.0, 0.0, 9.0, 9.0)));
        let snapped: bool =
            matches!(command.m_shape, Shape::Text { position, .. } if whole(position.x) && whole(position.y));
        assert!(snapped);
    }

    #[test]
    fn alphaFadesRecordedColours() {
        let mut painter: Painter = Painter::new();
        painter.setAlpha(0.5);
        painter.rect(Rect::new(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        let faded: bool = matches!(
            painter.m_commands[Layer::Panels as usize][0].m_shape,
            Shape::Fill { color, .. } if color.m_a == 0.5
        );
        assert!(faded);
    }
}
