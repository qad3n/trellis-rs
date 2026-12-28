use trellis_core::Vec2;
use trellis_core::math::Rect;

// values are logical units, scale is device pixels per unit and phase is where the local origin
// sits on the device grid so snapping follows scroll offsets and nested origins

// half to even would give equal spans different pixel counts
pub fn roundHalfUp(value: f32) -> f32 { (value + 0.5).floor() }

pub fn snap(value: f32, scale: f32, phase: f32) -> f32 {
    if scale <= 0.0 {
        return value;
    }

    roundHalfUp((value + phase) * scale) / scale - phase
}

// a thickness in whole device pixels and never less than one
pub fn snapSize(size: f32, scale: f32) -> f32 {
    if scale <= 0.0 {
        return size;
    }

    roundHalfUp(size * scale).max(1.0) / scale
}

// start of a band of the snapped size centred where the requested band was
pub fn snapBand(start: f32, size: f32, snapped: f32, scale: f32, phase: f32) -> f32 {
    if scale <= 0.0 {
        return start;
    }

    let centre: f32 = (start + phase + size * 0.5) * scale;
    roundHalfUp(centre - snapped * scale * 0.5) / scale - phase
}

// snaps each edge so neighbours share an edge with no gap or overlap
pub fn snapRect(rect: Rect, scale: f32, phase: Vec2) -> Rect {
    let left: f32 = snap(rect.x, scale, phase.x);
    let top: f32 = snap(rect.y, scale, phase.y);
    let right: f32 = snap(rect.right(), scale, phase.x);
    let bottom: f32 = snap(rect.bottom(), scale, phase.y);
    Rect::new(left, top, right - left, bottom - top)
}

// a thin rect as a band of whole device pixels across its short side, edges snapped along the long one
pub fn snapStroke(rect: Rect, scale: f32, phase: Vec2) -> Rect {
    if rect.w <= rect.h {
        let thin: f32 = snapSize(rect.w, scale);
        let left: f32 = snapBand(rect.x, rect.w, thin, scale, phase.x);
        let top: f32 = snap(rect.y, scale, phase.y);
        return Rect::new(left, top, thin, snap(rect.bottom(), scale, phase.y) - top);
    }

    let thick: f32 = snapSize(rect.h, scale);
    let top: f32 = snapBand(rect.y, rect.h, thick, scale, phase.y);
    let left: f32 = snap(rect.x, scale, phase.x);
    Rect::new(left, top, snap(rect.right(), scale, phase.x) - left, thick)
}

// a device rect grown to whole pixels, for scissors that must never cut a covered pixel
pub fn outward(rect: Rect) -> Rect {
    let left: f32 = rect.x.floor();
    let top: f32 = rect.y.floor();
    Rect::new(left, top, rect.right().ceil() - left, rect.bottom().ceil() - top)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCALE: f32 = 1.25;

    fn near(value: f32, want: f32) -> bool { (value - want).abs() < 0.0001 }

    fn device(value: f32) -> f32 { value * SCALE }

    #[test]
    fn halvesRoundUpNeverToEven() {
        assert_eq!(roundHalfUp(0.5), 1.0);
        assert_eq!(roundHalfUp(1.5), 2.0);
        assert_eq!(roundHalfUp(2.5), 3.0);
        assert_eq!(roundHalfUp(-0.5), 0.0);
    }

    #[test]
    fn snappedValuesLandOnWholeDevicePixels() {
        for value in [0.3, 1.0, 2.2, 7.9] {
            let pixels: f32 = device(snap(value, SCALE, 0.0));
            assert!(near(pixels, pixels.round()), "{value}");
        }
        assert_eq!(snap(3.0, 0.0, 0.0), 3.0);
    }

    #[test]
    fn phaseMovesTheGridWithTheOrigin() {
        let phase: f32 = 0.3;
        let local: f32 = snap(2.0, SCALE, phase);
        let pixels: f32 = device(local + phase);
        assert!(near(pixels, pixels.round()));
    }

    #[test]
    fn neighboursShareAnEdge() {
        let left: Rect = snapRect(Rect::new(0.0, 0.0, 3.3, 1.0), SCALE, Vec2::ZERO);
        let right: Rect = snapRect(Rect::new(3.3, 0.0, 3.3, 1.0), SCALE, Vec2::ZERO);
        assert!(near(left.right(), right.x));
    }

    #[test]
    fn strokesKeepAtLeastOnePixelCentredOnTheRequest() {
        assert!(near(device(snapSize(0.1, SCALE)), 1.0));
        assert!(near(device(snapSize(2.0, SCALE)), 3.0));

        let band: Rect = snapStroke(Rect::new(0.0, 10.0, 20.0, 0.5), SCALE, Vec2::ZERO);
        assert!(near(device(band.h), 1.0));
        assert!(near(device(band.y), device(band.y).round()));
        assert!((device(band.y) - device(10.25)).abs() <= 1.0);

        let upright: Rect = snapStroke(Rect::new(4.0, 0.0, 1.0, 9.0), SCALE, Vec2::ZERO);
        assert!(near(device(upright.w), 1.0));
    }

    #[test]
    fn clipsGrowOutwardToWholePixels() {
        assert_eq!(outward(Rect::new(1.2, 0.8, 2.0, 2.0)), Rect::new(1.0, 0.0, 3.0, 3.0));
    }
}
