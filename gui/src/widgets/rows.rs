use super::Look;
use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::layout::{Align, Axis};
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::shape::LabelPlace;
use crate::theme::style::RowsStyle;
use crate::theme::{Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// the noun of a count line with its plural and suffix
fn counted(count: usize, noun: &str, suffix: &str) -> String {
    let plural: &str = if count == 1 { "" } else { "s" };
    format!(" {noun}{plural}{suffix}")
}

impl<'f> Ui<'f> {
    // a bold label with its value at the right, long values wrap below
    pub fn infoRow(&mut self, label: &str, value: &str) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let id: Id = self.makeId(("info", label));
        let width: f32 = self.available().w;
        let room: f32 = width * (1.0 - skin.info.ratio) - skin.info.split;
        let inline: bool = !value.contains('\n') && self.measure(skin.info.value, value).x <= room;
        let ink: Color = self.color(Slot::Text);
        let muted: Color = self.color(Slot::MutedText);
        let state: ItemState = if inline {
            let rect: Rect = self.place(Vec2::new(width, skin.info.row));

            self.trail(skin.info.gap);

            let split: f32 = rect.w * skin.info.ratio;
            let left: Rect = Rect::new(rect.x, rect.y, split, rect.h);
            let right: Rect =
                Rect::new(left.right() + skin.info.split, rect.y, rect.w - split - skin.info.split, rect.h);

            self.caption(left, label, skin.rows.name, Align::Start, ink);
            self.caption(right, value, skin.info.value, Align::End, muted);
            self.interact(id, rect, Sense::hover())
        } else {
            let size: f32 = skin.info.value.size(&self.theme().fonts);
            let wrap: f32 = (width - skin.info.indent).max(0.0);
            let tall: f32 = self.fonts().measureWrapped(skin.info.value.face(), size, value, wrap).y;
            let below: f32 = tall.max(skin.info.row);
            let rect: Rect = self.place(Vec2::new(width, skin.info.stacked + below));

            self.trail(skin.info.below);

            let at: Vec2 = Vec2::new(rect.x + skin.info.indent, rect.y + skin.info.stacked + (below - tall) * 0.5);

            self.caption(Rect::new(rect.x, rect.y, rect.w, skin.info.row), label, skin.rows.name, Align::Start, ink);

            self.painter().textWrapped(at, skin.info.value.face(), size, wrap, value, muted);
            self.interact(id, rect, Sense::hover())
        };
        self.add(state, Look::None).said(Role::Label, label, value)
    }

    // a bold count with its noun, then trailing text
    pub fn countLine(&mut self, count: usize, noun: &str, suffix: &str, trailing: &str) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let id: Id = self.makeId(("count", noun));
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, skin.count.row));

        self.trail(skin.count.gap);

        let number: String = count.to_string();
        let noun: String = counted(count, noun, suffix);
        let (ink, muted): (Color, Color) = (self.color(Slot::Text), self.color(Slot::MutedText));
        let parts: [(&str, TextStyle, Color); 3] =
            [(&number, skin.count.number, ink), (&noun, skin.count.text, muted), (trailing, skin.count.text, ink)];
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
        let skin: Style = self.theme().style;
        let id: Id = self.makeId(("note", text));
        let width: f32 = self.available().w;
        let measured: Vec2 = self.fonts().measureWrapped(Face::Sans, skin.note.size, text, width);
        let rect: Rect = self.place(Vec2::new(width, measured.y));

        self.trail(skin.note.gap);

        self.painter().textWrapped(rect.pos(), Face::Sans, skin.note.size, rect.w, text, color);

        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::None).said(Role::Label, text, "")
    }

    // a faint line with room above and below it
    pub fn divider(&mut self) {
        let skin: Style = self.theme().style;
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, skin.divider.pad * 2.0));

        self.trail(skin.divider.gap);

        let color: Color = self.theme().divider();
        let thickness: f32 = self.theme().sizes.border;
        let line: Rect = Rect::new(
            rect.x + skin.divider.inset,
            rect.y + skin.divider.pad,
            rect.w - skin.divider.inset * 2.0,
            thickness,
        );
        self.painter().stroke(line, color);
    }

    // a tinted row with a stripe down its left edge
    pub fn rowAccent(&mut self, rect: Rect, color: Color) {
        let skin: Style = self.theme().style;
        let stripe: Rect = Rect::new(
            rect.x,
            rect.y + skin.stripe.inset,
            skin.stripe.stripe,
            (rect.h - skin.stripe.inset * 2.0).max(0.0),
        );
        self.painter().rect(rect, color.withAlpha(skin.stripe.tint));
        self.painter().stroke(stripe, color);
    }

    // the picked row of a list, a zero bar leaves only the tint
    pub fn rowHighlight(&mut self, rect: Rect, bar: f32) {
        let skin: Style = self.theme().style;
        let accent: Color = self.color(Slot::Accent);
        let tint: Color = self.color(Slot::MutedText).faded(skin.stripe.picked);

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
        let theme: &Theme = self.theme();
        let height: f32 = theme.style.rows.height(theme.sizes.entry);
        self.openTall(kind, label, height)
    }

    pub(crate) fn openTall(&mut self, kind: &str, label: &str, height: f32) -> ItemState {
        let id: Id = self.makeId((kind, label));
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, height));
        self.interact(id, rect, Sense::hover())
    }

    // label and a control of the given width at the end of a row
    pub(crate) fn endParts(&self, row: Rect, width: f32, gap: f32) -> (Rect, Rect) {
        let rows: RowsStyle = self.theme().style.rows;
        if rows.place == LabelPlace::Above {
            return rows.split(row);
        }

        let rect: Rect = Rect::new(row.right() - width, row.y, width, row.h);
        (Rect::new(row.x, row.y, rect.x - gap - row.x, row.h), rect)
    }

    // the bold label of a row, lit while the row is pointed at
    pub(crate) fn rowLabel(&mut self, row: &ItemState, rect: Rect, text: &str) {
        let skin: Style = self.theme().style;
        let over: bool = row.m_hovered && row.m_enabled;
        let ink: Color = self.color(if over { Slot::HoverText } else { Slot::Text });
        self.dimmed(row, |ui| ui.caption(rect, text, skin.rows.name, Align::Start, ink));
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
