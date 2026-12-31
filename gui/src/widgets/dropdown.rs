use super::menu::Row;
use super::popup::{self, Side};
use super::{Item, Look, glyph};
use crate::context::{Id, Ui};
use crate::input::{Key, Shortcut};
use crate::layout::{Align, Size, Stack};
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::shape::ListMark;
use crate::theme::style::DropdownStyle;
use crate::theme::{Control, Paint, Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// lists longer than this get a search field at the top of the popup
const SEARCH_FROM: usize = 10;

mod layout {
    // lift of dark copy above list triangle
    pub const SHADE: f32 = 1.0;
}

// search text and keyboard row of an open dropdown
#[derive(Clone, Debug, Default)]
struct Query {
    m_text: String,
    m_row: usize,
    // the keyboard moved the row
    m_keyed: bool,
    m_fresh: bool,
}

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
        let rect: Rect = self.short(|ui| ui.place(Vec2::new(theme.sizes.field, theme.sizes.entry)));
        let mut state: ItemState = self.interact(id, rect, Sense::click().focusable());
        let mut open: bool = popup::opened(self, id);
        if state.m_clicked {
            open = !open;

            *self.state::<Query>(id) = Query { m_row: *selected, m_fresh: true, ..Query::default() };
        }

        let count: usize = options.len();
        let mut next: usize = *selected;
        if state.m_focused && !open && count > 0 {
            let steps: f64 = self.keySteps(Key::Down, Key::Up);
            next = (next as f64 + steps).clamp(0.0, (count - 1) as f64) as usize;
        }

        popup::set(self, id, open);

        let shown: usize = *selected;
        let look: DropdownStyle = theme.style.dropdown;
        let edge: f32 = theme.sizes.border;
        // what the popup itself leaves above its rows
        let above: f32 = edge + theme.style.popup.pad;
        let ends: f32 = (look.pad - above).max(0.0);
        let mut picked: Option<usize> = None;
        let anchor: Rect = Rect::new(rect.x, rect.y, rect.w, rect.h + look.spare);
        popup::show(self, id, anchor, Side::Below, rect.w, |ui| {
            ui.region().advance(ends);

            let mut query: Query = std::mem::take(ui.state::<Query>(id));
            let before: usize = filtered(options, &query.m_text).len();
            let mut reveal: bool = ui.dropdownKeys(&mut query, before) || query.m_fresh;
            let entered: bool = ui.eventsMut().take(Shortcut::plain(Key::Enter));

            // escape leaves search and list at once
            let escaped: bool = ui.eventsMut().take(Shortcut::plain(Key::Escape));
            if count > SEARCH_FROM {
                let sides: Vec2 = Vec2::new((look.left - theme.spacing.snug - edge).max(0.0), 0.0);
                let (field, typed): (Id, bool) = ui
                    .scopePadded(Stack::vertical(), sides, None, None, |ui| {
                        let search: Response<'_, '_> =
                            ui.input(&mut query.m_text, "Search").tip("Type to narrow the list");
                        (search.id(), search.changed())
                    })
                    .0;
                ui.region().advance(look.pad);

                if typed {
                    query.m_row = 0;
                    query.m_keyed = true;
                    reveal = true;
                }

                if query.m_fresh {
                    ui.setFocus(Some(field));
                }
            }
            query.m_fresh = false;

            let rows: Vec<usize> = filtered(options, &query.m_text);
            if entered {
                picked = rows.get(query.m_row).copied();
            }

            let row: f32 = ui.pitch(super::menu::rowHeight(ui.theme()));
            let height: f32 = (rows.len() as f32 * row).min(ui.theme().sizes.popup);
            let show: Option<usize> = reveal.then_some(query.m_row);
            popup::rows(ui, |ui| {
                ui.size(Size::Fixed(height)).rows(rows.len(), row, show, Id::new, |ui, index| {
                    let option: usize = rows[index];
                    let rect: Rect = ui.rowRect(options[option], "", false);
                    let rowId: Id = ui.makeId(option);
                    let mut choice: ItemState = ui.interact(rowId, rect, Sense::click());
                    if choice.m_clicked {
                        picked = Some(option);
                    }

                    if choice.m_hovered && ui.events().delta() != Vec2::ZERO {
                        query.m_row = index;
                        query.m_keyed = false;
                    }
                    choice.m_hovered |= query.m_keyed && query.m_row == index;

                    let mut row: Row = Row::item(options[option], "", Some(option == shown));
                    row.m_left = Some((look.row_left - edge).max(0.0));

                    ui.add(choice, Look::Row(row));
                });
            });
            ui.region().advance(ends);

            *ui.state::<Query>(id) = query;

            if escaped {
                ui.eventsMut().give(Shortcut::plain(Key::Escape));
            }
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

    // moves the keyboard row of an open list, true when it moved
    fn dropdownKeys(&mut self, query: &mut Query, count: usize) -> bool {
        let steps: f64 = self.keySteps(Key::Down, Key::Up);
        if steps == 0.0 || count == 0 {
            return false;
        }

        query.m_row = (query.m_row as f64 + steps).clamp(0.0, (count - 1) as f64) as usize;
        query.m_keyed = true;
        true
    }
}

fn paintMark(painter: &mut Painter, theme: &Theme, rect: Rect) {
    let look: DropdownStyle = theme.style.dropdown;
    let right: f32 = rect.right() - look.mark_right;
    // shade line lifts triangle
    let above: f32 = if look.mark_shade.is_some() {
        layout::SHADE
    } else {
        0.0
    };
    let top: f32 = rect.y + (rect.h - look.mark_height - above) * 0.5;
    let area: Rect = painter.snap(Rect::new(right - look.mark_width, top, look.mark_width, look.mark_height));
    let ink: Color = theme.tinted(look.mark_ink, Slot::MutedText);
    if look.mark == ListMark::Chevron {
        glyph::hook(painter, area, theme.sizes.border * theme.style.glyph.stroke, ink);
        return;
    }

    if let Some(shade) = look.mark_shade {
        glyph::wedge(painter, Rect::new(area.x, area.y - layout::SHADE, area.w, area.h), shade.color(&theme.palette));
    }

    glyph::wedge(painter, area, ink);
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
    super::body(ui.painter(), &theme, rect, &body);

    let held: bool = super::held(state);
    let shift: f32 = super::sink(held, &skin);
    let room: f32 = (rect.w - skin.dropdown.left - skin.dropdown.right).max(0.0);
    let label: Rect = Rect::new(rect.x + skin.dropdown.left, rect.y + shift, room, rect.h);
    let ink: Color = body.ink(theme.palette.get(Slot::Text));
    ui.caption(label, text, TextStyle::Compact, Align::Start, ink);

    paintMark(ui.painter(), &theme, rect);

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
