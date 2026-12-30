use crate::paint::Painter;
use crate::theme::Style;
use crate::theme::shape::ArrowShape;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Facing {
    Left,
    Right,
    Down,
    Up,
}

// solid arrow heads keep one small size
mod arrow {
    pub const REACH: f32 = 3.0;
    pub const HALF: f32 = 1.5;
}

fn solid(skin: &Style) -> bool { skin.glyph.arrow == ArrowShape::Solid }

// half length and half depth of an arrow head
fn extent(size: f32, skin: &Style) -> (f32, f32) {
    if solid(skin) {
        return (arrow::REACH, arrow::HALF);
    }

    let reach: f32 = size * skin.glyph.span;
    (reach, reach * 0.5)
}

fn stroke(painter: &mut Painter, points: [Vec2; 3], thickness: f32, color: Color, skin: &Style) {
    if solid(skin) {
        painter.triangle(points, color);
    } else {
        painter.polyline(&points, thickness, color, false);
    }
}

// an arrow head pointing the given way
pub(crate) fn chevron(
    painter: &mut Painter,
    center: Vec2,
    size: f32,
    facing: Facing,
    thickness: f32,
    color: Color,
    skin: &Style,
) {
    let (reach, half): (f32, f32) = extent(size, skin);
    let points: [Vec2; 3] = match facing {
        Facing::Left => [Vec2::new(half, -reach), Vec2::new(-half, 0.0), Vec2::new(half, reach)],
        Facing::Right => [Vec2::new(-half, -reach), Vec2::new(half, 0.0), Vec2::new(-half, reach)],
        Facing::Down => [Vec2::new(-reach, -half), Vec2::new(0.0, half), Vec2::new(reach, -half)],
        Facing::Up => [Vec2::new(-reach, half), Vec2::new(0.0, -half), Vec2::new(reach, half)],
    };
    let placed: [Vec2; 3] = points.map(|point| center + point);
    stroke(painter, placed, thickness, color, skin);
}

// a right pointing arrow head turned clockwise by the given quarter turns, for arrows that turn as they open
pub(crate) fn turned(
    painter: &mut Painter,
    center: Vec2,
    size: f32,
    quarters: f32,
    thickness: f32,
    color: Color,
    skin: &Style,
) {
    let (reach, half): (f32, f32) = extent(size, skin);
    let turn: Vec2 = Vec2::from_angle(quarters * std::f32::consts::FRAC_PI_2);
    let points: [Vec2; 3] = [Vec2::new(-half, -reach), Vec2::new(half, 0.0), Vec2::new(-half, reach)];
    let placed: [Vec2; 3] = points.map(|point| center + turn.rotate(point));
    stroke(painter, placed, thickness, color, skin);
}

// a solid triangle turning from right to down as it opens
pub(crate) fn caret(painter: &mut Painter, rect: Rect, open: f32, color: Color, skin: &Style) {
    let reach: f32 = rect.w * (0.5 - skin.glyph.inset);
    let turn: Vec2 = Vec2::from_angle(open.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2);
    let point = |x: f32, y: f32| rect.center() + turn.rotate(Vec2::new(x, y));
    painter.triangle([point(-reach, -reach), point(reach, 0.0), point(-reach, reach)], color);
}

// a solid triangle that fills a rect and points down
pub(crate) fn wedge(painter: &mut Painter, rect: Rect, color: Color) {
    let tip: Vec2 = Vec2::new(rect.center().x, rect.bottom());
    painter.triangle([rect.pos(), Vec2::new(rect.right(), rect.y), tip], color);
}

// a solid triangle that fills a rect and points up or down
pub(crate) fn pointer(painter: &mut Painter, rect: Rect, up: bool, color: Color) {
    if !up {
        wedge(painter, rect, color);
        return;
    }

    let tip: Vec2 = Vec2::new(rect.center().x, rect.y);
    painter.triangle([Vec2::new(rect.x, rect.bottom()), tip, Vec2::new(rect.right(), rect.bottom())], color);
}

// an open arrow head that fills a rect and points down
pub(crate) fn hook(painter: &mut Painter, rect: Rect, thickness: f32, color: Color) {
    let points: [Vec2; 3] = [rect.pos(), Vec2::new(rect.center().x, rect.bottom()), Vec2::new(rect.right(), rect.y)];
    painter.polyline(&points, thickness, color, false);
}

// two crossed strokes for close buttons
pub(crate) fn cross(painter: &mut Painter, center: Vec2, size: f32, thickness: f32, color: Color, skin: &Style) {
    let reach: f32 = size * skin.glyph.span;
    painter.line(center - Vec2::splat(reach), center + Vec2::splat(reach), thickness, color);
    painter.line(center + Vec2::new(-reach, reach), center + Vec2::new(reach, -reach), thickness, color);
}

// a check mark inside a box
pub(crate) fn tick(painter: &mut Painter, rect: Rect, thickness: f32, color: Color) {
    let points: [Vec2; 3] = [Vec2::new(0.24, 0.52), Vec2::new(0.43, 0.71), Vec2::new(0.76, 0.31)];
    let placed: [Vec2; 3] = points.map(|point| rect.pos() + rect.size() * point);
    painter.polyline(&placed, thickness, color, false);
}

// a square icon box of the given side centred vertically at the left of a rect
pub(crate) fn slot(rect: Rect, left: f32, side: f32) -> Rect {
    Rect::new(left, rect.y + (rect.h - side) * 0.5, side, side)
}
