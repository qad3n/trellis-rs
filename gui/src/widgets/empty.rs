use super::Look;
use crate::context::{Id, Ui};
use crate::layout::{Align, Stack};
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Slot, Space, Theme};
use trellis_core::Vec2;
use trellis_core::math::Rect;

impl<'f> Ui<'f> {
    // what an empty area is for in one sentence, for an area whose start action already sits in its header or row bar
    pub fn emptyNote(&mut self, sentence: &str) {
        self.space(Space::Xl);
        self.stack(Stack::vertical().withAlign(Align::Center), |ui| {
            ui.text(sentence, TextStyle::Body, Slot::MutedText);
        });
    }

    // what an empty area is for in one sentence and the one button that starts it, the response is the button's
    pub fn emptyState(&mut self, sentence: &str, action: &str) -> Response<'_, 'f> {
        let theme: Theme = *self.theme();

        self.space(Space::Xl);
        self.stack(Stack::vertical().withAlign(Align::Center), |ui| {
            ui.text(sentence, TextStyle::Body, Slot::MutedText);
        });

        let width: f32 = self.measure(TextStyle::Body, action).x + theme.spacing.md * 2.0;
        let room: f32 = self.available().w;
        let line: Rect = self.place(Vec2::new(room, theme.sizes.control));
        let rect: Rect = Rect::new(line.center().x - width * 0.5, line.y, width, line.h);
        let id: Id = self.makeId(("button", action));
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        self.add(state, Look::Button { text: action.to_string(), icon: None }).primary()
    }
}
