use super::tree::{Cut, Drop, Side, Span};
use trellis_core::Vec2;
use trellis_core::math::Rect;

mod limits {
    // a split never hands either side less than this share, even when the window is tiny
    pub const MIN_RATIO: f32 = 0.05;
    pub const MAX_RATIO: f32 = 0.95;
    // share of a stack's short distance to an edge that splits instead of joining
    pub const SPLIT_ZONE: f32 = 0.25;
    // share of each side when a ratio is broken
    pub const EVEN: f32 = 0.5;
}

// a split ratio both sides can live with, a broken one shares evenly
pub fn fitRatio(ratio: f32) -> f32 {
    if ratio.is_finite() {
        ratio.clamp(limits::MIN_RATIO, limits::MAX_RATIO)
    } else {
        limits::EVEN
    }
}

// keeps both sides of a split at their least size when the room allows it
pub fn held(ratio: f32, extent: f32, [before, after]: [f32; 2]) -> f32 {
    let needed: f32 = before + after;
    if needed <= 0.0 {
        return ratio;
    }

    if extent <= needed {
        return before / needed;
    }
    ratio.clamp(before / extent, 1.0 - after / extent)
}

// the grab strip of a split handle centred on its cut
pub fn handle(span: &Span, width: f32) -> Rect {
    let area: Rect = span.m_area;
    let start: f32 = span.m_at - width * 0.5;
    match span.m_cut {
        Cut::Columns => Rect::new(start, area.y, width, area.h),
        Cut::Rows => Rect::new(area.x, start, area.w, width),
    }
}

// the ratio a pointer at this spot gives a split handle
pub fn ratioAt(span: &Span, pointer: Vec2) -> f32 {
    let (start, extent, at): (f32, f32, f32) = match span.m_cut {
        Cut::Columns => (span.m_area.x, span.m_area.w, pointer.x),
        Cut::Rows => (span.m_area.y, span.m_area.h, pointer.y),
    };
    if extent <= 0.0 {
        return limits::EVEN;
    }

    (at - start) / extent
}

// the two parts of an area and where the cut runs, on a whole pixel so panel edges stay sharp
pub fn cutRect(area: Rect, cut: Cut, ratio: f32) -> (Rect, Rect, f32) {
    match cut {
        Cut::Columns => {
            let width: f32 = (area.w * ratio).round();
            let at: f32 = area.x + width;
            (Rect::new(area.x, area.y, width, area.h), Rect::new(at, area.y, area.w - width, area.h), at)
        }

        Cut::Rows => {
            let height: f32 = (area.h * ratio).round();
            let at: f32 = area.y + height;
            (Rect::new(area.x, area.y, area.w, height), Rect::new(area.x, at, area.w, area.h - height), at)
        }
    }
}

// the part of a rect one side takes, share between 0 and 1
pub fn sideRect(rect: Rect, side: Side, share: f32) -> Rect {
    let (width, height): (f32, f32) = (rect.w * share, rect.h * share);
    match side {
        Side::Left => Rect::new(rect.x, rect.y, width, rect.h),
        Side::Right => Rect::new(rect.right() - width, rect.y, width, rect.h),
        Side::Top => Rect::new(rect.x, rect.y, rect.w, height),
        Side::Bottom => Rect::new(rect.x, rect.bottom() - height, rect.w, height),
    }
}

fn closest(sides: [(Side, f32); 4]) -> (Side, f32) {
    sides.into_iter().fold((Side::Left, f32::MAX), |best, side| if side.1 < best.1 { side } else { best })
}

// the side of a rect nearest the point and how far in it is as a share of that axis
fn nearest(rect: Rect, point: Vec2) -> (Side, f32) {
    let across: f32 = (point.x - rect.x) / rect.w.max(1.0);
    let down: f32 = (point.y - rect.y) / rect.h.max(1.0);
    closest([(Side::Left, across), (Side::Right, 1.0 - across), (Side::Top, down), (Side::Bottom, 1.0 - down)])
}

