use super::Look;
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::layout::{Align, Axis};
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Slot, Theme};
pub(crate) use layout::LABEL;
use layout::{NAME, accent, count, divider, info, note, picked};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod layout {
    use crate::text::TextStyle;

    // width of the label column of a row
    pub const LABEL: f32 = 125.0;
    pub const NAME: TextStyle = TextStyle::Strong;

    pub mod info {
        use super::TextStyle;

        pub const VALUE: TextStyle = TextStyle::Compact;
        pub const ROW: f32 = 22.0;
        pub const GAP: f32 = 2.0;
        pub const RATIO: f32 = 0.44;
        pub const SPLIT: f32 = 8.0;
        pub const STACKED: f32 = 20.0;
        pub const INDENT: f32 = 12.0;
        pub const BELOW: f32 = 0.0;
    }

    pub mod count {
        use super::TextStyle;

        pub const NUMBER: TextStyle = TextStyle::Strong;
        pub const TEXT: TextStyle = TextStyle::Body;
        pub const ROW: f32 = 20.0;
        pub const GAP: f32 = 8.0;
    }

    pub mod note {
        use crate::text::Face;

        pub const FACE: Face = Face::Sans;
        pub const SIZE: f32 = 10.0;
        pub const GAP: f32 = 4.0;
    }

    pub mod divider {
        pub const PAD: f32 = 10.0;
        pub const INSET: f32 = 2.0;
        pub const GAP: f32 = 0.0;
    }

    pub mod accent {
        pub const TINT: f32 = 0.12;
        pub const STRIPE: f32 = 3.0;
        pub const INSET: f32 = 2.0;
    }

    pub mod picked {
        pub const TINT: f32 = 0.242;
    }
}

// the noun of a count line with its plural and suffix
fn counted(count: usize, noun: &str, suffix: &str) -> String {
    let plural: &str = if count == 1 { "" } else { "s" };
    format!(" {noun}{plural}{suffix}")
}

impl<'f> Ui<'f> {
    // a bold label with its value at the right, long values wrap below
    pub fn infoRow(&mut self, label: &str, value: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId(("info", label));
        let width: f32 = self.available().w;
        let room: f32 = width * (1.0 - info::RATIO) - info::SPLIT;
        let inline: bool = !value.contains('\n') && self.measure(info::VALUE, value).x <= room;
        let ink: Color = self.color(Slot::Text);
        let muted: Color = self.color(Slot::MutedText);
        let state: ItemState = if inline {
            let rect: Rect = self.place(Vec2::new(width, info::ROW));

            self.trail(info::GAP);

            let split: f32 = rect.w * info::RATIO;
            let left: Rect = Rect::new(rect.x, rect.y, split, rect.h);
            let right: Rect = Rect::new(left.right() + info::SPLIT, rect.y, rect.w - split - info::SPLIT, rect.h);

            self.caption(left, label, NAME, Align::Start, ink);
            self.caption(right, value, info::VALUE, Align::End, muted);
            self.interact(id, rect, Sense::hover())
        } else {
            let size: f32 = info::VALUE.size(&self.theme().fonts);
            let wrap: f32 = (width - info::INDENT).max(0.0);
            let tall: f32 = self.fonts().measureWrapped(info::VALUE.face(), size, value, wrap).y;
            let below: f32 = tall.max(info::ROW);
            let rect: Rect = self.place(Vec2::new(width, info::STACKED + below));

            self.trail(info::BELOW);

            let at: Vec2 = Vec2::new(rect.x + info::INDENT, rect.y + info::STACKED + (below - tall) * 0.5);

            self.caption(Rect::new(rect.x, rect.y, rect.w, info::ROW), label, NAME, Align::Start, ink);

            self.painter().textWrapped(at, info::VALUE.face(), size, wrap, value, muted);
            self.interact(id, rect, Sense::hover())
        };
        self.add(state, Look::None).said(Role::Label, label, value)
    }

