use super::{Item, Look, glyph};
use crate::context::{Id, Ui};
use crate::layout::Align;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Shade, Slot, Theme, shade};
use std::hash::Hash;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod layout {
    pub const HEIGHT: f32 = 20.0;
    pub const CARET: f32 = 10.0;
    pub const PAD: f32 = 10.0;
    // the rect and the style each pad the title
    pub const TITLE: f32 = PAD * 2.0;
    // most of a header its trailing note takes
    pub const TRAILING: f32 = 0.55;
    // rule after bare title
    pub const RULE: f32 = 1.0;
    // caret inset
    pub const EDGE: f32 = 1.0;
}

// whether a section was opened or shut by the user, none keeps the default
#[derive(Clone, Copy, Debug, Default)]
struct Folded(Option<bool>);

impl<'f> Ui<'f> {
    // a header that opens and shuts the content below it, open sets how it starts
    pub fn section(&mut self, title: &str, open: bool, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        self.sectionKeyed(title, title, open, add)
    }

    // the same with its open state kept under a key, for a title that changes while it is shown
    pub fn sectionKeyed(
        &mut self,
        key: impl Hash,
        title: &str,
        open: bool,
        add: impl FnOnce(&mut Self),
    ) -> Response<'_, 'f> {
        let (state, amount): (ItemState, f32) = self.id(("section", key), |ui| {
            let id: Id = ui.makeId("header");
            let width: f32 = ui.available().w;
            let rect: Rect = ui.place(Vec2::new(width, layout::HEIGHT));
            let state: ItemState = ui.interact(id, rect, Sense::click().focusable());
            let mut shown: bool = ui.kept::<Folded>(id).0.unwrap_or(open);
            if state.m_clicked {
                shown = !shown;
                ui.kept::<Folded>(id).0 = Some(shown);
            }

            let amount: f32 = ui.toggled(id.with(super::lights::ON), shown);

            ui.reveal(shown, |ui| ui.sunk(add));
            (state, amount)
        });
        self.add(state, Look::Section { title: title.to_string(), open: amount })
    }
}

impl<'f> Ui<'f> {
    // a title over an accent rule that opens a group of rows
    pub fn header(&mut self, text: &str) -> Response<'_, 'f> { self.headerWith(text, "") }

    // the same with a note at its right end
    pub fn headerWith(&mut self, text: &str, trailing: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId(("header", text));
        let width: f32 = self.available().w;
        let height: f32 = self.theme().sizes.header;
        let rect: Rect = self.place(Vec2::new(width, height));
        let state: ItemState = self.interact(id, rect, Sense::hover());
        self.add(state, Look::Header { text: text.to_string(), trailing: trailing.to_string() })
    }

    // small capitals over a part of a group
    pub fn subHeader(&mut self, text: &str) -> Response<'_, 'f> {
        self.text(&text.to_uppercase(), TextStyle::CompactStrong, Slot::MutedText)
    }
}

pub(crate) fn paintHeader(ui: &mut Ui<'_>, item: &Item, text: &str, trailing: &str) {
    let theme: Theme = *ui.theme();
    let rect: Rect = item.m_state.m_rect;
    let title: Color = theme.palette.get(Slot::HeaderTitle);
    let note: f32 = ui.measure(TextStyle::Compact, trailing).x.min(rect.w * layout::TRAILING);
    let past: f32 = if trailing.is_empty() {
        0.0
    } else {
        note + layout::PAD * 2.0
    };
    let end: Rect = Rect::new(rect.right() - past, rect.y, (past - layout::PAD).max(0.0), rect.h);
    let hovered: bool = item.m_state.m_hovered && item.m_tip.is_some();
    if theme.look.tactical_headers {
        let title: Color = if hovered {
            shade(theme.palette.get(Slot::Accent), Shade::Bright)
        } else {
            title
        };
        let upper: String = text.to_uppercase();
        let room: Rect = Rect::new(rect.x, rect.y, rect.w - past, rect.h);
        let written: f32 = ui.measure(TextStyle::CompactStrong, &upper).x.min(room.w);

        ui.caption(room, &upper, TextStyle::CompactStrong, Align::Start, title);

        let left: f32 = room.x + written + layout::PAD;
        let rule: Rect =
            Rect::new(left, room.center().y - layout::RULE * 0.5, (room.right() - left).max(0.0), layout::RULE);
        ui.painter().stroke(rule, theme.divider());
    } else {
        let painter: &mut Painter = ui.painter();
        painter.rect(rect, theme.faint());
        if hovered {
            painter.rect(rect, theme.whisper());
        }
        painter.underline(rect, theme.sizes.bar, theme.glow());

        let room: Rect = Rect::new(rect.x + layout::TITLE, rect.y, (rect.w - layout::TITLE - past).max(0.0), rect.h);
        ui.caption(room, text, TextStyle::Strong, Align::Start, title);
    }
    ui.caption(end, trailing, TextStyle::Compact, Align::End, theme.palette.get(Slot::MutedText));
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, title: &str, open: f32) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let hover: f32 = super::hovered(ui, state);
    let lit: f32 = open.max(hover);
    let (dim, bright): (Color, Color) = (theme.palette.get(Slot::MutedText), theme.palette.get(Slot::Text));
    let ink: Color = dim.lerp(bright, lit);
    let caret: Rect = glyph::slot(rect, rect.x + layout::EDGE, layout::CARET);
    let painter: &mut Painter = ui.painter();
    painter.rect(rect, theme.faint().faded(hover));

    glyph::caret(painter, caret, open, ink);

    let left: f32 = caret.right() + theme.spacing.snug;
    ui.caption(Rect::new(left, rect.y, rect.right() - left, rect.h), title, TextStyle::Compact, Align::Start, ink);

    super::focusRing(ui, state);
}
