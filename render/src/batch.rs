use crate::shape::{Mesh, Shape, ShapeVertex, hairline};
use bytemuck::{Pod, Zeroable};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureId(pub(crate) u32);

impl TextureId {
    // one white pixel every store holds first
    pub const WHITE: Self = Self(0);

    pub const fn new(index: u32) -> Self { Self(index) }

    pub const fn index(self) -> u32 { self.0 }
}

#[derive(Clone, Copy, Debug)]
pub struct Sprite {
    pub m_texture: TextureId,
    pub m_uv: Rect,
    pub m_size: Vec2,
}

impl Sprite {
    pub fn sub(&self, pixelRect: Rect) -> Self {
        let uvPerPixel: Vec2 = Vec2::new(self.m_uv.w / self.m_size.x, self.m_uv.h / self.m_size.y);
        Self {
            m_texture: self.m_texture,
            m_uv: Rect::new(
                self.m_uv.x + pixelRect.x * uvPerPixel.x,
                self.m_uv.y + pixelRect.y * uvPerPixel.y,
                pixelRect.w * uvPerPixel.x,
                pixelRect.h * uvPerPixel.y,
            ),
            m_size: pixelRect.size(),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct Vertex {
    pub position: [f32; 2],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlendMode {
    #[default]
    Alpha,
    Additive,
    Silhouette,
}

// which geometry list and pipeline a command draws from
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Primitive {
    Sprite,
    Shape,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct DrawCommand {
    pub(crate) m_primitive: Primitive,
    pub(crate) m_texture: TextureId,
    pub(crate) m_clip: Option<Rect>,
    pub(crate) m_blend: BlendMode,
    // polyline geometry shares the sprite pipeline but holds no quads
    pub(crate) m_mesh: bool,
    pub(crate) m_indexStart: u32,
    pub(crate) m_indexCount: u32,
}

const QUAD_INDICES: [u32; 6] = [0, 1, 2, 0, 2, 3];

pub struct DrawList {
    m_vertices: Vec<Vertex>,
    m_indices: Vec<u32>,
    m_shapeVertices: Vec<ShapeVertex>,
    m_shapeIndices: Vec<u32>,
    m_commands: Vec<DrawCommand>,
    m_quads: usize,
    m_overlayStart: Option<usize>,
    m_clipStack: Vec<Rect>,
    m_solid: Sprite,
    m_blend: BlendMode,
}

impl DrawList {
    pub fn new(solid: Sprite) -> Self {
        Self {
            m_vertices: Vec::new(),
            m_indices: Vec::new(),
            m_shapeVertices: Vec::new(),
            m_shapeIndices: Vec::new(),
            m_commands: Vec::new(),
            m_quads: 0,
            m_overlayStart: None,
            m_clipStack: Vec::new(),
            m_solid: solid,
            m_blend: BlendMode::Alpha,
        }
    }

    pub fn setSolid(&mut self, solid: Sprite) { self.m_solid = solid; }

    pub fn clear(&mut self) {
        self.m_vertices.clear();

        self.m_indices.clear();

        self.m_shapeVertices.clear();

        self.m_shapeIndices.clear();

        self.m_commands.clear();

        self.m_quads = 0;
        self.m_overlayStart = None;

        self.m_clipStack.clear();

        self.m_blend = BlendMode::Alpha;
    }

    pub fn setBlend(&mut self, blend: BlendMode) { self.m_blend = blend; }

    // everything drawn after this skips the post chain so interface pixels stay crisp
    pub fn beginOverlay(&mut self) { self.m_overlayStart = Some(self.m_commands.len()); }

    pub fn quadCount(&self) -> usize { self.m_quads }

    pub fn commandCount(&self) -> usize { self.m_commands.len() }

    pub(crate) fn vertices(&self) -> &[Vertex] { &self.m_vertices }

    pub(crate) fn indices(&self) -> &[u32] { &self.m_indices }

    pub(crate) fn shapeVertices(&self) -> &[ShapeVertex] { &self.m_shapeVertices }

    pub(crate) fn shapeIndices(&self) -> &[u32] { &self.m_shapeIndices }

    pub(crate) fn commands(&self) -> &[DrawCommand] { &self.m_commands }

    #[cfg(feature = "gpu")]
    pub(crate) fn splitCommands(&self) -> (&[DrawCommand], &[DrawCommand]) {
        self.m_commands.split_at(self.m_overlayStart.unwrap_or(self.m_commands.len()))
    }

    pub fn sprite(&mut self, sprite: &Sprite, dest: Rect, tint: Color) {
        self.quad(sprite.m_texture, dest, sprite.m_uv, [tint; 4], false);
    }

    pub fn spriteFlipped(&mut self, sprite: &Sprite, dest: Rect, tint: Color, flipX: bool) {
        self.quad(sprite.m_texture, dest, sprite.m_uv, [tint; 4], flipX);
    }

    pub fn spriteTurned(&mut self, sprite: &Sprite, dest: Rect, tint: Color, flipX: bool, radians: f32) {
        let first: usize = self.m_vertices.len();

        self.quad(sprite.m_texture, dest, sprite.m_uv, [tint; 4], flipX);

        if radians == 0.0 {
            return;
        }

        let center: Vec2 = dest.center();
        let turn: Vec2 = Vec2::from_angle(radians);
        for vertex in &mut self.m_vertices[first..] {
            let offset: Vec2 = Vec2::from_array(vertex.position) - center;
            vertex.position = (center + turn.rotate(offset)).to_array();
        }
    }

    pub fn rect(&mut self, dest: Rect, color: Color) {
        let solid: Sprite = self.m_solid;
        self.quad(solid.m_texture, dest, solid.m_uv, [color; 4], false);
    }

    // a rect whose corner colours blend across it, corners clockwise from the top left
    pub fn gradient(&mut self, dest: Rect, colors: [Color; 4]) {
        let solid: Sprite = self.m_solid;
        self.quad(solid.m_texture, dest, solid.m_uv, colors, false);
    }

    pub fn rectOutline(&mut self, dest: Rect, thickness: f32, color: Color) {
        self.rect(Rect::new(dest.x, dest.y, dest.w, thickness), color);
        self.rect(Rect::new(dest.x, dest.bottom() - thickness, dest.w, thickness), color);
        self.rect(Rect::new(dest.x, dest.y + thickness, thickness, dest.h - thickness * 2.0), color);
        self.rect(Rect::new(dest.right() - thickness, dest.y + thickness, thickness, dest.h - thickness * 2.0), color);
    }

    // a filled rect with round corners and soft edges
    pub fn roundRect(&mut self, dest: Rect, radius: f32, color: Color) {
        self.shape(Shape::rounded(dest, radius, 0.0), color);
    }

    // a rounded rect whose corner colours blend across it, corners clockwise from the top left
    pub fn roundGradient(&mut self, dest: Rect, radius: f32, colors: [Color; 4]) {
        let first: usize = self.m_shapeVertices.len();

        self.shape(Shape::rounded(dest, radius, 0.0), colors[0]);

        for (vertex, color) in self.m_shapeVertices[first..].iter_mut().zip(colors) {
            vertex.color = color.toRgba8();
        }
    }

    // a border drawn inside the rect edge with round corners
    pub fn roundBorder(&mut self, dest: Rect, radius: f32, thickness: f32, color: Color) {
        if thickness <= 0.0 {
            return;
        }

        self.shape(Shape::rounded(dest, radius, thickness), color);
    }

    // a smooth line at any angle with square ends at the points
    pub fn line(&mut self, from: Vec2, to: Vec2, thickness: f32, color: Color) {
        if let Some((shape, alpha)) = Shape::line(from, to, thickness) {
            self.shape(shape, color.withAlpha(color.m_a * alpha));
        }
    }

    // a stroked path with mitre joins and a one pixel fade on every edge, drawn as solid geometry
    pub fn polyline(&mut self, points: &[Vec2], thickness: f32, color: Color, closed: bool) {
        let Some(mesh) = Mesh::polyline(points, thickness, closed) else {
            return;
        };

        let clip: Option<Rect> = self.m_clipStack.last().copied();
        let solid: Sprite = self.m_solid;
        self.openCommand(Primitive::Sprite, solid.m_texture, clip, true);

        let (_, alpha): (f32, f32) = hairline(thickness);
        let uv: [f32; 2] = solid.m_uv.center().to_array();
        let base: u32 = self.m_vertices.len() as u32;
        self.m_vertices.extend(mesh.m_points.iter().zip(&mesh.m_alphas).map(|(point, fade)| {
            let color: [u8; 4] = color.withAlpha(color.m_a * alpha * fade).toRgba8();
            Vertex { position: point.to_array(), uv, color }
        }));
        self.m_indices.extend(mesh.m_indices.iter().map(|index| base + index));
        if let Some(command) = self.m_commands.last_mut() {
            command.m_indexCount += mesh.m_indices.len() as u32;
        }
    }

    // rects of quads from the first counted by quadCount on that no clip region holds
    pub fn unclippedQuads(&self, first: usize) -> impl Iterator<Item = Rect> + '_ {
        self.m_commands
            .iter()
            .filter(|command| command.m_primitive == Primitive::Sprite && !command.m_mesh)
            .flat_map(|command| {
                let from: usize = command.m_indexStart as usize;
                let to: usize = from + command.m_indexCount as usize;
                let corners: &[u32] = self.m_indices.get(from..to).unwrap_or_default();
                corners.iter().step_by(QUAD_INDICES.len()).map(move |corner| (command.m_clip.is_none(), *corner))
            })
            .skip(first)
            .filter(|(open, _)| *open)
            .map(|(_, corner)| {
                let [left, top]: [f32; 2] = self.m_vertices[corner as usize].position;
                let [right, bottom]: [f32; 2] = self.m_vertices[corner as usize + 2].position;
                Rect::new(left, top, right - left, bottom - top)
            })
    }

    pub fn pushClip(&mut self, rect: Rect) {
        let clipped: Rect = match self.m_clipStack.last() {
            Some(parent) => parent.intersection(&rect),
            None => rect,
        };
        self.m_clipStack.push(clipped);
    }

    pub fn popClip(&mut self) { self.m_clipStack.pop(); }

    fn quad(&mut self, texture: TextureId, dest: Rect, uv: Rect, tints: [Color; 4], flipX: bool) {
        let clip: Option<Rect> = self.m_clipStack.last().copied();
        if let Some(clipRect) = clip
            && !clipRect.intersects(&dest)
        {
            return;
        }

        self.openCommand(Primitive::Sprite, texture, clip, false);

        self.m_quads += 1;

        let base: u32 = self.m_vertices.len() as u32;
        let (leftU, rightU): (f32, f32) = if flipX {
            (uv.right(), uv.x)
        } else {
            (uv.x, uv.right())
        };
        let corners: [([f32; 2], [f32; 2]); 4] = [
            ([dest.x, dest.y], [leftU, uv.y]),
            ([dest.right(), dest.y], [rightU, uv.y]),
            ([dest.right(), dest.bottom()], [rightU, uv.bottom()]),
            ([dest.x, dest.bottom()], [leftU, uv.bottom()]),
        ];
        // most quads share one tint so it converts once instead of per corner
        let colors: [[u8; 4]; 4] = if tints[1..].iter().all(|tint| *tint == tints[0]) {
            [tints[0].toRgba8(); 4]
        } else {
            tints.map(Color::toRgba8)
        };
        self.m_vertices.extend(corners.iter().zip(colors).map(|((position, uv), color)| Vertex {
            position: *position,
            uv: *uv,
            color,
        }));
        self.m_indices.extend(QUAD_INDICES.iter().map(|index| base + index));

        if let Some(command) = self.m_commands.last_mut() {
            command.m_indexCount += QUAD_INDICES.len() as u32;
        }
    }

    fn shape(&mut self, shape: Shape, color: Color) {
        let clip: Option<Rect> = self.m_clipStack.last().copied();
        if let Some(clipRect) = clip
            && !clipRect.intersects(&shape.bounds())
        {
            return;
        }

        let solid: TextureId = self.m_solid.m_texture;
        self.openCommand(Primitive::Shape, solid, clip, false);

        let base: u32 = self.m_shapeVertices.len() as u32;

        self.m_shapeVertices.extend(shape.corners(color.toRgba8()));

        self.m_shapeIndices.extend(QUAD_INDICES.iter().map(|index| base + index));

        if let Some(command) = self.m_commands.last_mut() {
            command.m_indexCount += QUAD_INDICES.len() as u32;
        }
    }

    fn openCommand(&mut self, primitive: Primitive, texture: TextureId, clip: Option<Rect>, mesh: bool) {
        let blend: BlendMode = self.m_blend;
        let reusable: bool = self.m_overlayStart != Some(self.m_commands.len())
            && self.m_commands.last().is_some_and(|command| {
                command.m_primitive == primitive
                    && command.m_texture == texture
                    && command.m_clip == clip
                    && command.m_blend == blend
                    && command.m_mesh == mesh
            });
        if reusable {
            return;
        }

        let indexStart: usize = match primitive {
            Primitive::Sprite => self.m_indices.len(),
            Primitive::Shape => self.m_shapeIndices.len(),
        };
        self.m_commands.push(DrawCommand {
            m_primitive: primitive,
            m_texture: texture,
            m_clip: clip,
            m_blend: blend,
            m_mesh: mesh,
            m_indexStart: indexStart as u32,
            m_indexCount: 0,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid() -> Sprite { Sprite { m_texture: TextureId(0), m_uv: Rect::new(0.0, 0.0, 1.0, 1.0), m_size: Vec2::ONE } }

    #[test]
    fn sameTextureMergesIntoOneCommand() {
        let mut list: DrawList = DrawList::new(solid());
        list.rect(Rect::new(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        list.rect(Rect::new(2.0, 0.0, 1.0, 1.0), Color::WHITE);

        assert_eq!(list.commands().len(), 1);
        assert_eq!(list.commands()[0].m_indexCount, 12);
    }

    #[test]
    fn unclippedQuadsSkipEarlierAndClippedQuads() {
        let mut list: DrawList = DrawList::new(solid());
        list.rect(Rect::new(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        list.rect(Rect::new(2.0, 0.0, 1.0, 1.0), Color::WHITE);
        list.pushClip(Rect::new(4.0, 0.0, 9.0, 9.0));
        list.rect(Rect::new(4.0, 0.0, 1.0, 1.0), Color::WHITE);
        list.popClip();

        let found: Vec<Rect> = list.unclippedQuads(1).collect();
        assert_eq!(found, vec![Rect::new(2.0, 0.0, 1.0, 1.0)]);
    }

    #[test]
    fn polylinesAreNotCountedOrListedAsQuads() {
        let mut list: DrawList = DrawList::new(solid());
        list.rect(Rect::new(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        list.polyline(&[Vec2::ZERO, Vec2::new(8.0, 0.0), Vec2::new(8.0, 8.0)], 1.0, Color::WHITE, false);
        list.rect(Rect::new(2.0, 0.0, 1.0, 1.0), Color::WHITE);

        assert_eq!(list.quadCount(), 2);

        let found: Vec<Rect> = list.unclippedQuads(1).collect();
        assert_eq!(found, vec![Rect::new(2.0, 0.0, 1.0, 1.0)]);
    }

    #[cfg(feature = "gpu")]
    #[test]
    fn overlayStartsANewCommand() {
        let mut list: DrawList = DrawList::new(solid());
        list.rect(Rect::new(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        list.beginOverlay();
        list.rect(Rect::new(2.0, 0.0, 1.0, 1.0), Color::WHITE);

        let (scene, overlay): (&[DrawCommand], &[DrawCommand]) = list.splitCommands();
        assert_eq!((scene.len(), overlay.len()), (1, 1));
    }

    #[test]
    fn clippedOutQuadsAreSkipped() {
        let mut list: DrawList = DrawList::new(solid());
        list.pushClip(Rect::new(0.0, 0.0, 4.0, 4.0));
        list.rect(Rect::new(10.0, 10.0, 1.0, 1.0), Color::WHITE);

        assert!(list.vertices().is_empty());
    }

    #[test]
    fn aQuarterTurnSwapsTheSidesAroundTheCenter() {
        let mut list: DrawList = DrawList::new(solid());
        list.spriteTurned(&solid(), Rect::new(0.0, 4.0, 10.0, 2.0), Color::WHITE, false, std::f32::consts::FRAC_PI_2);

        let first: [f32; 2] = list.vertices()[0].position;
        assert!((first[0] - 6.0).abs() < 0.001 && (first[1] - 0.0).abs() < 0.001);
    }

    #[test]
    fn shapesBetweenSpritesSplitCommandsAndKeepTheirOwnIndices() {
        let mut list: DrawList = DrawList::new(solid());
        list.rect(Rect::new(0.0, 0.0, 1.0, 1.0), Color::WHITE);
        list.roundRect(Rect::new(0.0, 0.0, 8.0, 8.0), 2.0, Color::WHITE);
        list.line(Vec2::ZERO, Vec2::new(4.0, 4.0), 1.0, Color::WHITE);
        list.rect(Rect::new(2.0, 0.0, 1.0, 1.0), Color::WHITE);

        let primitives: Vec<Primitive> = list.commands().iter().map(|command| command.m_primitive).collect();
        assert_eq!(primitives, vec![Primitive::Sprite, Primitive::Shape, Primitive::Sprite]);
        assert_eq!(list.commands()[1].m_indexCount, 12);
        assert_eq!(list.commands()[2].m_indexStart, 6);
        assert_eq!(list.quadCount(), 2);
        assert_eq!(list.shapeVertices().len(), 8);
    }

    #[test]
    fn shapesSkipUnclippedQuadsAndEmptyBorders() {
        let mut list: DrawList = DrawList::new(solid());
        list.roundRect(Rect::new(0.0, 0.0, 8.0, 8.0), 2.0, Color::WHITE);
        list.roundBorder(Rect::new(0.0, 0.0, 8.0, 8.0), 2.0, 0.0, Color::WHITE);

        assert_eq!(list.unclippedQuads(0).count(), 0);
        assert_eq!(list.shapeIndices().len(), 6);
    }

    #[test]
    fn subSpriteMapsPixelsToUv() {
        let sheet: Sprite =
            Sprite { m_texture: TextureId(1), m_uv: Rect::new(0.5, 0.0, 0.5, 0.5), m_size: Vec2::new(32.0, 32.0) };
        let frame: Sprite = sheet.sub(Rect::new(16.0, 0.0, 16.0, 16.0));
        assert_eq!(frame.m_uv, Rect::new(0.75, 0.0, 0.25, 0.25));
    }
}
