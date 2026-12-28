use crate::paint::Painter;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// share of the icon box a glyph spans so its strokes stay off the edge
const SPAN: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Facing {
    Left,
    Right,
    Down,
    Up,
}

// an open arrow head pointing the given way
pub(crate) fn chevron(painter: &mut Painter, center: Vec2, size: f32, facing: Facing, thickness: f32, color: Color) {
    let reach: f32 = size * SPAN;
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
    let reach: f32 = size * SPAN;
    let half: f32 = reach * 0.5;
    let turn: Vec2 = Vec2::from_angle(quarters * std::f32::consts::FRAC_PI_2);
    let points: [Vec2; 3] = [Vec2::new(-half, -reach), Vec2::new(half, 0.0), Vec2::new(-half, reach)];
    let placed: [Vec2; 3] = points.map(|point| center + turn.rotate(point));
    painter.polyline(&placed, thickness, color, false);
}

// two crossed strokes for close buttons
pub(crate) fn cross(painter: &mut Painter, center: Vec2, size: f32, thickness: f32, color: Color) {
    let reach: f32 = size * SPAN;
    painter.line(center - Vec2::splat(reach), center + Vec2::splat(reach), thickness, color);
    painter.line(center + Vec2::new(-reach, reach), center + Vec2::new(reach, -reach), thickness, color);
}

// a check mark inside the box
pub(crate) fn tick(painter: &mut Painter, rect: Rect, thickness: f32, color: Color) {
    let center: Vec2 = rect.center();
    let reach: f32 = rect.w.min(rect.h) * SPAN;
    let elbow: f32 = reach * 0.3;
    let rise: f32 = reach * 0.7;
    let points: [Vec2; 3] =
        [center + Vec2::new(-reach, 0.0), center + Vec2::new(-elbow, rise), center + Vec2::new(reach, -rise)];
    painter.polyline(&points, thickness, color, false);
}

// a square icon box of the given side centred vertically at the left of a rect
pub(crate) fn slot(rect: Rect, left: f32, side: f32) -> Rect {
    Rect::new(left, rect.y + (rect.h - side) * 0.5, side, side)
}
