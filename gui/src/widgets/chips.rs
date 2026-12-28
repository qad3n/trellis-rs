use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::layout::Align;
use crate::response::{ItemState, Response, Sense};
use crate::theme::{Slot, Theme};
use layout::{HEADER, chip};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod layout {
    use crate::text::TextStyle;

    pub const HEADER: TextStyle = TextStyle::Heading;

    pub mod chip {
        use super::TextStyle;

        pub const TEXT: TextStyle = TextStyle::SmallStrong;
        pub const HEIGHT: f32 = 18.0;
        pub const PAD: f32 = 14.0;
        pub const GAP: f32 = 6.0;
        pub const LINE: f32 = 4.0;
        pub const REMOVE: f32 = 14.0;
        // shares of the chip colour
        pub const SHADE: f32 = 0.62;
        pub const EDGE: f32 = 0.0;
        pub const BORDER: f32 = 0.55;
        pub const LIFT: f32 = 0.3;
    }
}

const MARK: &str = "x";
// the highest count a tag shows
const MOST: usize = 13;

// what a queued removable chip paints
#[derive(Clone, Debug)]
pub(crate) struct Chip {
    pub(crate) m_text: String,
    m_color: Color,
}

// a short label in a box of its colour
#[derive(Clone, Debug, PartialEq)]
pub struct Tag {
    pub m_text: String,
    pub m_color: Color,
}

impl Tag {
    pub fn new(text: &str, color: Color) -> Self { Self { m_text: text.to_string(), m_color: color } }

    // the same with how many more there are after it
    pub fn counted(text: &str, extra: usize, color: Color) -> Self {
        if extra == 0 {
            return Self::new(text, color);
        }

        let extra: usize = extra.min(MOST);
        Self { m_text: format!("{text} +{extra}"), m_color: color }
    }
}

// where boxes of these widths sit in lines no wider than the room
fn flow(widths: &[f32], room: f32) -> Vec<Vec2> {
    let mut at: Vec2 = Vec2::ZERO;
    widths
        .iter()
        .map(|width| {
            if at.x > 0.0 && at.x + width > room {
                at = Vec2::new(0.0, at.y + chip::HEIGHT + chip::LINE);
            }
            let spot: Vec2 = at;

            at.x += width + chip::GAP;
            spot
        })
        .collect()
}

impl<'f> Ui<'f> {
    // chips that wrap onto lines, returns the one a click asked to remove
    pub fn chipFlow(&mut self, labels: &[impl AsRef<str>], color: Color, tip: Option<&str>) -> Option<usize> {
        if labels.is_empty() {
            return None;
        }

        let room: f32 = self.available().w;
        let widths: Vec<f32> =
            labels.iter().map(|label| (self.tagWidth(label.as_ref()) + chip::REMOVE).min(room)).collect();
        let spots: Vec<Vec2> = flow(&widths, room);
        let height: f32 = spots.last().map_or(0.0, |spot| spot.y) + chip::HEIGHT;
        let area: Rect = self.place(Vec2::new(room, height));
        let mut clicked: Option<usize> = None;
        self.together(|ui| {
            for (index, label) in labels.iter().enumerate() {
                let text: &str = label.as_ref();
                let id: Id = ui.makeId(("chip", text));
                let rect: Rect = Rect::fromPosSize(area.pos() + spots[index], Vec2::new(widths[index], chip::HEIGHT));
                let state: ItemState = ui.interact(id, rect, Sense::click().focusable());
                let response: Response<'_, '_> =
                    ui.add(state, Look::Chip(Chip { m_text: text.to_string(), m_color: color }));
                if let Some(tip) = tip {
                    response.tip(tip);
                }

                if state.m_clicked {
                    clicked = Some(index);
                }
            }
        });
        clicked
    }

