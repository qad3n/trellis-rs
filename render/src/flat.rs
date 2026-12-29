use crate::batch::{BlendMode, DrawCommand, DrawList, Primitive, TextureId, Vertex};
use crate::shape::ShapeVertex;
use trellis_core::math::Rect;

// textures one batch binds at once
pub const FLAT_SLOTS: usize = 8;
const CORNERS: usize = 4;
const QUAD_INDEX_COUNT: usize = 6;
const TRIANGLE_INDEX_COUNT: usize = 3;
// clip of geometry no region holds
const OPEN: [f32; 4] = [-1e6, -1e6, 1e6, 1e6];

// kind each vertex carries for one shader that draws every command
mod kind {
    pub const SPRITE: f32 = 0.0;
    pub const SHAPE: f32 = 1.0;
    pub const ADDITIVE: f32 = 2.0;
    pub const SILHOUETTE: f32 = 3.0;
    pub const SOLID: f32 = 4.0;
}

// run of quads whose textures fit the slots
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlatBatch {
    pub m_textures: [u32; FLAT_SLOTS],
    pub m_slots: u32,
    pub m_quadStart: u32,
    pub m_quadCount: u32,
}

// draw list as plain quads, one array per vertex attribute, for hosts that bring their own renderer
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Flat {
    pub m_positions: Vec<[f32; 3]>,
    // sprite uv, or shape point and half size
    pub m_boxes: Vec<[f32; 4]>,
    // corner radius, border, texture slot, kind
    pub m_params: Vec<[f32; 4]>,
    // left, top, right, bottom
    pub m_clips: Vec<[f32; 4]>,
    pub m_colors: Vec<[u8; 4]>,
    pub m_batches: Vec<FlatBatch>,
}

impl Flat {
    pub fn clear(&mut self) {
        self.m_positions.clear();

        self.m_boxes.clear();

        self.m_params.clear();

        self.m_clips.clear();

        self.m_colors.clear();

        self.m_batches.clear();
    }

    pub fn quads(&self) -> usize { self.m_positions.len() / CORNERS }

    // smallest box around everything drawn, cut by its clips
    pub fn bounds(&self) -> Option<Rect> {
        let mut found: Option<[f32; 4]> = None;
        for (quad, clips) in self.m_positions.as_chunks::<CORNERS>().0.iter().zip(self.m_clips.as_chunks::<CORNERS>().0)
        {
            let [left, top, right, bottom]: [f32; 4] = clips[0];
            let low = |axis: usize| quad.iter().map(|corner| corner[axis]).fold(f32::INFINITY, f32::min);
            let high = |axis: usize| quad.iter().map(|corner| corner[axis]).fold(f32::NEG_INFINITY, f32::max);
            let area: [f32; 4] = [low(0).max(left), low(1).max(top), high(0).min(right), high(1).min(bottom)];
            if area[2] <= area[0] || area[3] <= area[1] {
                continue;
            }

            found = Some(match found {
                Some(all) => [all[0].min(area[0]), all[1].min(area[1]), all[2].max(area[2]), all[3].max(area[3])],

                None => area,
            });
        }
        found.map(|[left, top, right, bottom]| Rect::new(left, top, right - left, bottom - top))
    }

    // replaces what it holds with the list
    pub fn fill(&mut self, list: &DrawList) {
        self.clear();

        for command in list.commands() {
            let slot: f32 = self.slot(command);
            let clip: [f32; 4] = command.m_clip.map_or(OPEN, |clip| [clip.x, clip.y, clip.right(), clip.bottom()]);
            let range: std::ops::Range<usize> =
                command.m_indexStart as usize..(command.m_indexStart + command.m_indexCount) as usize;
            let before: usize = self.quads();
            match command.m_primitive {
                Primitive::Shape => self.shapes(list, range, clip),
                Primitive::Sprite => self.sprites(list, range, command, slot, clip),
            }

            let added: u32 = (self.quads() - before) as u32;
            if let Some(batch) = self.m_batches.last_mut() {
                batch.m_quadCount += added;
            }
        }
    }

    // slot of texture in open batch, which ends once it has no room
    fn slot(&mut self, command: &DrawCommand) -> f32 {
        let start: u32 = self.quads() as u32;
        let fresh: FlatBatch =
            FlatBatch { m_textures: [0; FLAT_SLOTS], m_slots: 0, m_quadStart: start, m_quadCount: 0 };
        if self.m_batches.is_empty() {
            self.m_batches.push(fresh);
        }

        if solid(command) {
            return 0.0;
        }

        let texture: u32 = command.m_texture.index();
        let full: bool = self
            .m_batches
            .last()
            .is_some_and(|batch| batch.m_slots as usize == FLAT_SLOTS && !batch.m_textures.contains(&texture));
        if full {
            self.m_batches.push(fresh);
        }

        let Some(batch) = self.m_batches.last_mut() else {
            return 0.0;
        };

        let used: usize = batch.m_slots as usize;
        let known: Option<usize> = batch.m_textures[..used].iter().position(|held| *held == texture);
        let slot: usize = known.unwrap_or_else(|| {
            batch.m_textures[used] = texture;
            batch.m_slots += 1;
            used
        });
        slot as f32
    }

    fn shapes(&mut self, list: &DrawList, range: std::ops::Range<usize>, clip: [f32; 4]) {
        let vertices: &[ShapeVertex] = list.shapeVertices();
        for quad in list.shapeIndices()[range].as_chunks::<QUAD_INDEX_COUNT>().0 {
            for index in corners(quad) {
                let vertex: &ShapeVertex = &vertices[index as usize];
                let [radius, border]: [f32; 2] = vertex.params;
                self.push(
                    vertex.position,
                    [vertex.local[0], vertex.local[1], vertex.half[0], vertex.half[1]],
                    [radius, border, 0.0, kind::SHAPE],
                    clip,
                    vertex.color,
                );
            }
        }
    }

