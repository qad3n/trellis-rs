use crate::host::Cursor;
use crate::paint::Painter;
use crate::theme::Style;
use trellis_core::Vec2;
use trellis_core::math::easing::smoothStep;
use trellis_core::math::{Color, Rect};

const SLICES: usize = 12;

// window sides under pointer
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Edges {
    pub(crate) m_left: bool,
    pub(crate) m_right: bool,
    pub(crate) m_top: bool,
    pub(crate) m_bottom: bool,
}

impl Edges {
    pub(crate) fn at(rect: Rect, point: Vec2, reach: f32) -> Self {
        if !rect.inset(-reach).contains(point) || rect.inset(reach).contains(point) {
            return Self::default();
        }

        Self {
            m_left: point.x < rect.x + reach,
            m_right: point.x > rect.right() - reach,
            m_top: point.y < rect.y + reach,
            m_bottom: point.y > rect.bottom() - reach,
        }
    }

    pub(crate) fn cursor(self) -> Cursor {
        match (self.m_left || self.m_right, self.m_top || self.m_bottom) {
            (true, true) if self.m_left == self.m_top => Cursor::ResizeFall,
            (true, true) => Cursor::ResizeRise,
            (true, false) => Cursor::ResizeColumn,
            (false, _) => Cursor::ResizeRow,
        }
    }

    // held sides stop at the screen and the others stay
    pub(crate) fn bounded(self, rect: Rect, screen: Rect) -> Rect {
        let left: f32 = if self.m_left {
            rect.x.max(screen.x)
        } else {
            rect.x
        };
        let top: f32 = if self.m_top {
            rect.y.max(screen.y)
        } else {
            rect.y
        };
        let right: f32 = if self.m_right {
            rect.right().min(screen.right())
        } else {
            rect.right()
        };
        let bottom: f32 = if self.m_bottom {
            rect.bottom().min(screen.bottom())
        } else {
            rect.bottom()
        };
        Rect::new(left, top, right - left, bottom - top)
    }

    pub(crate) fn any(self) -> bool { self != Self::default() }

    // opposite sides stay in place
    pub(crate) fn resize(self, start: Rect, delta: Vec2, least: Vec2) -> Rect {
        let (x, w): (f32, f32) = side(start.x, start.w, delta.x, least.x, [self.m_left, self.m_right]);
        let (y, h): (f32, f32) = side(start.y, start.h, delta.y, least.y, [self.m_top, self.m_bottom]);
        Rect::new(x, y, w, h)
    }
}

fn side(start: f32, size: f32, delta: f32, least: f32, held: [bool; 2]) -> (f32, f32) {
    match held {
        [true, _] => {
            let grown: f32 = (size - delta).max(least);
            (start + size - grown, grown)
        }

        [false, true] => (start, (size + delta).max(least)),
        [false, false] => (start, size),
    }
}

pub(crate) fn drawEdges(painter: &mut Painter, rect: Rect, edges: Edges, color: Color, skin: &Style) {
    if color.m_a <= 0.0 {
        return;
    }

    let thick: f32 = skin.menu.edge;
    let left: f32 = if edges.m_left { thick } else { 0.0 };
    let right: f32 = if edges.m_right { thick } else { 0.0 };
    let across: f32 = rect.w - left - right;
    let sides: [(bool, Rect); 4] = [
        (edges.m_left, Rect::new(rect.x, rect.y, thick, rect.h)),
        (edges.m_right, Rect::new(rect.right() - thick, rect.y, thick, rect.h)),
        (edges.m_top, Rect::new(rect.x + left, rect.y, across, thick)),
        (edges.m_bottom, Rect::new(rect.x + left, rect.bottom() - thick, across, thick)),
    ];
    for (_, side) in sides.into_iter().filter(|(lit, _)| *lit) {
        drawEdge(painter, side, color, skin);
    }
}

// line thinning out at both ends
fn drawEdge(painter: &mut Painter, side: Rect, color: Color, skin: &Style) {
    let upright: bool = side.h > side.w;
    let long: f32 = side.w.max(side.h);
    let cap: f32 = skin.menu.edge_taper.min(long * 0.5);
    let part = |from: f32, length: f32| {
        if upright {
            Rect::new(side.x, side.y + from, side.w, length)
        } else {
            Rect::new(side.x + from, side.y, length, side.h)
        }
    };
    let blend = |from: f32, to: f32| {
        let (from, to): (Color, Color) = (color.faded(from), color.faded(to));
        if upright {
            [from, from, to, to]
        } else {
            [from, to, to, from]
        }
    };
    painter.rect(part(cap, long - cap * 2.0), color);

    let step: f32 = cap / SLICES as f32;
    for index in 0..SLICES {
        let share = |place: usize| smoothStep(place as f32 / SLICES as f32);
        let (thin, thick): (f32, f32) = (share(index), share(index + 1));
        let away: f32 = step * index as f32;
        painter.gradient(part(away, step), blend(thin, thick));
        painter.gradient(part(long - away - step, step), blend(thick, thin));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECT: Rect = Rect::new(100.0, 100.0, 900.0, 800.0);

    #[test]
    fn edgesReachTenPixelsBothWays() {
        let left: Edges = Edges { m_left: true, ..Edges::default() };
        assert_eq!(Edges::at(RECT, Vec2::new(91.0, 400.0), 10.0), left);
        assert_eq!(Edges::at(RECT, Vec2::new(109.0, 400.0), 10.0), left);

        assert!(!Edges::at(RECT, Vec2::new(111.0, 400.0), 10.0).any());
        assert!(!Edges::at(RECT, Vec2::new(89.0, 400.0), 10.0).any());

        let corner: Edges = Edges { m_right: true, m_bottom: true, ..Edges::default() };
        assert_eq!(Edges::at(RECT, Vec2::new(995.0, 895.0), 10.0), corner);
    }

    #[test]
    fn resizingKeepsTheSideAcross() {
        let least: Vec2 = Vec2::new(850.0, 750.0);
        let left: Edges = Edges { m_left: true, m_top: true, ..Edges::default() };
        assert_eq!(left.resize(RECT, Vec2::new(-20.0, 10.0), least), Rect::new(80.0, 110.0, 920.0, 790.0));
        assert_eq!(left.resize(RECT, Vec2::new(200.0, 200.0), least), Rect::new(150.0, 150.0, 850.0, 750.0));

        let right: Edges = Edges { m_right: true, ..Edges::default() };
        assert_eq!(right.resize(RECT, Vec2::new(-200.0, 50.0), least), Rect::new(100.0, 100.0, 850.0, 800.0));
    }
}
