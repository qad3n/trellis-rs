use super::Look;
use crate::context::{Id, Ui};
use crate::response::{ItemState, Response};

impl<'f> Ui<'f> {
    // an on and off box with its label to the right, changed when a click flips it
    pub fn toggle(&mut self, value: &mut bool, text: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId(("toggle", text));
        let mut state: ItemState = self.choice(id, text, super::check::slotSize(self.theme()));
        if state.m_clicked {
            *value = !*value;
            state.m_changed = true;
        }
        self.add(state, Look::Toggle { text: text.to_string(), on: *value })
    }
}
