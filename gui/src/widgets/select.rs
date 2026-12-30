use super::{Look, Note, Tag, check};
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::input::{Key, Shortcut};
use crate::layout::{Align, Size, Stack};
use crate::response::{ItemState, Sense};
use crate::theme::{Slot, Space, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod layout {
    pub mod shown {
        pub const TALL: usize = 6;
        pub const COMPACT: usize = 8;
    }
}

// one row of a select list
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SelectItem {
    pub m_title: String,
    pub m_detail: String,
    pub m_enabled: bool,
    // one bit for each chip of the list this row shows
    pub m_chips: u32,
}

// what a select list shows beside its rows
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectStyle<'a> {
    pub m_chips: &'a [&'a str],
    // one line rows with no detail
    pub m_compact: bool,
    // the row to scroll into view this frame
    pub m_reveal: Option<usize>,
}

impl SelectStyle<'_> {
    fn height(&self, skin: &Style) -> f32 {
        if self.m_compact {
            skin.select.compact
        } else {
            skin.select.tall
        }
    }

    // the most rows on screen before the list scrolls
    fn most(&self) -> usize {
        if self.m_compact {
            layout::shown::COMPACT
        } else {
            layout::shown::TALL
        }
    }
}

// what a click on a select list did, with the index of its row
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    Select(usize),
    Toggle(usize),
}

// row the keyboard sits on
#[derive(Clone, Copy, Debug, Default)]
struct Cursor(Option<usize>);

// the first of the widths that fits when they fill the room from its right end
fn fitting(widths: &[f32], gap: f32, room: f32) -> usize {
    let mut left: f32 = room;
    for (index, width) in widths.iter().enumerate().rev() {
        if left < *width {
            return index + 1;
        }

        left -= width + gap;
    }
    0
}

