use super::{Gui, Id, Ui};
use crate::layout::{Align, Axis, Memory, Region};
use crate::theme::Fonts;
use trellis_core::math::Rect;

const KEY: &str = "zoom";

// a part of the interface drawn at its own size until endZoom
#[derive(Debug)]
#[must_use]
pub struct OpenZoom {
    m_factor: f32,
    m_fonts: Fonts,
}

pub(crate) fn sized(rect: Rect, by: f32) -> Rect { Rect::new(rect.x * by, rect.y * by, rect.w * by, rect.h * by) }

impl Gui {
    // every place kept in logical units follows the new size
    fn rescale(&mut self, factor: f32) {
        let by: f32 = 1.0 / factor;

        self.m_painter.rescale(factor);
        self.m_fonts.borrow_mut().setScale(self.m_painter.scale());
        self.m_input.rescale(by);

        self.m_screen = sized(self.m_screen, by);
        self.m_reveal = self.m_reveal.map(|rect| sized(rect, by));

        self.m_tip.m_at *= by;
        if let Some((_, rect, _)) = &mut self.m_tip.m_show {
            *rect = sized(*rect, by);
        }

        for (_, rect) in self.m_blockers.iter_mut().chain(&mut self.m_lastBlockers) {
            *rect = sized(*rect, by);
        }

        for rect in self.m_popupRects.iter_mut().chain(&mut self.m_lastPopupRects) {
            *rect = sized(*rect, by);
        }
    }
}

impl Ui<'_> {
    // text, widgets and pointer are this many times larger, laid out over the whole screen
    // type is sized to this body until endZoom, none keeps the theme
    pub fn beginZoom(&mut self, factor: f32, body: Option<f32>) -> OpenZoom {
        self.flushItem();

        let factor: f32 = if factor.is_finite() && factor > 0.0 {
            factor
        } else {
            1.0
        };
        self.m_gui.rescale(factor);

        let id: Id = self.makeId(KEY);
        let memory: Memory = self.memory(id);
        let (screen, gap): (Rect, f32) = (self.screen(), self.theme().spacing.snug);
        self.m_regions.push(Region::new(id, screen, Axis::Vertical, gap, Align::Stretch, None, memory));

        let fonts: Fonts = self.theme().fonts;
        if let Some(body) = body {
            self.m_gui.m_theme.fonts = fonts.sized(body);
        }
        OpenZoom { m_factor: factor, m_fonts: fonts }
    }

    pub fn endZoom(&mut self, open: OpenZoom) {
        self.closeRegion();

        self.m_gui.m_theme.fonts = open.m_fonts;
        self.m_gui.rescale(1.0 / open.m_factor);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizedMovesTheCornerToo() {
        assert_eq!(sized(Rect::new(10.0, 20.0, 30.0, 40.0), 0.5), Rect::new(5.0, 10.0, 15.0, 20.0));
    }
}
