use super::{Item, Look, slider};
use crate::context::{Id, Ui};
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::theme::shape::ThumbShape;
use crate::theme::style::ProgressStyle;
use crate::theme::{Control, Paint, Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Rect, timeWave};

mod layout {
    // shortest fill drawn
    pub const LEAST: f32 = 1.0;
}

impl<'f> Ui<'f> {
    // none sweeps segment for work of unknown length
    pub fn progress(&mut self, amount: Option<f32>) -> Response<'_, 'f> {
        let id: Id = self.makeId("progress");
        let height: f32 = self.theme().sizes.progress;
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, height));
        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::Progress(amount.map(|share| share.clamp(0.0, 1.0))))
    }

    // same bar at a rect of the caller
    pub fn progressAt(&mut self, rect: Rect, amount: Option<f32>) {
        let id: Id = self.makeId("progress at");
        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::Progress(amount.map(|share| share.clamp(0.0, 1.0))));
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, amount: Option<f32>) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let rect: Rect = item.m_state.m_rect;
    let filled: Rect = match amount {
        Some(share) => {
            let shown: f32 = ui.shown(item.m_state.m_id.with(super::lights::ON), share, false, rect.w);
            Rect::new(rect.x, rect.y, rect.w * shown, rect.h)
        }

        None => sweep(ui, rect, &skin.progress),
    };

    let painter: &mut Painter = ui.painter();
    // same look as a slider with no thumb
    if theme.style.slider.thumb == ThumbShape::None {
        let ends: [f32; 2] = [filled.x, filled.right()].map(|x| (x - rect.x) / rect.w.max(layout::LEAST));
        let [track, fill]: [Paint; 2] =
            [Control::Track, Control::TrackFill].map(|control| theme.chrome(control).m_normal);
        slider::gauge(painter, &theme, rect, ends, [&track, &fill]);
        return;
    }

    super::block(painter, &theme, rect);

    if filled.w >= layout::LEAST {
        painter.roundRect(filled, theme.rounding.panel, theme.palette.get(Slot::Accent));
    }
}

// segment rests in middle without motion
fn sweep(ui: &mut Ui<'_>, rect: Rect, skin: &ProgressStyle) -> Rect {
    let width: f32 = rect.w * skin.busy;
    if !ui.clock().moves() {
        return Rect::centered(rect.center(), Vec2::new(width, rect.h));
    }

    ui.m_gui.m_moving = true;

    let share: f32 = timeWave(ui.time(), f64::from(skin.sweep));
    Rect::new(rect.x + (rect.w - width) * share, rect.y, width, rect.h)
}
