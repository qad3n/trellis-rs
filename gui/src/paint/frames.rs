use super::Painter;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

impl Painter {
    // a border with a line of one device pixel along both of its sides, only the corners when arms have a length
    pub fn borderEdged(&mut self, rect: Rect, thickness: f32, arm: Option<f32>, color: Color, edge: Color) {
        let outer: Rect = self.snap(rect);
        let (line, pixel): (f32, f32) = (self.whole(thickness), self.whole(0.0));
        for (inset, width, ink) in [(-pixel, pixel, edge), (line, pixel, edge), (0.0, line, color)] {
            let ring: Rect = outer.inset(inset);
            match arm {
                Some(arm) => self.corners(ring, width, arm - inset, ink),
                None => self.border(ring, width, ink),
            }
        }
    }

    fn corners(&mut self, rect: Rect, width: f32, arm: f32, color: Color) {
        if rect.w <= 0.0 || rect.h <= 0.0 || arm <= width {
            return;
        }

        let arm: Vec2 = Vec2::new(arm.min(rect.w * 0.5), arm.min(rect.h * 0.5));
        for x in [rect.x, rect.right() - arm.x] {
            for y in [rect.y, rect.bottom() - width] {
                self.rect(Rect::new(x, y, arm.x, width), color);
            }
        }

        for x in [rect.x, rect.right() - width] {
            for y in [rect.y + width, rect.bottom() - arm.y] {
                self.rect(Rect::new(x, y, width, arm.y - width), color);
            }
        }
    }

    // a bar one device pixel inside its backing, filled by a share from the bottom or from the left
    pub fn meter(&mut self, rect: Rect, share: f32, upright: bool, color: Color, back: Color) {
        let outer: Rect = self.snap(rect);
        let inner: Rect = outer.inset(self.whole(0.0));
        let share: f32 = share.clamp(0.0, 1.0);

        self.rect(outer, back);

        if inner.w <= 0.0 || inner.h <= 0.0 || share <= 0.0 {
            return;
        }

        let filled: Rect = if upright {
            let height: f32 = self.whole(inner.h * share);
            Rect::new(inner.x, inner.bottom() - height, inner.w, height)
        } else {
            Rect::new(inner.x, inner.y, self.whole(inner.w * share), inner.h)
        };
        self.rect(filled, color);
    }
}