// the dock edge the point sits within the band of, measured in pixels so a wide dock has no dead corners
fn edge(area: Rect, point: Vec2, band: f32) -> Option<Side> {
    let (side, reach): (Side, f32) = closest([
        (Side::Left, point.x - area.x),
        (Side::Right, area.right() - point.x),
        (Side::Top, point.y - area.y),
        (Side::Bottom, area.bottom() - point.y),
    ]);
    (reach < band).then_some(side)
}

// where a tab dropped at the pointer goes, the dock edge band wraps the root
pub fn aim(pointer: Vec2, area: Rect, stacks: &[(u32, Rect)], strip: f32, band: f32) -> Drop {
    if !area.contains(pointer) {
        return Drop::Outside;
    }

    if let Some(side) = edge(area, pointer, band) {
        return Drop::Edge(side);
    }

    let Some((id, rect)) = stacks.iter().find(|(_, rect)| rect.contains(pointer)) else {
        return Drop::Outside;
    };

    // split zones share the room under the tab strip so a short panel keeps a top zone
    let body: Rect = Rect::new(rect.x, rect.y + strip, rect.w, rect.h - strip);
    if !body.contains(pointer) {
        return Drop::Join(*id);
    }

    let (side, depth): (Side, f32) = nearest(body, pointer);
    if depth < limits::SPLIT_ZONE {
        return Drop::Split(*id, side);
    }
    Drop::Join(*id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropsAimAtEdgesStripsAndSplitZones() {
        let area: Rect = Rect::new(0.0, 0.0, 400.0, 300.0);
        let stacks: [(u32, Rect); 2] =
            [(1, Rect::new(0.0, 0.0, 200.0, 300.0)), (2, Rect::new(200.0, 0.0, 200.0, 300.0))];
        let aimed = |x: f32, y: f32| aim(Vec2::new(x, y), area, &stacks, 30.0, 10.0);
        assert_eq!(aimed(3.0, 150.0), Drop::Edge(Side::Left));
        assert_eq!(aimed(100.0, 20.0), Drop::Join(1));
        assert_eq!(aimed(100.0, 150.0), Drop::Join(1));
        assert_eq!(aimed(30.0, 150.0), Drop::Split(1, Side::Left));
        assert_eq!(aimed(100.0, 280.0), Drop::Split(1, Side::Bottom));
        assert_eq!(aimed(300.0, 150.0), Drop::Join(2));
        assert_eq!(aimed(500.0, 150.0), Drop::Outside);
    }

    #[test]
    fn edgesAndSplitZonesHoldInLongAndShortRooms() {
        let wide: Rect = Rect::new(0.0, 0.0, 400.0, 1600.0);
        let tall: [(u32, Rect); 1] = [(1, wide)];
        assert_eq!(aim(Vec2::new(15.0, 20.0), wide, &tall, 30.0, 16.0), Drop::Edge(Side::Left));

        let area: Rect = Rect::new(0.0, 0.0, 400.0, 300.0);
        let short: [(u32, Rect); 1] = [(2, Rect::new(0.0, 200.0, 400.0, 100.0))];
        assert_eq!(aim(Vec2::new(200.0, 240.0), area, &short, 30.0, 10.0), Drop::Split(2, Side::Top));
        assert_eq!(aim(Vec2::new(200.0, 220.0), area, &short, 30.0, 10.0), Drop::Join(2));
    }

    #[test]
    fn handlesTurnPointersIntoRatios() {
        let span: Span = Span {
            m_index: 0,
            m_cut: Cut::Rows,
            m_area: Rect::new(0.0, 100.0, 50.0, 200.0),
            m_at: 0.0,
            m_least: [0.0; 2],
        };
        assert_eq!(ratioAt(&span, Vec2::new(0.0, 150.0)), 0.25);
        assert_eq!(sideRect(Rect::new(0.0, 0.0, 100.0, 50.0), Side::Right, 0.5), Rect::new(50.0, 0.0, 50.0, 50.0));
    }
}
