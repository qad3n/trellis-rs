use crate::paint::grid;
use crate::theme::Style;
use crate::theme::shape::RailMark;
use trellis_core::Vec2;
use trellis_core::math::Rect;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Layout {
    pub(crate) m_sidebar: Rect,
    pub(crate) m_tabs: Rect,
    pub(crate) m_panel: Rect,
    // inside of panel
    pub(crate) m_grid: Rect,
}

impl Layout {
    pub(crate) fn new(rect: Rect, skin: &Style) -> Self {
        let half: f32 = skin.menu.pad * 0.5;
        let (_, body): (Rect, Rect) = rect.splitTop(skin.menu.band + skin.menu.pad);
        let tall: f32 = (body.h - half).max(0.0);
        let rail: f32 = body.y + skin.side.above;
        let deep: f32 = (tall - skin.side.above).max(0.0);
        let tabs: Rect = Rect::new(rect.x + skin.menu.pad, rail, skin.menu.tabs, deep);
        let sidebar: Rect = Rect::new(rect.x + half, rail, skin.menu.tabs + skin.menu.pad, deep);
        let left: f32 = sidebar.right();
        let panel: Rect = Rect::new(left, body.y, rect.right() - half - left, tall);
        Self { m_sidebar: sidebar, m_tabs: tabs, m_panel: panel, m_grid: skin.menu.page(panel) }
    }

    // sub tab bar
    pub(crate) fn bar(&self, skin: &Style) -> Rect {
        match skin.subs.mark {
            RailMark::Whole => {
                let width: f32 = self.m_grid.w - skin.menu.reserve.unwrap_or(0.0);
                Rect::new(self.m_grid.x, self.m_grid.y, width, skin.subs.height)
            }

            RailMark::Join => self.m_panel.splitTop(skin.subs.height).0,
        }
    }

    // scrolled part of panel
    pub(crate) fn view(&self, header: bool, skin: &Style) -> Rect {
        if !header {
            return self.m_grid;
        }

        match skin.subs.mark {
            RailMark::Whole => self.m_grid.splitTop(skin.subs.height + skin.subs.gap).1,
            RailMark::Join => skin.menu.page(self.m_panel.splitTop(skin.subs.height).1),
        }
    }
}

pub(crate) fn least(screen: Vec2, skin: &Style) -> Vec2 { Vec2::new(skin.menu.width, skin.menu.height).min(screen) }

pub(crate) fn clamped(rect: Rect, screen: Vec2, skin: &Style) -> Rect {
    let size: Vec2 = rect.size().max(least(screen, skin)).min(screen);
    let rim: f32 = skin.menu.grip + skin.menu.reach;
    // a menu as large as the screen fills it
    let x: f32 = if size.x >= screen.x {
        0.0
    } else {
        rect.x.min(screen.x - rim).max(rim - size.x)
    };
    let y: f32 = if size.y >= screen.y {
        0.0
    } else {
        rect.y.min(screen.y - skin.menu.band.max(skin.menu.handle)).max(0.0)
    };
    Rect::new(x, y, size.x, size.y)
}

pub(crate) fn snapped(rect: Rect, screen: Vec2, scale: f32, skin: &Style) -> Rect {
    let whole = |value: f32| grid::roundHalfUp(value * scale) / scale;
    let size: Vec2 = Vec2::new(whole(rect.w), whole(rect.h)).max(least(screen, skin));
    Rect::new(whole(rect.x), whole(rect.y), size.x, size.y)
}

pub(crate) fn rescaled(rect: Rect, ratio: f32, screen: Vec2, skin: &Style) -> Rect {
    let size: Vec2 = rect.size().max(least(screen, skin)).min(screen);
    let place: Vec2 = rect.center() * ratio - size * 0.5;
    Rect::fromPosSize(place.min(screen - size).max(Vec2::ZERO), size)
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECT: Rect = Rect::new(100.0, 100.0, 900.0, 800.0);
    const SCREEN: Vec2 = Vec2::new(1920.0, 1080.0);

    #[test]
    fn theBandStaysReachable() {
        assert_eq!(
            clamped(Rect::new(-5000.0, -20.0, 850.0, 750.0), SCREEN, &Style::default()).pos(),
            Vec2::new(-760.0, 0.0)
        );
        assert_eq!(
            clamped(Rect::new(5000.0, 5000.0, 850.0, 750.0), SCREEN, &Style::default()).pos(),
            Vec2::new(1830.0, 1048.0)
        );
    }

    #[test]
    fn aSmallScreenShrinksTheWindow() {
        let small: Vec2 = Vec2::new(640.0, 480.0);
        assert_eq!(clamped(RECT, small, &Style::default()), Rect::fromPosSize(Vec2::ZERO, small));
        assert_eq!(clamped(Rect::new(0.0, 0.0, 10.0, 10.0), SCREEN, &Style::default()).size(), Vec2::new(850.0, 750.0));
    }

    #[test]
    fn partsKeepTheirRoom() {
        let layout: Layout = Layout::new(Rect::new(50.0, 50.0, 850.0, 750.0), &Style::default());
        assert_eq!(layout.m_sidebar, Rect::new(55.0, 92.0, 98.0, 703.0));
        assert_eq!(layout.m_tabs, Rect::new(60.0, 92.0, 88.0, 703.0));
        assert_eq!(layout.m_panel, Rect::new(153.0, 92.0, 742.0, 703.0));
        assert_eq!(layout.view(false, &Style::default()), Rect::new(165.0, 104.0, 718.0, 679.0));
        assert_eq!(layout.view(true, &Style::default()), Rect::new(165.0, 144.0, 718.0, 639.0));
    }

    #[test]
    fn aJoinedBarFillsThePanelTopAndThePageStartsUnderIt() {
        let mut skin: Style = Style::default();
        skin.subs.mark = RailMark::Join;

        let layout: Layout = Layout::new(Rect::new(50.0, 50.0, 850.0, 750.0), &skin);
        let (bar, rest): (Rect, Rect) = layout.m_panel.splitTop(skin.subs.height);
        assert_eq!(layout.bar(&skin), bar);
        assert_eq!(layout.view(true, &skin), skin.menu.page(rest));
        assert_eq!(layout.view(false, &skin), layout.m_grid);
    }

    #[test]
    fn marginsCanDifferOnEverySide() {
        let mut skin: Style = Style::default();
        skin.menu.pad = 0.0;
        skin.menu.band = 0.0;
        skin.menu.left = Some(20.0);
        skin.menu.bottom = Some(0.0);
        skin.side.above = 2.0;

        let layout: Layout = Layout::new(Rect::new(0.0, 0.0, 600.0, 500.0), &skin);
        assert_eq!(layout.m_sidebar, Rect::new(0.0, 2.0, 88.0, 498.0));
        assert_eq!(layout.m_grid, Rect::new(108.0, 12.0, 480.0, 488.0));
    }

    #[test]
    fn aNewScaleKeepsTheWindowAroundItsSpot() {
        let rect: Rect = Rect::new(500.0, 100.0, 850.0, 750.0);
        assert_eq!(rescaled(rect, 1.0, SCREEN, &Style::default()), rect);
        assert_eq!(rescaled(rect, 2.0, SCREEN, &Style::default()).pos(), Vec2::new(1070.0, 330.0));
    }

    #[test]
    fn snappingNeverGoesUnderTheLeast() {
        let rect: Rect = snapped(Rect::new(10.3, 10.3, 850.1, 750.0), SCREEN, 1.5, &Style::default());
        assert!((rect.x - 10.0).abs() < 0.001 && rect.w >= 850.0);
    }
}
