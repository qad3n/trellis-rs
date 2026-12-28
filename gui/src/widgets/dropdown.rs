use super::menu::Row;
use super::popup::{self, Side};
use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::input::Key;
use crate::layout::{Align, Size};
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Control, Paint, Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::Rect;

// lists longer than this get a search field at the top of the popup
const SEARCH_FROM: usize = 10;
pub(crate) const CARET: &str = "  v";

// the search text of an open dropdown
#[derive(Clone, Debug, Default)]
struct Query(String);

// indices of options whose text holds the query, ignoring case
fn filtered(options: &[&str], query: &str) -> Vec<usize> {
    let query: String = query.trim().to_lowercase();
    (0..options.len()).filter(|index| options[*index].to_lowercase().contains(&query)).collect()
}

impl<'f> Ui<'f> {
    // one choice from a closed set, long sets get a search field, up and down change it while closed
    pub fn dropdown(&mut self, selected: &mut usize, options: &[&str]) -> Response<'_, 'f> {
        let id: Id = self.makeId("dropdown");
        let theme: Theme = *self.theme();
        let rect: Rect = self.place(Vec2::new(theme.sizes.field, theme.sizes.entry));
        let mut state: ItemState = self.interact(id, rect, Sense::click().focusable());
        let mut open: bool = popup::opened(self, id);
        if state.m_clicked {
            open = !open;

            self.state::<Query>(id).0.clear();
        }

        let count: usize = options.len();
        let mut next: usize = *selected;
        if state.m_focused && !open && count > 0 {
            let steps: f64 = self.keySteps(Key::Down, Key::Up);
            next = (next as f64 + steps).clamp(0.0, (count - 1) as f64) as usize;
        }

        popup::set(self, id, open);

        let shown: usize = *selected;
        let mut picked: Option<usize> = None;
        popup::show(self, id, rect, Side::Below, rect.w, |ui| {
            let mut query: String = std::mem::take(&mut ui.state::<Query>(id).0);
            if count > SEARCH_FROM {
                ui.input(&mut query, "Search").tip("Type to narrow the list");
            }

            let rows: Vec<usize> = filtered(options, &query);

            ui.state::<Query>(id).0 = query;

            let row: f32 = ui.theme().sizes.row;
            let height: f32 = (rows.len() as f32 * row).min(ui.theme().sizes.popup);
            ui.size(Size::Fixed(height)).scrollRows(rows.len(), row, |ui, index| {
                let option: usize = rows[index];
                let rect: Rect = ui.rowRect(options[option], "", false);
                let rowId: Id = ui.makeId(option);
                let choice: ItemState = ui.interact(rowId, rect, Sense::click());
                if choice.m_clicked {
                    picked = Some(option);
                }
                ui.add(choice, Look::Row(Row::item(options[option], "", Some(option == shown))));
            });
        });

        if let Some(option) = picked {
            next = option;

            popup::set(self, id, false);
        }

        if next != *selected && next < count {
            *selected = next;
            state.m_changed = true;
        }

        let text: String = options.get(*selected).map_or(String::new(), |option| option.to_string());
        let open: bool = popup::opened(self, id);
        self.add(state, Look::Dropdown { text, open })
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, text: &str, open: bool) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let control: Control = if open {
        Control::DropdownOpen
    } else {
        Control::Dropdown
    };
    let body: Paint = super::chrome(ui, state, control);
    super::frame(ui.painter(), &theme, rect, body.m_fill, body.m_border);

    let held: bool = super::held(state);
    let shift: f32 = super::sink(held, &skin);
    let room: f32 = (rect.w - skin.dropdown.left - skin.dropdown.right).max(0.0);
    let label: Rect = Rect::new(rect.x + skin.dropdown.left, rect.y + shift, room, rect.h);
    ui.caption(label, &format!("{text}{CARET}"), TextStyle::Compact, Align::Start, theme.palette.get(Slot::Text));

    super::pressTint(ui, rect, state.m_id, held);
    super::focusRing(ui, state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searchMatchesAnywhereIgnoringCase() {
        let options: [&str; 3] = ["Apple", "Apricot", "Blue Plum"];
        assert_eq!(filtered(&options, "ap"), vec![0, 1]);
        assert_eq!(filtered(&options, "  "), vec![0, 1, 2]);
        assert_eq!(filtered(&options, "PLUM"), vec![2]);
    }
}
