use crate::paint::Touch;
use trellis_core::Vec2;
use trellis_core::math::Rect;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MenuMotion {
    #[default]
    Fade,
    Zoom,
    ZoomFar,
    Swell,
    SlideBelow,
    SlideAbove,
    SlideLeft,
    SlideRight,
}

struct MotionRow {
    m_motion: MenuMotion,
    m_label: &'static str,
    m_scale: f32,
    // shares of the window's size
    m_shift: Vec2,
}

impl MotionRow {
    const fn new(motion: MenuMotion, label: &'static str, scale: f32, shift: Vec2) -> Self {
        Self { m_motion: motion, m_label: label, m_scale: scale, m_shift: shift }
    }
}

const ROWS: [MotionRow; 8] = [
    MotionRow::new(MenuMotion::Fade, "Fade", 1.0, Vec2::ZERO),
    MotionRow::new(MenuMotion::Zoom, "Zoom", 0.94, Vec2::ZERO),
    MotionRow::new(MenuMotion::ZoomFar, "Zoom Far", 0.8, Vec2::ZERO),
    MotionRow::new(MenuMotion::Swell, "Swell", 1.06, Vec2::ZERO),
    MotionRow::new(MenuMotion::SlideBelow, "Slide Below", 1.0, Vec2::new(0.0, 0.05)),
    MotionRow::new(MenuMotion::SlideAbove, "Slide Above", 1.0, Vec2::new(0.0, -0.05)),
    MotionRow::new(MenuMotion::SlideLeft, "Slide Left", 1.0, Vec2::new(-0.05, 0.0)),
    MotionRow::new(MenuMotion::SlideRight, "Slide Right", 1.0, Vec2::new(0.05, 0.0)),
];

impl MenuMotion {
    pub fn all() -> impl Iterator<Item = Self> { ROWS.iter().map(|row| row.m_motion) }

    pub fn label(self) -> &'static str { self.row().m_label }

    fn row(self) -> &'static MotionRow { ROWS.iter().find(|row| row.m_motion == self).unwrap_or(&ROWS[0]) }

    // how the window's shapes change at a light
    pub(crate) fn touch(self, rect: Rect, light: f32) -> Touch {
        let (row, remaining): (&MotionRow, f32) = (self.row(), 1.0 - light);
        if remaining <= 0.0 {
            return Touch::default();
        }

        Touch {
            m_pivot: rect.center(),
            m_scale: 1.0 + (row.m_scale - 1.0) * remaining,
            m_shift: row.m_shift * rect.size() * remaining,
            ..Touch::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RECT: Rect = Rect::new(100.0, 100.0, 800.0, 600.0);

    #[test]
    fn motionsEndAtRest() {
        assert!(MenuMotion::all().all(|motion| motion.touch(RECT, 1.0) == Touch::default()));
    }

    #[test]
    fn motionsScaleAroundTheCentreAndShiftByTheSize() {
        let zoom: Touch = MenuMotion::ZoomFar.touch(RECT, 0.5);
        assert_eq!(zoom.m_pivot, Vec2::new(500.0, 400.0));

        assert!((zoom.m_scale - 0.9).abs() < 0.0001);

        assert_eq!(MenuMotion::SlideAbove.touch(RECT, 0.0).m_shift, Vec2::new(0.0, -30.0));
    }
}