    fn sprites(
        &mut self,
        list: &DrawList,
        range: std::ops::Range<usize>,
        command: &DrawCommand,
        slot: f32,
        clip: [f32; 4],
    ) {
        let vertices: &[Vertex] = list.vertices();
        let kind: f32 = match command.m_blend {
            BlendMode::Additive => kind::ADDITIVE,
            BlendMode::Silhouette => kind::SILHOUETTE,
            BlendMode::Alpha if solid(command) => kind::SOLID,
            BlendMode::Alpha => kind::SPRITE,
        };
        let mut push = |index: u32| {
            let vertex: &Vertex = &vertices[index as usize];
            let [u, v]: [f32; 2] = vertex.uv;
            self.push(vertex.position, [u, v, 0.0, 0.0], [0.0, 0.0, slot, kind], clip, vertex.color);
        };
        let indices: &[u32] = &list.indices()[range];
        if !command.m_mesh {
            indices.as_chunks::<QUAD_INDEX_COUNT>().0.iter().flat_map(corners).for_each(push);
            return;
        }

        // a triangle is a quad whose last corner repeats
        for [first, second, third] in indices.as_chunks::<TRIANGLE_INDEX_COUNT>().0 {
            [*first, *second, *third, *third].into_iter().for_each(&mut push);
        }
    }

    fn push(&mut self, position: [f32; 2], area: [f32; 4], params: [f32; 4], clip: [f32; 4], color: [u8; 4]) {
        self.m_positions.push([position[0], position[1], 0.0]);

        self.m_boxes.push(area);

        self.m_params.push(params);

        self.m_clips.push(clip);

        self.m_colors.push(color);
    }
}

// four corners of a quad drawn as 0 1 2 0 2 3
fn corners(quad: &[u32; QUAD_INDEX_COUNT]) -> [u32; CORNERS] { [quad[0], quad[1], quad[2], quad[5]] }

// plain fills read no texture
fn solid(command: &DrawCommand) -> bool {
    command.m_primitive == Primitive::Shape
        || command.m_blend == BlendMode::Alpha && command.m_texture == TextureId::WHITE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::batch::Sprite;
    use trellis_core::Vec2;
    use trellis_core::math::Color;

    const AREA: Rect = Rect::new(2.0, 4.0, 10.0, 20.0);

    fn sprite(id: u32) -> Sprite {
        Sprite { m_texture: TextureId::new(id), m_uv: Rect::new(0.0, 0.0, 1.0, 1.0), m_size: Vec2::ONE }
    }

    fn flat(draw: impl FnOnce(&mut DrawList)) -> Flat {
        let mut list: DrawList = DrawList::new(sprite(0));
        draw(&mut list);

        let mut flat: Flat = Flat::default();
        flat.fill(&list);
        flat
    }

    #[test]
    fn boxesTextAndLinesShareOneBatchInDrawOrder() {
        let flat: Flat = flat(|list| {
            list.rect(AREA, Color::WHITE);
            list.roundRect(AREA, 3.0, Color::WHITE);
            list.sprite(&sprite(7), AREA, Color::WHITE);
        });
        assert_eq!(flat.m_batches.len(), 1);
        assert_eq!((flat.m_batches[0].m_slots, flat.m_batches[0].m_textures[0]), (1, 7));
        assert_eq!(flat.m_batches[0].m_quadCount, 3);

        let kinds: Vec<f32> = flat.m_params.iter().step_by(CORNERS).map(|params| params[3]).collect();
        assert_eq!(kinds, vec![kind::SOLID, kind::SHAPE, kind::SPRITE]);
    }

    #[test]
    fn aTextureWithNoSlotLeftOpensANewBatch() {
        let flat: Flat = flat(|list| {
            for id in 1..=FLAT_SLOTS as u32 + 1 {
                list.sprite(&sprite(id), AREA, Color::WHITE);
            }
        });
        assert_eq!(flat.m_batches.len(), 2);
        assert_eq!(flat.m_batches[1].m_quadStart, FLAT_SLOTS as u32);
        assert_eq!((flat.m_batches[1].m_quadCount, flat.m_batches[1].m_textures[0]), (1, FLAT_SLOTS as u32 + 1));
    }

    #[test]
    fn linesBecomeQuadsAndClipsReachEveryCorner() {
        let flat: Flat = flat(|list| {
            list.pushClip(AREA);
            list.polyline(&[Vec2::new(3.0, 5.0), Vec2::new(9.0, 5.0), Vec2::new(9.0, 15.0)], 2.0, Color::WHITE, false);
            list.popClip();
        });
        assert!(flat.quads() > 0);

        assert_eq!(flat.m_positions.len() % CORNERS, 0);

        assert!(flat.m_clips.iter().all(|clip| *clip == [2.0, 4.0, 12.0, 24.0]));
    }

    #[test]
    fn boundsStayInsideTheClip() {
        let flat: Flat = flat(|list| {
            list.pushClip(Rect::new(0.0, 0.0, 6.0, 8.0));
            list.rect(AREA, Color::WHITE);
            list.popClip();
        });
        assert_eq!(flat.bounds(), Some(Rect::new(2.0, 4.0, 4.0, 4.0)));
        assert_eq!(Flat::default().bounds(), None);
    }
}