    // a line of tags from the left or the right
    pub fn tagRow(&mut self, tags: &[Tag], align: Align) {
        let widths: f32 = tags.iter().map(|tag| self.tagWidth(&tag.m_text) + chip::GAP).sum();
        let width: f32 = (widths - chip::GAP).max(0.0);
        let area: Rect = self.place(Vec2::new(width, chip::HEIGHT));
        let left: f32 = area.x + crate::layout::aligned(align, area.w, width);
        self.tagsEnding(left + width, area.y, tags);
    }

    // a heading with its tags at the right end
    pub fn tagHeader(&mut self, title: &str, tags: &[Tag]) -> Response<'_, 'f> {
        let id: Id = self.makeId(("tagged", title));
        let width: f32 = self.available().w;
        let height: f32 = self.theme().sizes.entry;
        let rect: Rect = self.place(Vec2::new(width, height));
        let free: f32 = self.tagsEnding(rect.right(), rect.y + (rect.h - chip::HEIGHT) * 0.5, tags);
        let ink: Color = self.color(Slot::Text);
        let room: Rect = Rect::new(rect.x, rect.y, free - rect.x, rect.h);
        self.caption(room, title, HEADER, Align::Start, ink);

        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::None).said(Role::Header, title, "")
    }

    pub(crate) fn tagWidth(&mut self, text: &str) -> f32 { self.measure(chip::TEXT, text).x + chip::PAD }

    // paints tags that end at the right edge, returns where the room left of them ends
    pub(crate) fn tagsEnding(&mut self, right: f32, top: f32, tags: &[Tag]) -> f32 {
        let ink: Color = self.color(Slot::Text);
        let mut right: f32 = right;
        for (index, tag) in tags.iter().enumerate().rev() {
            let width: f32 = self.tagWidth(&tag.m_text);
            let rect: Rect = Rect::new(right - width, top, width, chip::HEIGHT);
            fill(self, rect, tag.m_color);

            self.caption(rect, &tag.m_text, chip::TEXT, Align::Center, ink);

            if self.recording() {
                let id: Id = self.makeId(("tag", index));
                let state: ItemState = ItemState::new(id, rect, true);
                self.note(&state, Role::Badge, &tag.m_text, false, None);
            }

            right -= width + chip::GAP;
        }
        right
    }
}

fn fill(ui: &mut Ui<'_>, rect: Rect, color: Color) {
    let theme: Theme = *ui.theme();
    super::frame(
        ui.painter(),
        &theme,
        rect,
        color.scaled(chip::SHADE),
        color.scaled(chip::EDGE).withAlpha(chip::BORDER),
    );
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, chip: &Chip) {
    let rect: Rect = item.m_state.m_rect;
    let ink: Color = ui.color(Slot::Text);
    let hover: f32 = super::hovered(ui, &item.m_state);
    fill(ui, rect, chip.m_color.lerp(ink, chip::LIFT * hover));

    let split: f32 = rect.w - chip::REMOVE;
    let text: Rect = Rect::new(rect.x, rect.y, split, rect.h);
    let mark: Rect = Rect::new(text.right(), rect.y, chip::REMOVE, rect.h);

    ui.caption(text, &chip.m_text, chip::TEXT, Align::Center, ink);
    ui.caption(mark, MARK, chip::TEXT, Align::Start, ink);

    super::focusRing(ui, &item.m_state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chipsMoveToTheNextLineOnceTheyRunPastTheRoom() {
        let spots: Vec<Vec2> = flow(&[40.0, 40.0, 40.0], 90.0);
        assert_eq!(spots, vec![Vec2::ZERO, Vec2::new(46.0, 0.0), Vec2::new(0.0, 22.0)]);
        assert_eq!(flow(&[200.0], 90.0), vec![Vec2::ZERO]);
    }

    #[test]
    fn extraCountsStopAtTheMost() {
        assert_eq!(Tag::counted("Rare", 0, Color::WHITE).m_text, "Rare");
        assert_eq!(Tag::counted("Rare", 2, Color::WHITE).m_text, "Rare +2");
        assert_eq!(Tag::counted("Rare", 99, Color::WHITE).m_text, "Rare +13");
    }
}
