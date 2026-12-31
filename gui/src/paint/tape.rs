use super::{Command, Layer, Painter, Shape, grid};
use crate::context::Id;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, spring};

// where one surface's shapes start and end in its layer this frame
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tape {
    m_layer: Layer,
    m_start: usize,
    m_end: usize,
}

// a surface's shapes from the last frame it drew, replayed while it fades out and never hit by input
#[derive(Clone, Debug)]
pub(crate) struct Snapshot {
    m_layer: Layer,
    m_commands: Vec<Command>,
    m_extent: f32,
}

// places in device pixels
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Touch {
    pub(crate) m_pivot: Vec2,
    pub(crate) m_scale: f32,
    pub(crate) m_shift: Vec2,
    pub(crate) m_alpha: f32,
    // darken colours toward black
    pub(crate) m_shade: f32,
}

impl Touch {
    fn point(&self, point: Vec2) -> Vec2 { self.m_pivot + (point - self.m_pivot) * self.m_scale + self.m_shift }

    fn rect(&self, rect: Rect) -> Rect { Rect::fromPosSize(self.point(rect.pos()), rect.size() * self.m_scale) }

    fn color(&self, color: Color) -> Color { color.scaled(self.m_shade).withAlpha(color.m_a * self.m_alpha) }
}

impl Default for Touch {
    fn default() -> Self { Self { m_pivot: Vec2::ZERO, m_scale: 1.0, m_shift: Vec2::ZERO, m_alpha: 1.0, m_shade: 1.0 } }
}

impl Snapshot {
    pub(crate) fn layer(&self) -> Layer { self.m_layer }

    // the size of what it lit in logical units
    pub(crate) fn extent(&self) -> f32 { self.m_extent }
}

impl Painter {
    pub(crate) fn startTape(&self) -> Tape {
        let layer: Layer = self.layer();
        let start: usize = self.m_commands[layer as usize].len();
        Tape { m_layer: layer, m_start: start, m_end: start }
    }

    pub(crate) fn endTape(&mut self, id: Id, tape: Tape) {
        let end: usize = self.m_commands[tape.m_layer as usize].len();
        self.m_tapes.insert(id, Tape { m_end: end, ..tape });
    }

    pub(crate) fn taped(&self, id: Id) -> bool { self.m_tapes.contains_key(&id) }

    // the shapes a surface drew last frame, none when it drew nothing then
    pub(crate) fn lost(&self, id: Id) -> Option<Snapshot> {
        let tape: &Tape = self.m_lastTapes.get(&id)?;
        let commands: &[Command] = self.m_previous[tape.m_layer as usize].get(tape.m_start..tape.m_end)?;
        if commands.is_empty() {
            return None;
        }

        let bounds: Option<Rect> =
            commands.iter().filter_map(|command| command.m_shape.area()).reduce(|a, b| a.union(&b));
        let extent: f32 = bounds.map_or(0.0, |area| spring::extent(area.w, area.h) / self.m_scale);
        Some(Snapshot { m_layer: tape.m_layer, m_commands: commands.to_vec(), m_extent: extent })
    }

    // draws a snapshot again moved by an offset in logical units, faded and kept inside a clip
    pub(crate) fn replay(&mut self, snapshot: &Snapshot, alpha: f32, offset: Vec2, clip: Option<Rect>) {
        if alpha <= 0.0 {
            return;
        }

        let scale: f32 = self.m_scale;
        let shift: Vec2 = offset * scale;
        let bound: Option<Rect> = clip.map(|clip| grid::outward(clip.translated(self.origin()).scaled(scale)));
        let layer: usize = snapshot.m_layer as usize;
        for command in &snapshot.m_commands {
            let moved: Option<Rect> = command.m_clip.map(|area| area.translated(shift));
            let kept: Option<Rect> = match (moved, bound) {
                (Some(area), Some(bound)) => Some(area.intersection(&bound)),
                (area, bound) => area.or(bound),
            };
            if kept.is_some_and(|area| area.w <= 0.0 || area.h <= 0.0) {
                continue;
            }

            let shape: Shape = command.m_shape.moved(shift, alpha);

            self.m_deep[layer] |= command.m_depth > 0;

            self.m_commands[layer].push(Command { m_shape: shape, m_clip: kept, m_depth: command.m_depth });
        }
    }

