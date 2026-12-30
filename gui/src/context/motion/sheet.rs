use super::surface::LIGHT_KEY;
use crate::context::{Id, Ui};
use crate::motion::{Fade, Part};
use trellis_core::Vec2;
use trellis_core::math::{Rect, spring};

// what a sheet shows this frame while it opens: its light and the part of it uncovered
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sheet {
    m_light: f32,
    m_clip: Option<Rect>,
    m_shift: f32,
}

// a sheet still drawing its content
#[derive(Debug)]
#[must_use]
pub(crate) struct OpenSheet {
    m_alpha: f32,
    m_covered: bool,
}

impl Ui<'_> {
    // true when the surface drew last frame, so a fresh one can start its opening from nothing
    fn shownBefore(&self, id: Id) -> bool { self.m_gui.m_lastExits.contains_key(&id) }

    // the light of a surface opening over its size, starting dark when it did not draw last frame
    pub(crate) fn opening(&mut self, part: Part, id: Id, extent: f32) -> f32 {
        let fresh: bool = !self.shownBefore(id);
        self.motionOf(part, id.with(LIGHT_KEY), 0.0, |light, clock| {
            if fresh {
                light.snap(0.0, clock);
            }

            if part == Part::Tooltips {
                return Fade::cut(light, true, clock);
            }
            Fade::frame(light, true, extent, clock)
        })
    }

    // the light and uncovered part of a sheet opening from its anchor side, up above the anchor
    fn sheet(&mut self, part: Part, id: Id, rect: Rect, row: f32, from: Option<bool>) -> Sheet {
        let fresh: bool = !self.shownBefore(id);
        let light: f32 = self.opening(part, id, spring::extent(rect.w, rect.h));
        let Some(up) = from else {
            return Sheet { m_light: light, m_clip: None, m_shift: 0.0 };
        };

        let paid: f32 = self.motionOf(part, id.with("payout"), 0.0, |payout, clock| {
            if fresh {
                payout.snap(0.0, clock);
            }
            payout.reel(1.0, clock.payout(spring::extent(rect.w, row), rect.h), clock);
            payout.light(clock)
        });
        if paid >= 1.0 {
            return Sheet { m_light: light, m_clip: None, m_shift: 0.0 };
        }

        let shown: f32 = (rect.h * paid).max(1.0);
        let hidden: f32 = rect.h - shown;
        let top: f32 = if up { rect.bottom() - shown } else { rect.y };
        let shift: f32 = if up { hidden } else { -hidden };
        Sheet { m_light: light, m_clip: Some(Rect::new(rect.x, top, rect.w, shown)), m_shift: shift }
    }

    // draws a sheet such as a popup, menu or dialog lighting over its size, uncovered from its anchor side
    // when it has one, true when it opens upward
    pub(crate) fn sheetScope<R>(
        &mut self,
        part: Part,
        id: Id,
        rect: Rect,
        from: Option<bool>,
        add: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let open: OpenSheet = self.beginSheet(part, id, rect, from);
        let result: R = add(self);

        self.endSheet(open);
        result
    }

    pub(crate) fn beginSheet(&mut self, part: Part, id: Id, rect: Rect, from: Option<bool>) -> OpenSheet {
        let row: f32 = self.theme().sizes.row;
        let sheet: Sheet = self.sheet(part, id, rect, row, from);

        self.flushItem();

        let previous: f32 = self.m_gui.m_painter.setAlpha(self.m_gui.m_painter.alpha() * sheet.m_light);
        if let Some(clip) = sheet.m_clip {
            self.m_gui.m_painter.pushClip(clip);
            self.m_gui.m_painter.pushOrigin(Vec2::new(0.0, sheet.m_shift));
        }
        OpenSheet { m_alpha: previous, m_covered: sheet.m_clip.is_some() }
    }

    pub(crate) fn endSheet(&mut self, open: OpenSheet) {
        self.flushItem();

        if open.m_covered {
            self.m_gui.m_painter.popOrigin();
            self.m_gui.m_painter.popClip();
        }
        self.m_gui.m_painter.setAlpha(open.m_alpha);
    }
}
