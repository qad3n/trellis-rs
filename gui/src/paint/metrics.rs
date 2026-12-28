use super::grid::snapSize;
use trellis_core::math::Rect;

mod arc {
    // the coverage ramp is one pixel so a smaller radius renders as a chipped corner
    pub const MIN_PIXELS: f32 = 3.0;
    // a ring with no inner curve fills its corner pixel solid
    pub const MIN_INNER_PIXELS: f32 = 2.0;
}

// the outer rect, border and radius a rounded box draws with, in logical units on the device grid
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoxMetrics {
    pub m_outer: Rect,
    pub m_border: f32,
    pub m_radius: f32,
}

impl BoxMetrics {
    // outer is already snapped, border becomes whole device pixels and both stay within half the short side
    pub fn measure(outer: Rect, radius: f32, border: f32, scale: f32) -> Self {
        let half: f32 = (outer.w.min(outer.h) * 0.5).max(0.0);
        let border: f32 = if border <= 0.0 {
            0.0
        } else {
            snapSize(border, scale).min(half)
        };
        let radius: f32 = if radius <= 0.0 {
            0.0
        } else {
            held(radius, border, scale).min(half)
        };
        Self { m_outer: outer, m_border: border, m_radius: radius }
    }

    pub fn empty(&self) -> bool { self.m_outer.w <= 0.0 || self.m_outer.h <= 0.0 }

    pub fn inner(&self) -> Rect { self.m_outer.inset(self.m_border) }

    pub fn innerRadius(&self) -> f32 { (self.m_radius - self.m_border).max(0.0) }
}

// a radius of at least three pixels, and two past the border so the inner curve exists
fn held(radius: f32, border: f32, scale: f32) -> f32 {
    let pixel: f32 = if scale > 0.0 { 1.0 / scale } else { 1.0 };
    let ring: f32 = if border > 0.0 {
        border + arc::MIN_INNER_PIXELS * pixel
    } else {
        0.0
    };
    snapSize(radius, scale).max(arc::MIN_PIXELS * pixel).max(ring)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOX: Rect = Rect::new(0.0, 0.0, 40.0, 20.0);

    #[test]
    fn noRadiusStaysSquare() {
        let metrics: BoxMetrics = BoxMetrics::measure(BOX, 0.0, 1.0, 1.0);
        assert_eq!((metrics.m_radius, metrics.m_border), (0.0, 1.0));
    }

    #[test]
    fn smallRadiiGrowToThreePixels() {
        assert_eq!(BoxMetrics::measure(BOX, 1.0, 0.0, 1.0).m_radius, 3.0);
        assert_eq!(BoxMetrics::measure(BOX, 1.0, 0.0, 2.0).m_radius, 1.5);
    }

    #[test]
    fn aBorderKeepsTheInnerCurve() {
        let metrics: BoxMetrics = BoxMetrics::measure(BOX, 3.0, 2.0, 1.0);
        assert_eq!(metrics.m_radius, 4.0);
        assert_eq!(metrics.innerRadius(), 2.0);
        assert_eq!(metrics.inner(), Rect::new(2.0, 2.0, 36.0, 16.0));
    }

    #[test]
    fn borderIsWholePixelsAndEverythingFitsHalfTheShortSide() {
        let metrics: BoxMetrics = BoxMetrics::measure(BOX, 50.0, 0.4, 1.0);
        assert_eq!((metrics.m_border, metrics.m_radius), (1.0, 10.0));

        let thick: BoxMetrics = BoxMetrics::measure(Rect::new(0.0, 0.0, 6.0, 4.0), 0.0, 9.0, 1.0);
        assert_eq!(thick.m_border, 2.0);

        assert!(BoxMetrics::measure(Rect::new(0.0, 0.0, 0.0, 4.0), 2.0, 1.0, 1.0).empty());
    }
}
