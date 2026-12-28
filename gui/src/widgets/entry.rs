use super::Look;
use super::field::{self, Field, Spec};
use crate::context::{Id, Ui};
use crate::input::{Key, Shortcut};
use crate::response::{ItemState, Response, Sense};
use crate::text::{CharFilter, EditResult, mask};
use crate::theme::Style;
use trellis_core::math::Rect;

const APPLY: &str = "Apply";
const ROLL: &str = "Roll";

// a password shows its text until the row goes away
#[derive(Clone, Copy, Debug, Default)]
struct Reveal(bool);

// the button of a roll row that was clicked
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rolled {
    Apply,
    Roll,
}

// the rects of a field and the buttons after it, from the left
fn parts<const COUNT: usize>(row: Rect, widths: [f32; COUNT], skin: &Style) -> (Rect, [Rect; COUNT]) {
    let taken: f32 = widths.iter().map(|width| width + skin.entry.gap).sum();
    let left: f32 = row.x + skin.rows.label;
    let text: Rect = Rect::new(left, row.y, (row.right() - taken - left).max(0.0), row.h);
    let mut at: f32 = row.right() - taken;
    let buttons: [Rect; COUNT] = widths.map(|width| {
        let rect: Rect = Rect::new(at + skin.entry.gap, row.y, width, row.h);

        at = rect.right();
        rect
    });
    (text, buttons)
}

impl<'f> Ui<'f> {
    // a labelled masked field with a button that shows its text
    pub fn passwordRow(&mut self, label: &str, text: &mut String) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let row: ItemState = self.openRow("password", label);
        self.rowLabel(&row, Rect::new(row.m_rect.x, row.m_rect.y, skin.rows.label, row.m_rect.h), label);

        let (field, [button]): (Rect, [Rect; 1]) = parts(row.m_rect, [skin.entry.reveal], &skin);
        let shown: bool = self.state::<Reveal>(row.m_id).0;

        // the text can be read while the field is off
        self.m_nextDisabled = false;

        let press: &str = if shown { "Hide" } else { "Show" };
        if self.pressAt(row.m_id.with("reveal"), button, press).clicked() {
            self.state::<Reveal>(row.m_id).0 = !shown;

            self.repaint();
        }

        self.enabled(row.m_enabled);

        let spec: Spec = if shown {
            Spec::line(CharFilter::Any)
        } else {
            Spec::secret()
        };
        let (state, _): (ItemState, EditResult) = self.typed(row.m_id.with("text"), field, text, spec);
        self.addRow(row, state, Look::Field(Field::new(text, "", spec)), label);

        // a recorded tree never holds the shown text
        if let Some(note) = self.item().and_then(|item| item.m_note.as_mut()) {
            note.m_value = mask::hide(text);
        }
        Response::new(self, state)
    }

    // a labelled field with a button, clicked is the button and changed and submitted are the field
    pub fn actionRow(&mut self, label: &str, text: &mut String, action: &str) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let row: ItemState = self.openRow("action", label);
        let (field, [button]): (Rect, [Rect; 1]) = parts(row.m_rect, [skin.entry.apply], &skin);
        let edited: ItemState = self.entryAt(&row, field, label, text);

        self.enabled(row.m_enabled);

        let pressed: ItemState = self.interact(row.m_id.with("apply"), button, Sense::click().focusable());
        let state: ItemState = ItemState { m_changed: edited.m_changed, m_submitted: edited.m_submitted, ..pressed };
        self.addRow(row, state, Look::Button { text: action.to_string(), icon: None }, action)
    }

    // the same with an apply button
    pub fn applyRow(&mut self, label: &str, text: &mut String) -> Response<'_, 'f> {
        self.actionRow(label, text, APPLY)
    }

    // a labelled field with a button that rolls a new value and one that applies it
    pub fn rollRow(&mut self, label: &str, text: &mut String) -> Option<Rolled> {
        let skin: Style = self.theme().style;
        let row: ItemState = self.openRow("roll", label);
        let (field, buttons): (Rect, [Rect; 2]) = parts(row.m_rect, [skin.entry.roll, skin.entry.apply], &skin);
        self.entryAt(&row, field, label, text);

        let mut clicked: Option<Rolled> = None;
        for (rect, name, rolled) in [(buttons[0], ROLL, Rolled::Roll), (buttons[1], APPLY, Rolled::Apply)] {
            self.enabled(row.m_enabled);

            if self.pressAt(row.m_id.with(name), rect, name).clicked() {
                clicked = Some(rolled);
            }
        }
        clicked
    }

    // one line of text at a rect, enter is read before the field can take it as a click
    pub(crate) fn typed(&mut self, id: Id, rect: Rect, text: &mut String, spec: Spec) -> (ItemState, EditResult) {
        let entered: bool = self.focused() == Some(id) && self.eventsMut().take(Shortcut::plain(Key::Enter));
        let (mut state, mut result): (ItemState, EditResult) = field::edit(self, id, rect, text, spec);
        state.m_submitted |= entered && state.m_focused;
        result.m_submitted = state.m_submitted;
        (state, result)
    }

    // the label and the field of an open row
    fn entryAt(&mut self, row: &ItemState, rect: Rect, label: &str, text: &mut String) -> ItemState {
        let skin: Style = self.theme().style;
        self.rowLabel(row, Rect::new(row.m_rect.x, row.m_rect.y, skin.rows.label, row.m_rect.h), label);

        self.enabled(row.m_enabled);

        let spec: Spec = Spec::line(CharFilter::Any);
        let id: Id = row.m_id.with("text");
        let (state, _): (ItemState, EditResult) = self.typed(id, rect, text, spec);
        self.addRow(*row, state, Look::Field(Field::new(text, "", spec)), label);
        state
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theFieldTakesWhatTheLabelAndButtonsLeave() {
        let row: Rect = Rect::new(10.0, 5.0, 400.0, 24.0);
        let (field, [roll, apply]): (Rect, [Rect; 2]) =
            parts(row, [Style::default().entry.roll, Style::default().entry.apply], &Style::default());
        assert_eq!(field, Rect::new(135.0, 5.0, 163.0, 24.0));
        assert_eq!(roll, Rect::new(302.0, 5.0, 44.0, 24.0));
        assert_eq!(apply, Rect::new(350.0, 5.0, 60.0, 24.0));
    }

    #[test]
    fn aRowWithNoRoomLeavesAnEmptyField() {
        let (field, _): (Rect, [Rect; 1]) =
            parts(Rect::new(0.0, 0.0, 100.0, 24.0), [Style::default().entry.reveal], &Style::default());
        assert_eq!(field.w, 0.0);
    }
}
