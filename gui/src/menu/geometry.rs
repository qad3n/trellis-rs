use crate::paint::grid;
use layout::{gaps, window};
use trellis_core::Vec2;
use trellis_core::math::Rect;

pub(crate) mod layout {
    use trellis_core::math::Color;

    // darkens what is behind popups and held buttons
    pub const VEIL: Color = Color::BLACK;

    pub mod window {
        pub const AT: f32 = 50.0;
        pub const WIDTH: f32 = 850.0;
        pub const HEIGHT: f32 = 750.0;
        pub const BAND: f32 = 32.0;
        // resize distance on both sides of the border
        pub const REACH: f32 = 10.0;
        // least width of band left on screen
        pub const GRIP: f32 = 80.0;
    }

    pub mod gaps {
        pub const PAD: f32 = 10.0;
        pub const TABS: f32 = 88.0;
        pub const MARGIN: f32 = 12.0;
        pub const HEADER: f32 = 40.0;
    }
}

// where the parts of the window sit
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    pub(crate) m_sidebar: Rect,
    pub(crate) m_tabs: Rect,
    pub(crate) m_panel: Rect,
    // the inside of the panel
    pub(crate) m_grid: Rect,
}

impl Layout {
    pub(crate) fn new(rect: Rect) -> Self {
        let half: f32 = gaps::PAD * 0.5;
        let (_, body): (Rect, Rect) = rect.splitTop(window::BAND + gaps::PAD);
        let tall: f32 = (body.h - half).max(0.0);
        let tabs: Rect = Rect::new(rect.x + gaps::PAD, body.y, gaps::TABS, tall);
        let sidebar: Rect = Rect::new(rect.x + half, body.y, gaps::TABS + gaps::PAD, tall);
        let left: f32 = sidebar.right();
        let panel: Rect = Rect::new(left, body.y, rect.right() - half - left, tall);
        Self { m_sidebar: sidebar, m_tabs: tabs, m_panel: panel, m_grid: panel.inset(gaps::MARGIN) }
    }

    // the part of the panel that scrolls
    pub(crate) fn view(&self, header: bool) -> Rect {
        let taken: f32 = if header { gaps::HEADER } else { 0.0 };
        self.m_grid.splitTop(taken).1
    }
}

// the sides of a window under the pointer
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Edges {
    pub(crate) m_left: bool,
    pub(crate) m_right: bool,
    pub(crate) m_top: bool,
    pub(crate) m_bottom: bool,
}

impl Edges {
    // the sides within reach of the point
    pub(crate) fn at(rect: Rect, point: Vec2) -> Self {
        if !rect.inset(-window::REACH).contains(point) || rect.inset(window::REACH).contains(point) {
            return Self::default();
        }

        Self {
            m_left: point.x < rect.x + window::REACH,
            m_right: point.x > rect.right() - window::REACH,
            m_top: point.y < rect.y + window::REACH,
            m_bottom: point.y > rect.bottom() - window::REACH,
        }
    }

    pub(crate) fn any(self) -> bool { self != Self::default() }

    // the sides across stay in place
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

pub(crate) fn least(screen: Vec2) -> Vec2 { Vec2::new(window::WIDTH, window::HEIGHT).min(screen) }

pub(crate) fn clamped(rect: Rect, screen: Vec2) -> Rect {
    let size: Vec2 = rect.size().max(least(screen)).min(screen);
    let rim: f32 = window::GRIP + window::REACH;
    let x: f32 = rect.x.min(screen.x - rim).max(rim - size.x);
    let y: f32 = rect.y.min(screen.y - window::BAND).max(0.0);
    Rect::new(x, y, size.x, size.y)
}

pub(crate) fn snapped(rect: Rect, screen: Vec2, scale: f32) -> Rect {
    let whole = |value: f32| grid::roundHalfUp(value * scale) / scale;
    let size: Vec2 = Vec2::new(whole(rect.w), whole(rect.h)).max(least(screen));
    Rect::new(whole(rect.x), whole(rect.y), size.x, size.y)
}

pub(crate) fn rescaled(rect: Rect, ratio: f32, screen: Vec2) -> Rect {
    let size: Vec2 = rect.size().max(least(screen)).min(screen);
    let place: Vec2 = rect.center() * ratio - size * 0.5;
    Rect::fromPosSize(place.min(screen - size).max(Vec2::ZERO), size)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECT: Rect = Rect::new(100.0, 100.0, 900.0, 800.0);
    const SCREEN: Vec2 = Vec2::new(1920.0, 1080.0);

    #[test]
    fn edgesReachTenPixelsBothWays() {
        let left: Edges = Edges { m_left: true, ..Edges::default() };
        assert_eq!(Edges::at(RECT, Vec2::new(91.0, 400.0)), left);
        assert_eq!(Edges::at(RECT, Vec2::new(109.0, 400.0)), left);

        assert!(!Edges::at(RECT, Vec2::new(111.0, 400.0)).any());
        assert!(!Edges::at(RECT, Vec2::new(89.0, 400.0)).any());

        let corner: Edges = Edges { m_right: true, m_bottom: true, ..Edges::default() };
        assert_eq!(Edges::at(RECT, Vec2::new(995.0, 895.0)), corner);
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

    #[test]
    fn theBandStaysReachable() {
        assert_eq!(clamped(Rect::new(-5000.0, -20.0, 850.0, 750.0), SCREEN).pos(), Vec2::new(-760.0, 0.0));
        assert_eq!(clamped(Rect::new(5000.0, 5000.0, 850.0, 750.0), SCREEN).pos(), Vec2::new(1830.0, 1048.0));
    }

    #[test]
    fn aSmallScreenShrinksTheWindow() {
        let small: Vec2 = Vec2::new(640.0, 480.0);
        assert_eq!(clamped(RECT, small).size(), small);
        assert_eq!(clamped(Rect::new(0.0, 0.0, 10.0, 10.0), SCREEN).size(), Vec2::new(850.0, 750.0));
    }

    #[test]
    fn partsKeepTheirRoom() {
        let layout: Layout = Layout::new(Rect::new(50.0, 50.0, 850.0, 750.0));
        assert_eq!(layout.m_sidebar, Rect::new(55.0, 92.0, 98.0, 703.0));
        assert_eq!(layout.m_tabs, Rect::new(60.0, 92.0, 88.0, 703.0));
        assert_eq!(layout.m_panel, Rect::new(153.0, 92.0, 742.0, 703.0));
        assert_eq!(layout.view(false), Rect::new(165.0, 104.0, 718.0, 679.0));
        assert_eq!(layout.view(true), Rect::new(165.0, 144.0, 718.0, 639.0));
    }

    #[test]
    fn aNewScaleKeepsTheWindowAroundItsSpot() {
        let rect: Rect = Rect::new(500.0, 100.0, 850.0, 750.0);
        assert_eq!(rescaled(rect, 1.0, SCREEN), rect);
        assert_eq!(rescaled(rect, 2.0, SCREEN).pos(), Vec2::new(1070.0, 330.0));
    }

    #[test]
    fn snappingNeverGoesUnderTheLeast() {
        let rect: Rect = snapped(Rect::new(10.3, 10.3, 850.1, 750.0), SCREEN, 1.5);
        assert!((rect.x - 10.0).abs() < 0.001 && rect.w >= 850.0);
    }
}
