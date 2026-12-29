use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::layout::Align;
use crate::response::{ItemState, Response, Sense};
use crate::theme::{Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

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
fn flow(widths: &[f32], room: f32, skin: &Style) -> Vec<Vec2> {
    let mut at: Vec2 = Vec2::ZERO;
    widths
        .iter()
        .map(|width| {
            if at.x > 0.0 && at.x + width > room {
                at = Vec2::new(0.0, at.y + skin.chip.height + skin.chip.line);
            }
            let spot: Vec2 = at;

            at.x += width + skin.chip.gap;
            spot
        })
        .collect()
}

impl<'f> Ui<'f> {
    // chips that wrap onto lines, returns the one a click asked to remove
    pub fn chipFlow(&mut self, labels: &[impl AsRef<str>], color: Color, tip: Option<&str>) -> Option<usize> {
        let skin: Style = self.theme().style;
        if labels.is_empty() {
            return None;
        }

        let room: f32 = self.available().w;
        let widths: Vec<f32> =
            labels.iter().map(|label| (self.tagWidth(label.as_ref()) + skin.chip.remove).min(room)).collect();
        let spots: Vec<Vec2> = flow(&widths, room, &skin);
        let height: f32 = spots.last().map_or(0.0, |spot| spot.y) + skin.chip.height;
        let area: Rect = self.place(Vec2::new(room, height));
        let mut clicked: Option<usize> = None;
        self.together(|ui| {
            for (index, label) in labels.iter().enumerate() {
                let text: &str = label.as_ref();
                let id: Id = ui.makeId(("chip", text));
                let rect: Rect =
                    Rect::fromPosSize(area.pos() + spots[index], Vec2::new(widths[index], skin.chip.height));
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
        let skin: Style = self.theme().style;
        let widths: f32 = tags.iter().map(|tag| self.tagWidth(&tag.m_text) + skin.chip.gap).sum();
        let width: f32 = (widths - skin.chip.gap).max(0.0);
        let area: Rect = self.place(Vec2::new(width, skin.chip.height));
        let left: f32 = area.x + crate::layout::aligned(align, area.w, width);
        self.tagsEnding(left + width, area.y, tags);
    }

    // a heading with its tags at the right end
    pub fn tagHeader(&mut self, title: &str, tags: &[Tag]) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let id: Id = self.makeId(("tagged", title));
        let width: f32 = self.available().w;
        let height: f32 = self.theme().sizes.entry;
        let rect: Rect = self.place(Vec2::new(width, height));
        let free: f32 = self.tagsEnding(rect.right(), rect.y + (rect.h - skin.chip.height) * 0.5, tags);
        let ink: Color = self.color(Slot::Text);
        let room: Rect = Rect::new(rect.x, rect.y, free - rect.x, rect.h);
        self.caption(room, title, skin.chip.title, Align::Start, ink);

        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::None).said(Role::Header, title, "")
    }

    pub(crate) fn tagWidth(&mut self, text: &str) -> f32 {
        let skin: Style = self.theme().style;
        self.measure(skin.chip.text, text).x + skin.chip.pad
    }

    // paints tags that end at the right edge, returns where the room left of them ends
    pub(crate) fn tagsEnding(&mut self, right: f32, top: f32, tags: &[Tag]) -> f32 {
        let skin: Style = self.theme().style;
        let ink: Color = self.color(Slot::Text);
        let mut right: f32 = right;
        for (index, tag) in tags.iter().enumerate().rev() {
            let width: f32 = self.tagWidth(&tag.m_text);
            let rect: Rect = Rect::new(right - width, top, width, skin.chip.height);
            fill(self, rect, tag.m_color);

            self.caption(rect, &tag.m_text, skin.chip.text, Align::Center, ink);

            if self.recording() {
                let id: Id = self.makeId(("tag", index));
                let state: ItemState = ItemState::new(id, rect, true);
                self.note(&state, Role::Badge, &tag.m_text, false, None);
            }

            right -= width + skin.chip.gap;
        }
        right
    }
}

pub(crate) fn fill(ui: &mut Ui<'_>, rect: Rect, color: Color) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    super::frame(
        ui.painter(),
        &theme,
        rect,
        color.scaled(skin.chip.shade),
        color.scaled(skin.chip.edge).withAlpha(skin.chip.border),
    );
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, chip: &Chip) {
    let skin: Style = ui.theme().style;
    let rect: Rect = item.m_state.m_rect;
    let ink: Color = ui.color(Slot::Text);
    let hover: f32 = super::hovered(ui, &item.m_state);
    fill(ui, rect, chip.m_color.lerp(ink, skin.chip.lift * hover));

    let split: f32 = rect.w - skin.chip.remove;
    let text: Rect = Rect::new(rect.x, rect.y, split, rect.h);
    let mark: Rect = Rect::new(text.right(), rect.y, skin.chip.remove, rect.h);

    ui.caption(text, &chip.m_text, skin.chip.text, Align::Center, ink);
    ui.caption(mark, MARK, skin.chip.text, Align::Start, ink);

    super::focusRing(ui, &item.m_state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chipsMoveToTheNextLineOnceTheyRunPastTheRoom() {
        let spots: Vec<Vec2> = flow(&[40.0, 40.0, 40.0], 90.0, &Style::default());
        assert_eq!(spots, vec![Vec2::ZERO, Vec2::new(46.0, 0.0), Vec2::new(0.0, 22.0)]);
        assert_eq!(flow(&[200.0], 90.0, &Style::default()), vec![Vec2::ZERO]);
    }

    #[test]
    fn extraCountsStopAtTheMost() {
        assert_eq!(Tag::counted("Rare", 0, Color::WHITE).m_text, "Rare");
        assert_eq!(Tag::counted("Rare", 2, Color::WHITE).m_text, "Rare +2");
        assert_eq!(Tag::counted("Rare", 99, Color::WHITE).m_text, "Rare +13");
    }
}
