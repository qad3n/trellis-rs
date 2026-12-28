use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::theme::{Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::Rect;

// share of the bar the segment for work of unknown length covers
const BUSY: f32 = 0.3;

impl<'f> Ui<'f> {
    // a bar filled to the share given, none shows a centred segment for work of unknown length
    pub fn progress(&mut self, amount: Option<f32>) -> Response<'_, 'f> {
        let id: Id = self.makeId("progress");
        let height: f32 = self.theme().sizes.progress;
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, height));
        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::Progress(amount.map(|share| share.clamp(0.0, 1.0))))
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, amount: Option<f32>) {
    const LEAST: f32 = 1.0;
    let theme: Theme = *ui.theme();
    let rect: Rect = item.m_state.m_rect;
    let filled: Rect = match amount {
        Some(share) => {
            let shown: f32 = ui.shown(item.m_state.m_id.with(super::lights::ON), share, false, rect.w);
            Rect::new(rect.x, rect.y, rect.w * shown, rect.h)
        }

        None => Rect::centered(rect.center(), Vec2::new(rect.w * BUSY, rect.h)),
    };

    let painter: &mut Painter = ui.painter();
    super::frame(painter, &theme, rect, theme.blockFill(), theme.palette.get(Slot::ContainerBorder));

    if filled.w >= LEAST {
        painter.roundRect(filled, theme.rounding.widget, theme.palette.get(Slot::Accent));
    }
}