impl Ui<'_> {
    // a scrolling list where each row has a box of its own, a title, a detail and chips
    pub fn selectList(
        &mut self,
        count: usize,
        selected: Option<usize>,
        style: &SelectStyle<'_>,
        item: impl Fn(usize) -> SelectItem,
    ) -> Option<Picked> {
        let skin: Style = self.theme().style;
        if count == 0 {
            return None;
        }

        let theme: Theme = *self.theme();
        let pitch: f32 = self.pitch(style.height(&skin) + skin.select.gap);
        let tall: f32 = pitch * count.min(style.most()) as f32;
        let width: f32 = self.available().w;
        let outer: Rect = self.place(Vec2::new(width, tall + skin.select.inset));
        let bar: f32 = if count > style.most() {
            theme.sizes.scrollbar + skin.scroll.beside()
        } else {
            0.0
        };
        let back: Rect = Rect::new(outer.x, outer.y, outer.w - bar, outer.h);
        self.painter().roundRect(back, theme.rounding.widget, theme.logFill());

        let list: Id = self.makeId("select");
        let inner: Rect =
            Rect::new(outer.x + skin.select.inset, outer.y + skin.select.inset, outer.w - skin.select.inset, tall);
        let mut picked: Option<Picked> = None;
        let mut cursor: Cursor = *self.state::<Cursor>(list);
        let focused: bool = self.focused() == Some(list);
        let moved: Option<usize> = if focused {
            self.selectKeys(&mut cursor, selected, count, &mut picked)
        } else {
            None
        };
        let reveal: Option<usize> = moved.or(style.m_reveal).filter(|index| *index < count);
        self.together(|ui| {
            ui.stackAt("select list", inner, Stack::vertical().withGap(Space::None), |ui| {
                ui.size(Size::Fixed(tall)).rows(
                    count,
                    pitch,
                    reveal,
                    |index| list.with(index),
                    |ui, index| {
                        let chosen: bool = selected == Some(index);
                        let at: bool = focused && cursor.0 == Some(index);
                        let clicked: Option<Picked> = ui.selectRow(index, (chosen, at), style, &item(index));
                        if clicked.is_some() {
                            cursor.0 = Some(index);

                            ui.m_gui.m_focus.set(Some(list), false);
                        }
                        picked = clicked.or(picked);
                    },
                );
            });
        });
        // over the bands that fade the last rows
        let edge: Color = theme.palette.get(Slot::WidgetBorder);
        self.painter().border(back, theme.rounding.widget, theme.sizes.border, edge);

        *self.state::<Cursor>(list) = cursor;

        let state: ItemState = self.interact(list, back, Sense::hover().focusable());
        if cursor.0.is_none() {
            super::focusRing(self, &state);
        }
        self.add(state, Look::None);
        picked
    }

    // arrows walk the rows, enter picks one and space flips it, returns the row to show
    fn selectKeys(
        &mut self,
        cursor: &mut Cursor,
        selected: Option<usize>,
        count: usize,
        picked: &mut Option<Picked>,
    ) -> Option<usize> {
        let steps: f64 = self.keySteps(Key::Down, Key::Up);
        if steps != 0.0 {
            let next: f64 = cursor.0.or(selected).map_or(0.0, |row| row as f64 + steps);
            cursor.0 = Some(next.clamp(0.0, (count - 1) as f64) as usize);
        }

        let row: usize = cursor.0.or(selected).filter(|row| *row < count)?;
        if self.eventsMut().take(Shortcut::plain(Key::Enter)) {
            *picked = Some(Picked::Select(row));
        } else if self.eventsMut().take(Shortcut::plain(Key::Space)) {
            *picked = Some(Picked::Toggle(row));
        }
        (steps != 0.0).then_some(row)
    }

    fn selectRow(
        &mut self,
        index: usize,
        (chosen, at): (bool, bool),
        style: &SelectStyle<'_>,
        item: &SelectItem,
    ) -> Option<Picked> {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let room: Rect = self.available();
        let rect: Rect = Rect::new(room.x, room.y, room.w - skin.select.inset, style.height(&skin));
        let id: Id = self.makeId("select");
        let side: f32 = theme.sizes.check;
        let square: Rect = Rect::new(rect.x + skin.select.pad, rect.y + (rect.h - side) * 0.5, side, side);
        let zone: Rect = Rect::new(rect.x, rect.y, skin.select.pad + side + skin.select.split * 0.5, rect.h);
        let flip: ItemState = self.interact(id.with("flip"), zone, Sense::click());
        let state: ItemState = self.interact(id, rect, Sense::click());

        let lit: f32 = super::hovered(self, &state);
        self.painter().rect(rect, theme.faint().faded(lit));

        if chosen {
            self.rowHighlight(rect);
        }

        let over: bool = flip.m_hovered && flip.m_enabled;
        check::mark(self, flip.m_id, square, item.m_enabled, over);

        let share: f32 = if item.m_enabled { 1.0 } else { skin.select.dim };
        let left: f32 = square.right() + skin.select.split;
        let text: Rect = Rect::new(left, rect.y, rect.right() - skin.select.pad - left, rect.h);
        self.faded(share, |ui| ui.selectText(text, style, item, chosen));

        super::focusRing(self, &ItemState { m_focused: at, ..state });

        self.add(flip, Look::None).said(Role::Check, &item.m_title, if item.m_enabled { "on" } else { "off" });

        self.add(state, Look::None);

        if let Some(queued) = self.item() {
            queued.m_note = Some(Note::new(Role::Row, &item.m_title, &item.m_detail, chosen));
        }

        match (flip.m_clicked, state.m_clicked) {
            (true, _) => Some(Picked::Toggle(index)),
            (false, true) => Some(Picked::Select(index)),
            (false, false) => None,
        }
    }

    fn selectText(&mut self, rect: Rect, style: &SelectStyle<'_>, item: &SelectItem, chosen: bool) {
        let skin: Style = self.theme().style;
        let (ink, muted, accent): (Color, Color, Color) =
            (self.color(Slot::Text), self.color(Slot::MutedText), self.color(Slot::Accent));
        let ink: Color = if chosen { accent } else { ink };
        let top: f32 = if style.m_compact {
            rect.y + (rect.h - skin.select.title) * 0.5
        } else {
            rect.y + skin.select.top
        };

        let tags: Vec<Tag> = style
            .m_chips
            .iter()
            .enumerate()
            .filter(|(index, _)| item.m_chips.checked_shr(*index as u32).unwrap_or(0) & 1 == 1)
            .map(|(_, chip)| Tag::new(chip, accent))
            .collect();
        let widths: Vec<f32> = tags.iter().map(|tag| self.tagWidth(&tag.m_text)).collect();
        let gap: f32 = self.theme().spacing.snug;
        let first: usize = fitting(&widths, gap, rect.w - skin.select.least);
        let taken: &[Tag] = &tags[first..];
        let middle: f32 = rect.y + (rect.h - skin.chip.height) * 0.5;
        let end: f32 = self.tagsEnding(rect.right(), middle, taken);
        let right: f32 = if taken.is_empty() {
            rect.right()
        } else {
            end + gap - skin.select.split
        };
        let title: Rect = Rect::new(rect.x, top, right - rect.x, skin.select.title);
        self.caption(title, &item.m_title, skin.select.header, Align::Start, ink);
        if !style.m_compact {
            let detail: Rect = Rect::new(rect.x, title.bottom(), title.w, skin.select.detail);
            self.caption(detail, &item.m_detail, skin.select.text, Align::Start, muted);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chipsThatWouldReachTheTitleAreDropped() {
        assert_eq!(fitting(&[40.0, 40.0, 40.0], 6.0, 200.0), 0);
        assert_eq!(fitting(&[40.0, 40.0, 40.0], 6.0, 90.0), 1);
        assert_eq!(fitting(&[40.0], 6.0, 20.0), 1);
        assert_eq!(fitting(&[], 6.0, 20.0), 0);
    }
}
