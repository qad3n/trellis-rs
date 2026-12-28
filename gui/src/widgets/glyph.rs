use crate::paint::Painter;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

pub(crate) mod shape {
    // reach as share of icon box
    pub const SPAN: f32 = 0.3;
    // caret inset as share of its box
    pub const INSET: f32 = 0.18;
    // stroke in border widths
    pub const STROKE: f32 = 2.0;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Facing {
    Left,
    Right,
    Down,
    Up,
}

// an open arrow head pointing the given way
pub(crate) fn chevron(painter: &mut Painter, center: Vec2, size: f32, facing: Facing, thickness: f32, color: Color) {
    let reach: f32 = size * shape::SPAN;
    let half: f32 = reach * 0.5;
    let points: [Vec2; 3] = match facing {
        Facing::Left => [Vec2::new(half, -reach), Vec2::new(-half, 0.0), Vec2::new(half, reach)],
        Facing::Right => [Vec2::new(-half, -reach), Vec2::new(half, 0.0), Vec2::new(-half, reach)],
        Facing::Down => [Vec2::new(-reach, -half), Vec2::new(0.0, half), Vec2::new(reach, -half)],
        Facing::Up => [Vec2::new(-reach, half), Vec2::new(0.0, -half), Vec2::new(reach, half)],
    };
    let placed: [Vec2; 3] = points.map(|point| center + point);
    painter.polyline(&placed, thickness, color, false);
}

// a right pointing arrow head turned clockwise by the given quarter turns, for arrows that turn as they open
pub(crate) fn turned(painter: &mut Painter, center: Vec2, size: f32, quarters: f32, thickness: f32, color: Color) {
    let reach: f32 = size * shape::SPAN;
    let half: f32 = reach * 0.5;
    let turn: Vec2 = Vec2::from_angle(quarters * std::f32::consts::FRAC_PI_2);
    let points: [Vec2; 3] = [Vec2::new(-half, -reach), Vec2::new(half, 0.0), Vec2::new(-half, reach)];
    let placed: [Vec2; 3] = points.map(|point| center + turn.rotate(point));
    painter.polyline(&placed, thickness, color, false);
}

// a solid triangle turning from right to down as it opens
pub(crate) fn caret(painter: &mut Painter, rect: Rect, open: f32, color: Color) {
    let reach: f32 = rect.w * (0.5 - shape::INSET);
    let turn: Vec2 = Vec2::from_angle(open.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2);
    let point = |x: f32, y: f32| rect.center() + turn.rotate(Vec2::new(x, y));
    painter.triangle([point(-reach, -reach), point(reach, 0.0), point(-reach, reach)], color);
}

// two crossed strokes for close buttons
pub(crate) fn cross(painter: &mut Painter, center: Vec2, size: f32, thickness: f32, color: Color) {
    let reach: f32 = size * shape::SPAN;
    painter.line(center - Vec2::splat(reach), center + Vec2::splat(reach), thickness, color);
    painter.line(center + Vec2::new(-reach, reach), center + Vec2::new(reach, -reach), thickness, color);
}

// a square icon box of the given side centred vertically at the left of a rect
pub(crate) fn slot(rect: Rect, left: f32, side: f32) -> Rect {
    Rect::new(left, rect.y + (rect.h - side) * 0.5, side, side)
}
