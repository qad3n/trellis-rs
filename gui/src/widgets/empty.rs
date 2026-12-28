use super::Look;
use crate::context::{Id, Ui};
use crate::paint::{BoxMetrics, Painter};
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Slot, Space, Theme};
use trellis_core::Vec2;
use trellis_core::math::Rect;

mod card {
    pub const LEAST: f32 = 240.0;
    pub const MOST: f32 = 380.0;
    // room left beside the card
    pub const SIDES: f32 = 80.0;
    pub const PAD: f32 = 18.0;
    pub const TOP: f32 = 16.0;
    pub const STRIPE: f32 = 3.0;
}

mod action {
    pub const GAP: f32 = 12.0;
    pub const WIDTH: f32 = 110.0;
    pub const HEIGHT: f32 = 28.0;
}

impl<'f> Ui<'f> {
    // what an empty area is for in one sentence, for an area whose start action already sits in its header or row bar
    pub fn emptyNote(&mut self, sentence: &str) { self.emptyCard(sentence, 0.0); }

    // what an empty area is for in one sentence and the one button that starts it, the response is the button's
    pub fn emptyState(&mut self, sentence: &str, action: &str) -> Response<'_, 'f> {
        let shown: Rect = self.emptyCard(sentence, action::GAP + action::HEIGHT);
        let pad: f32 = self.theme().spacing.md;
        let wanted: f32 = self.measure(TextStyle::Body, action).x + pad * 2.0;
        let width: f32 = wanted.max(action::WIDTH).min(shown.w);
        let top: f32 = shown.bottom() - card::PAD - action::HEIGHT;
        let rect: Rect = Rect::new(shown.center().x - width * 0.5, top, width, action::HEIGHT);
        let id: Id = self.makeId(("button", action));
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        self.add(state, Look::Button { text: action.to_string(), icon: None })
    }

    // the card with its sentence and spare room at its foot
    fn emptyCard(&mut self, sentence: &str, spare: f32) -> Rect {
        let theme: Theme = *self.theme();

        self.space(Space::Xl);

        let room: f32 = self.available().w;
        let width: f32 = (room - card::SIDES).clamp(card::LEAST, card::MOST).min(room);
        let inner: f32 = (width - card::PAD * 2.0).max(1.0);
        let style: TextStyle = TextStyle::Compact;
        let size: f32 = style.size(&theme.fonts);
        let text: f32 = self.fonts().measureWrapped(style.face(), size, sentence, inner).y;
        let height: f32 = card::TOP + text + spare + card::PAD;
        let line: Rect = self.place(Vec2::new(width, height));
        let rect: Rect = Rect::new(line.center().x - width * 0.5, line.y, width, height);

        let id: Id = self.makeId(("empty", sentence));
        let light: f32 = self.light(id, true);
        self.faded(light, |ui| {
            let painter: &mut Painter = ui.painter();
            super::block(painter, &theme, rect);

            let metrics: BoxMetrics = painter.metrics(rect, theme.rounding.panel, theme.sizes.border);
            painter.stripe(&metrics, card::STRIPE, theme.palette.get(Slot::Accent));

            let body: Rect = Rect::new(rect.x + card::PAD, rect.y + card::TOP, inner, text);
            ui.inside("empty", body, |ui| ui.centred(sentence, style, Slot::MutedText));
        });
        rect
    }
}
