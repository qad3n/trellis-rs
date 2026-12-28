use super::{Command, Layer, Painter, Shape, grid, scaled};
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
        let bound: Option<Rect> = clip.map(|clip| grid::outward(scaled(clip.translated(self.origin()), scale)));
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
        let faded = |color: &Color| color.withAlpha(color.m_a * alpha);
        let nudged = |rect: &Rect| rect.translated(shift);
        match self {
            Self::Empty => Self::Empty,
            Self::Fill { rect, color } => Self::Fill { rect: nudged(rect), color: faded(color) },
            Self::Soft { rect, radius, border, color } => {
                Self::Soft { rect: nudged(rect), radius: *radius, border: *border, color: faded(color) }
            }

            Self::Line { from, to, thickness, color } => {
                Self::Line { from: *from + shift, to: *to + shift, thickness: *thickness, color: faded(color) }
            }

            Self::Path { points, thickness, color, closed } => {
                let points: Vec<Vec2> = points.iter().map(|point| *point + shift).collect();
                Self::Path { points, thickness: *thickness, color: faded(color), closed: *closed }
            }

            Self::Text { text, face, size, position, color, wrap } => {
                let at: Vec2 = *position + shift;
                let position: Vec2 = Vec2::new(grid::roundHalfUp(at.x), grid::roundHalfUp(at.y));
                Self::Text { text: text.clone(), face: *face, size: *size, position, color: faded(color), wrap: *wrap }
            }

            Self::Sprite { sprite, rect, tint } => {
                Self::Sprite { sprite: *sprite, rect: nudged(rect), tint: faded(tint) }
            }
            Self::Picture { picture, rect, tint } => {
                Self::Picture { picture: picture.clone(), rect: nudged(rect), tint: faded(tint) }
            }

            Self::Gradient { rect, colors } => {
                Self::Gradient { rect: nudged(rect), colors: colors.map(|color| faded(&color)) }
            }
        }
    }
}
