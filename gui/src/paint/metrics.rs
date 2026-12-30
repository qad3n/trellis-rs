use super::grid::snapSize;
use trellis_core::math::Rect;

// outer rect and border on device grid
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxMetrics {
    pub m_outer: Rect,
    pub m_border: f32,
}

impl BoxMetrics {
    // expect snapped outer and cap border at half
    pub fn measure(outer: Rect, border: f32, scale: f32) -> Self {
        let half: f32 = (outer.w.min(outer.h) * 0.5).max(0.0);
        let border: f32 = if border <= 0.0 {
            0.0
        } else {
            snapSize(border, scale).min(half)
        };
        Self { m_outer: outer, m_border: border }
    }

    pub fn empty(&self) -> bool { self.m_outer.w <= 0.0 || self.m_outer.h <= 0.0 }

    pub fn inner(&self) -> Rect { self.m_outer.inset(self.m_border) }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: Rect = Rect::new(0.0, 0.0, 40.0, 20.0);

    #[test]
    fn theInsideStartsPastTheBorder() {
        assert_eq!(BoxMetrics::measure(BOX, 2.0, 1.0).inner(), Rect::new(2.0, 2.0, 36.0, 16.0));
        assert_eq!(BoxMetrics::measure(BOX, 0.0, 1.0).inner(), BOX);
    }

    #[test]
    fn aBorderIsWholePixelsWithinHalfTheShortSide() {
        assert_eq!(BoxMetrics::measure(BOX, 0.5, 1.0).m_border, 1.0);
        assert_eq!(BoxMetrics::measure(BOX, 30.0, 1.0).m_border, 10.0);
    }
}
