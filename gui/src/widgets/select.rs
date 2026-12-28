use super::multi::tick;
use super::scroll::GUTTER;
use super::{Look, Note, Tag};
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::layout::{Align, Size, Stack};
use crate::response::{ItemState, Sense};
use crate::theme::{Slot, Space, Theme};
use layout::{INSET, row, shown};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod layout {
    use crate::text::TextStyle;

    pub const INSET: f32 = 4.0;

    pub mod row {
        use super::TextStyle;

        pub const HEADER: TextStyle = TextStyle::Body;
        pub const TEXT: TextStyle = TextStyle::Compact;
        pub const TALL: f32 = 42.0;
        pub const COMPACT: f32 = 28.0;
        pub const GAP: f32 = 4.0;
        pub const PAD: f32 = 10.0;
        pub const TOP: f32 = 4.0;
        pub const TITLE: f32 = 18.0;
        pub const DETAIL: f32 = 16.0;
        pub const LEAST: f32 = 80.0;
        // the chips and the box keep this off the title
        pub const SPLIT: f32 = 8.0;
        pub const DIM: f32 = 0.5;
    }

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
    fn height(&self) -> f32 {
        if self.m_compact {
            row::COMPACT
        } else {
            row::TALL
        }
    }

    // the most rows on screen before the list scrolls
    fn most(&self) -> usize {
        if self.m_compact {
            shown::COMPACT
        } else {
            shown::TALL
        }
    }
}

// what a click on a select list did, with the index of its row
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picked {
    Select(usize),
    Toggle(usize),
}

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
        if count == 0 {
            return None;
        }

        let theme: Theme = *self.theme();
        let pitch: f32 = style.height() + row::GAP;
        let tall: f32 = pitch * count.min(style.most()) as f32;
        let width: f32 = self.available().w;
        let outer: Rect = self.place(Vec2::new(width, tall + INSET));
        let bar: f32 = if count > style.most() {
            theme.sizes.scrollbar + GUTTER
        } else {
            0.0
        };
        let back: Rect = Rect::new(outer.x, outer.y, outer.w - bar, outer.h);
        self.painter().roundRect(back, theme.rounding.widget, theme.logFill());

        let list: Id = self.makeId("select");
        let inner: Rect = Rect::new(outer.x + INSET, outer.y + INSET, outer.w - INSET, tall);
        let reveal: Option<usize> = style.m_reveal.filter(|index| *index < count);
        let mut picked: Option<Picked> = None;
        self.together(|ui| {
            ui.stackAt("select list", inner, Stack::vertical().withGap(Space::None), |ui| {
                ui.size(Size::Fixed(tall)).rows(
                    count,
                    pitch,
                    reveal,
                    |index| list.with(index),
                    |ui, index| {
                        let chosen: bool = selected == Some(index);
                        picked = ui.selectRow(index, chosen, style, &item(index)).or(picked);
                    },
                );
            });
        });
        // over the bands that fade the last rows
        let edge: Color = theme.palette.get(Slot::WidgetBorder);
        self.painter().border(back, theme.rounding.widget, theme.sizes.border, edge);
        picked
    }

    fn selectRow(&mut self, index: usize, chosen: bool, style: &SelectStyle<'_>, item: &SelectItem) -> Option<Picked> {
        let theme: Theme = *self.theme();
        let room: Rect = self.available();
        let rect: Rect = Rect::new(room.x, room.y, room.w, style.height());
        let id: Id = self.makeId("select");
        let side: f32 = theme.sizes.check;
        let square: Rect = Rect::new(rect.x + row::PAD, rect.y + (rect.h - side) * 0.5, side, side);
        let zone: Rect = Rect::new(rect.x, rect.y, row::PAD + side + row::SPLIT * 0.5, rect.h);
        let flip: ItemState = self.interact(id.with("flip"), zone, Sense::click().focusable());
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());

        let lit: f32 = super::hovered(self, &state);
        self.painter().rect(rect, theme.faint().faded(lit));

        if chosen {
            self.rowHighlight(rect, theme.sizes.bar);
        }

        let over: bool = flip.m_hovered && flip.m_enabled;
        tick(self, flip.m_id, square, item.m_enabled, over);

        let share: f32 = if item.m_enabled { 1.0 } else { row::DIM };
        let left: f32 = square.right() + row::SPLIT;
        let text: Rect = Rect::new(left, rect.y, rect.right() - row::PAD - left, rect.h);
        self.faded(share, |ui| ui.selectText(text, style, item));

        super::focusRing(self, &state);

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

    fn selectText(&mut self, rect: Rect, style: &SelectStyle<'_>, item: &SelectItem) {
        let (ink, muted, accent): (Color, Color, Color) =
            (self.color(Slot::Text), self.color(Slot::MutedText), self.color(Slot::Accent));
        let top: f32 = if style.m_compact {
            rect.y + (rect.h - row::TITLE) * 0.5
        } else {
            rect.y + row::TOP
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
        let first: usize = fitting(&widths, gap, rect.w - row::LEAST);
        let taken: &[Tag] = &tags[first..];
        let end: f32 = self.tagsEnding(rect.right(), top, taken);
        let right: f32 = if taken.is_empty() {
            rect.right()
        } else {
            end + gap - row::SPLIT
        };
        let title: Rect = Rect::new(rect.x, top, right - rect.x, row::TITLE);
        self.caption(title, &item.m_title, row::HEADER, Align::Start, ink);
        if !style.m_compact {
            let detail: Rect = Rect::new(rect.x, title.bottom(), rect.w, row::DETAIL);
            self.caption(detail, &item.m_detail, row::TEXT, Align::Start, muted);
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
