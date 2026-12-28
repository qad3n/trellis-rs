use super::Look;
use crate::context::{Id, Ui};
use crate::paint::{BoxMetrics, Painter};
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Slot, Space, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::Rect;

impl<'f> Ui<'f> {
    // what an empty area is for in one sentence, for an area whose start action already sits in its header or row bar
    pub fn emptyNote(&mut self, sentence: &str) { self.notice(sentence, 0.0); }

    // what an empty area is for in one sentence and the one button that starts it, the response is the button's
    pub fn emptyState(&mut self, sentence: &str, action: &str) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let shown: Rect = self.notice(sentence, skin.empty.action_gap + skin.empty.action_height);
        let pad: f32 = self.theme().spacing.md;
        let wanted: f32 = self.measure(TextStyle::Body, action).x + pad * 2.0;
        let width: f32 = wanted.max(skin.empty.action_width).min(shown.w);
        let top: f32 = shown.bottom() - skin.empty.pad - skin.empty.action_height;
        let rect: Rect = Rect::new(shown.center().x - width * 0.5, top, width, skin.empty.action_height);
        let id: Id = self.makeId(("button", action));
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        self.add(state, Look::Button { text: action.to_string(), icon: None })
    }

    // the card with its sentence and spare room at its foot
    fn notice(&mut self, sentence: &str, spare: f32) -> Rect {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();

        self.space(Space::Xl);

        let room: f32 = self.available().w;
        let width: f32 = (room - skin.empty.sides).clamp(skin.empty.least, skin.empty.most).min(room);
        let inner: f32 = (width - skin.empty.pad * 2.0).max(1.0);
        let style: TextStyle = TextStyle::Compact;
        let size: f32 = style.size(&theme.fonts);
        let text: f32 = self.fonts().measureWrapped(style.face(), size, sentence, inner).y;
        let height: f32 = skin.empty.top + text + spare + skin.empty.pad;
        let line: Rect = self.place(Vec2::new(width, height));
        let rect: Rect = Rect::new(line.center().x - width * 0.5, line.y, width, height);

        let id: Id = self.makeId(("empty", sentence));
        let light: f32 = self.light(id, true);
        self.faded(light, |ui| {
            let painter: &mut Painter = ui.painter();
            super::block(painter, &theme, rect);

            let metrics: BoxMetrics = painter.metrics(rect, theme.rounding.panel, theme.sizes.border);
            painter.stripe(&metrics, skin.empty.stripe, theme.palette.get(Slot::Accent));

            let body: Rect = Rect::new(rect.x + skin.empty.pad, rect.y + skin.empty.top, inner, text);
            ui.inside("empty", body, |ui| ui.centred(sentence, style, Slot::MutedText));
        });
        rect
    }
}