    // a bold count with its noun, then trailing text
    pub fn countLine(&mut self, count: usize, noun: &str, suffix: &str, trailing: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId(("count", noun));
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, count::ROW));

        self.trail(count::GAP);

        let number: String = count.to_string();
        let noun: String = counted(count, noun, suffix);
        let (ink, muted): (Color, Color) = (self.color(Slot::Text), self.color(Slot::MutedText));
        let parts: [(&str, TextStyle, Color); 3] =
            [(&number, count::NUMBER, ink), (&noun, count::TEXT, muted), (trailing, count::TEXT, ink)];
        let mut left: f32 = rect.x;
        for (text, style, color) in parts {
            let room: Rect = Rect::new(left, rect.y, rect.right() - left, rect.h);
            self.caption(room, text, style, Align::Start, color);

            left += self.measure(style, text).x;
        }

        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::None).said(Role::Label, &format!("{number}{noun}{trailing}"), "")
    }

    // fine print under a widget
    pub fn noteLine(&mut self, text: &str) -> Response<'_, 'f> {
        let ink: Color = self.color(Slot::MutedText);
        self.noteTinted(text, ink)
    }

    // fine print in the accent colour
    pub fn statusLine(&mut self, text: &str) -> Response<'_, 'f> {
        let ink: Color = self.color(Slot::Accent);
        self.noteTinted(text, ink)
    }

    // fine print in any colour
    pub fn noteTinted(&mut self, text: &str, color: Color) -> Response<'_, 'f> {
        let id: Id = self.makeId(("note", text));
        let width: f32 = self.available().w;
        let measured: Vec2 = self.fonts().measureWrapped(note::FACE, note::SIZE, text, width);
        let rect: Rect = self.place(Vec2::new(width, measured.y));

        self.trail(note::GAP);

        self.painter().textWrapped(rect.pos(), note::FACE, note::SIZE, rect.w, text, color);

        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::None).said(Role::Label, text, "")
    }

    // a faint line with room above and below it
    pub fn divider(&mut self) {
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, divider::PAD * 2.0));

        self.trail(divider::GAP);

        let color: Color = self.theme().divider();
        let thickness: f32 = self.theme().sizes.border;
        let line: Rect =
            Rect::new(rect.x + divider::INSET, rect.y + divider::PAD, rect.w - divider::INSET * 2.0, thickness);
        self.painter().stroke(line, color);
    }

    // a tinted row with a stripe down its left edge
    pub fn rowAccent(&mut self, rect: Rect, color: Color) {
        let stripe: Rect =
            Rect::new(rect.x, rect.y + accent::INSET, accent::STRIPE, (rect.h - accent::INSET * 2.0).max(0.0));
        self.painter().rect(rect, color.withAlpha(accent::TINT));
        self.painter().stroke(stripe, color);
    }

    // the picked row of a list, a zero bar leaves only the tint
    pub fn rowHighlight(&mut self, rect: Rect, bar: f32) {
        let accent: Color = self.color(Slot::Accent);
        let tint: Color = self.color(Slot::MutedText).faded(picked::TINT);

        self.painter().rect(rect, tint);
        self.painter().stroke(Rect::new(rect.x, rect.y, bar, rect.h), accent);
    }

    // sets the gap after the row just placed
    pub(crate) fn trail(&mut self, gap: f32) {
        let snug: f32 = self.theme().spacing.snug;
        if self.region().axis() == Axis::Vertical {
            self.region().advance(gap - snug);
        }
    }

    // takes a full width row one field high, its state covers the label and the control
    pub(crate) fn openRow(&mut self, kind: &str, label: &str) -> ItemState {
        let height: f32 = self.theme().sizes.entry;
        self.openTall(kind, label, height)
    }

    pub(crate) fn openTall(&mut self, kind: &str, label: &str, height: f32) -> ItemState {
        let id: Id = self.makeId((kind, label));
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, height));
        self.interact(id, rect, Sense::hover())
    }

    // the bold label of a row, lit while the row is pointed at
    pub(crate) fn rowLabel(&mut self, row: &ItemState, rect: Rect, text: &str) {
        let over: bool = row.m_hovered && row.m_enabled;
        let ink: Color = self.color(if over { Slot::HoverText } else { Slot::Text });
        self.dimmed(row, |ui| ui.caption(rect, text, NAME, Align::Start, ink));
    }

    // applies a pending enabled call to every widget of the closure
    pub(crate) fn together<R>(&mut self, add: impl FnOnce(&mut Self) -> R) -> R {
        let blocked: bool = std::mem::take(&mut self.m_nextDisabled);
        self.disabled(blocked, add)
    }

    // draws at the alpha a queued widget with this state would have
    pub(crate) fn dimmed<R>(&mut self, state: &ItemState, add: impl FnOnce(&mut Self) -> R) -> R {
        let theme: &Theme = self.theme();
        let alpha: f32 = if state.m_enabled || !self.interactive() {
            1.0
        } else {
            theme.disabled
        };
        self.faded(alpha, add)
    }

    // queues the control of a row, the whole row shows its tip
    pub(crate) fn addRow(&mut self, row: ItemState, state: ItemState, look: Look, label: &str) -> Response<'_, 'f> {
        let recording: bool = self.recording();

        self.add(state, look);

        if let Some(item) = self.item() {
            item.m_host = Some(row);
            item.m_note = super::describe(item).filter(|_| recording).map(|mut note| {
                note.m_label = label.to_string();
                note
            });
        }
        Response::new(self, state)
    }
}

impl Response<'_, '_> {
    // names a widget that painted itself in a recorded tree
    pub(crate) fn said(self, role: Role, label: &str, value: &str) -> Self {
        let mut response: Self = self.note(role, label, false);
        let note: Option<&mut super::Note> = response.ui().item().and_then(|item| item.m_note.as_mut());
        if let Some(note) = note {
            note.m_value = value.to_string();
        }
        response
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countsTakeAPluralUnlessThereIsOne() {
        assert_eq!(counted(0, "item", ""), " items");
        assert_eq!(counted(1, "item", " left"), " item left");
        assert_eq!(counted(2, "item", " left"), " items left");
    }
}