    // places in logical units
    pub(crate) fn retouch(&mut self, tape: &Tape, touch: &Touch) {
        if *touch == Touch::default() {
            return;
        }

        let scale: f32 = self.m_scale;
        let touch: Touch = Touch { m_pivot: touch.m_pivot * scale, m_shift: touch.m_shift * scale, ..*touch };
        for command in self.m_commands[tape.m_layer as usize].iter_mut().skip(tape.m_start) {
            command.m_shape.adjust(&touch);

            command.m_clip = command.m_clip.map(|clip| grid::outward(touch.rect(clip)));
        }
    }

    // a filled mark grew by the given count of shapes so tapes past it move with it
    pub(super) fn shiftTapes(&mut self, layer: Layer, index: usize, grown: usize) {
        for tape in self.m_tapes.values_mut().filter(|tape| tape.m_layer == layer) {
            if tape.m_start > index {
                tape.m_start += grown;
            }

            if tape.m_end > index {
                tape.m_end += grown;
            }
        }
    }

    // keeps this frame's shapes and tapes for next frame's snapshots and starts empty
    pub(super) fn keep(&mut self) {
        std::mem::swap(&mut self.m_previous, &mut self.m_commands);
        std::mem::swap(&mut self.m_lastTapes, &mut self.m_tapes);

        self.m_tapes.clear();
    }
}

impl Shape {
    fn area(&self) -> Option<Rect> {
        match self {
            Self::Fill { rect, .. }
            | Self::Soft { rect, .. }
            | Self::Sprite { rect, .. }
            | Self::Picture { rect, .. }
            | Self::Gradient { rect, .. } => Some(*rect),
            _ => None,
        }
    }

    fn moved(&self, shift: Vec2, alpha: f32) -> Self {
        let mut moved: Self = self.clone();
        moved.adjust(&Touch { m_shift: shift, m_alpha: alpha, ..Touch::default() });
        moved
    }

    fn adjust(&mut self, touch: &Touch) {
        let scale: f32 = touch.m_scale;
        match self {
            Self::Empty => {}

            Self::Fill { rect, color } => {
                *rect = touch.rect(*rect);
                *color = touch.color(*color);
            }

            Self::Soft { rect, radius, border, color } => {
                *rect = touch.rect(*rect);
                *radius *= scale;
                *border *= scale;
                *color = touch.color(*color);
            }

            Self::Line { from, to, thickness, color } => {
                *from = touch.point(*from);
                *to = touch.point(*to);
                *thickness *= scale;
                *color = touch.color(*color);
            }

            Self::Path { points, thickness, color, .. } => {
                for point in points {
                    *point = touch.point(*point);
                }
                *thickness *= scale;
                *color = touch.color(*color);
            }

            Self::Text { size, position, color, wrap, .. } => {
                let at: Vec2 = touch.point(*position);
                *position = Vec2::new(grid::roundHalfUp(at.x), grid::roundHalfUp(at.y));
                *size *= scale;
                *color = touch.color(*color);
                *wrap = wrap.map(|width| width * scale);
            }

            Self::Sprite { rect, tint, .. } | Self::Picture { rect, tint, .. } => {
                *rect = touch.rect(*rect);
                *tint = touch.color(*tint);
            }

            Self::Gradient { rect, colors } => {
                *rect = touch.rect(*rect);
                *colors = colors.map(|color| touch.color(color));
            }

            Self::Art { size, position, rect, colors, .. } => {
                let at: Vec2 = touch.point(*position);
                *position = Vec2::new(grid::roundHalfUp(at.x), grid::roundHalfUp(at.y));
                *size *= scale;
                *rect = touch.rect(*rect);
                *colors = colors.map(|color| touch.color(color));
            }
        }
    }
}
