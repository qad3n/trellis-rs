use trellis_core::Vec2;
use trellis_core::math::Rect;

// values are logical units, scale is device pixels per unit and phase is where the local origin
// sits on the device grid so snapping follows scroll offsets and nested origins

// one edge reached by two sums differs by less
const TIE: f32 = 1.0 / 256.0;

// half to even would give equal spans different pixel counts
pub fn roundHalfUp(value: f32) -> f32 { (value + 0.5 + TIE).floor() }

pub fn snap(value: f32, scale: f32, phase: f32) -> f32 {
    if scale <= 0.0 {
        return value;
    }

    roundHalfUp((value + phase) * scale) / scale - phase
}

// whole device pixels that fit into a length
pub fn snapDown(size: f32, scale: f32) -> f32 {
    if scale <= 0.0 {
        return size;
    }

    (size * scale + TIE).floor() / scale
}

// a thickness in whole device pixels and never less than one
pub fn snapSize(size: f32, scale: f32) -> f32 {
    if scale <= 0.0 {
        return size;
    }

    roundHalfUp(size * scale).max(1.0) / scale
}

// size of art drawn on own pixel grid as whole multiple of that grid
pub fn snapArt(size: f32, scale: f32) -> f32 {
    if scale <= 0.0 {
        return size;
    }

    size * roundHalfUp(scale).max(1.0) / scale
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

// same pixel count on every row
pub fn snapFixed(rect: Rect, scale: f32, phase: Vec2) -> Rect {
    let size: Vec2 = Vec2::new(snapSize(rect.w, scale), snapSize(rect.h, scale));
    let left: f32 = snapBand(rect.x, rect.w, size.x, scale, phase.x);
    let top: f32 = snapBand(rect.y, rect.h, size.y, scale, phase.y);
    Rect::fromPosSize(Vec2::new(left, top), size)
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

// an area cut into tiles from its top left, the last ones shorter
pub fn tiles(area: Rect, size: Vec2) -> impl Iterator<Item = Rect> {
    let filled: bool = area.w > 0.0 && area.h > 0.0 && size.x > 0.0 && size.y > 0.0;
    let count = |length: f32, step: f32| {
        if filled {
            (length / step).ceil() as u32
        } else {
            0
        }
    };
    let (columns, rows): (u32, u32) = (count(area.w, size.x), count(area.h, size.y));
    (0..rows).flat_map(move |row| {
        (0..columns).map(move |column| {
            let at: Vec2 = area.pos() + size * Vec2::new(column as f32, row as f32);
            Rect::fromPosSize(at, size).intersection(&area)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighboursShareTheirEdgeAtAnyScale() {
        const STRIPS: usize = 8;
        for (scale, height) in
            [1.1, 1.25, 1.5, 1.75].into_iter().flat_map(|scale| [20.8, 21.0, 20.0].map(|h| (scale, h)))
        {
            for start in 0..400 {
                let top: f32 = start as f32 * 0.1;
                let step: f32 = height / STRIPS as f32;
                let strip =
                    |index: usize| snapRect(Rect::new(0.0, top + step * index as f32, 10.0, step), scale, Vec2::ZERO);
                for index in 1..STRIPS {
                    let (above, below): (Rect, Rect) = (strip(index - 1), strip(index));
                    assert!((above.bottom() - below.y).abs() * scale < 0.1, "{scale} {top} {index}");
                }
            }
        }
    }

    #[test]
    fn aSmallMarkKeepsItsPixelsOnEveryRow() {
        for scale in [1.0, 1.1, 1.25, 1.5] {
            let want: f32 = roundHalfUp(8.0 * scale);
            for step in 0..200 {
                let mark: Rect =
                    snapFixed(Rect::new(step as f32 * 0.37, step as f32 * 0.21, 8.0, 8.0), scale, Vec2::ZERO);
                assert!(near(mark.w * scale, want) && near(mark.h * scale, want), "{scale} {step}");
            }
        }
    }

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
    fn artKeepsWholeMultiplesOfItsGrid() {
        const ART: f32 = 40.0;
        for (scale, pixels) in [(0.75, 40.0), (1.0, 40.0), (1.25, 40.0), (1.5, 80.0), (2.0, 80.0)] {
            assert!((snapArt(ART, scale) * scale - pixels).abs() < 0.001);
        }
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

    #[test]
    fn tilesCoverAnAreaOnce() {
        let area: Rect = Rect::new(3.0, 4.0, 50.0, 25.0);
        let tiles: Vec<Rect> = tiles(area, Vec2::splat(16.0)).collect();
        assert_eq!(tiles.len(), 8);

        assert_eq!(tiles.iter().map(|tile| tile.w * tile.h).sum::<f32>(), area.w * area.h);

        assert!(tiles.iter().all(|tile| area.encloses(tile) && *tile == tile.snapped()));

        assert_eq!(super::tiles(area, Vec2::ZERO).count(), 0);
    }
}
