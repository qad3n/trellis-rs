use super::Look;
use super::field::{self, Field, Spec};
use crate::context::{Id, Ui};
use crate::response::{ItemState, Response};
use crate::text::{CharFilter, EditResult};
use trellis_core::Vec2;
use trellis_core::math::Rect;

// fewest lines a text area shows
const MIN_LINES: usize = 2;

impl<'f> Ui<'f> {
    // one line of text with a hint shown while it is empty, submitted on enter
    pub fn input(&mut self, text: &mut String, hint: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId("input");
        self.textField(id, text, hint, Spec::line(CharFilter::Any))
    }

    // one masked line of text
    pub fn secret(&mut self, text: &mut String, hint: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId("secret");
        self.textField(id, text, hint, Spec::secret())
    }

    // several lines of text with the given number of lines shown, enter starts a new line
    pub fn textArea(&mut self, text: &mut String, lines: usize) -> Response<'_, 'f> {
        let id: Id = self.makeId("area");
        self.textField(id, text, "", Spec::area(lines.max(MIN_LINES)))
    }

    fn textField(&mut self, id: Id, text: &mut String, hint: &str, spec: Spec) -> Response<'_, 'f> {
        let width: f32 = self.theme().sizes.field;
        let height: f32 = field::height(self, spec);
        let rect: Rect = self.short(|ui| ui.place(Vec2::new(width, height)));
        let (state, _): (ItemState, EditResult) = field::edit(self, id, rect, text, spec);
        self.add(state, Look::Field(Field::new(text, hint, spec)))
    }
}
