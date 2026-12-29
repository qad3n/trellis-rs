use super::{Item, Look, glyph};
use crate::context::{Id, Ui};
use crate::layout::Align;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::shape::{HeaderShape, TitlePlace};
use crate::theme::style::SectionStyle;
use crate::theme::{Shade, Slot, Style, Theme, shade};
use std::hash::Hash;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// whether a section was opened or shut by the user, none keeps the default
#[derive(Clone, Copy, Debug, Default)]
struct Folded(Option<bool>);

impl<'f> Ui<'f> {
    // a header that opens and shuts the content below it, open sets how it starts
    pub fn section(&mut self, title: &str, open: bool, add: impl FnOnce(&mut Self)) -> Response<'_, 'f> {
        self.sectionKeyed(title, title, open, add)
    }

    // the same with a note at its right end
    pub fn sectionWith(
        &mut self,
        title: &str,
        trailing: &str,
        open: bool,
        add: impl FnOnce(&mut Self),
    ) -> Response<'_, 'f> {
        self.disclosure(title, [title, trailing], open, add)
    }

    // the same with its open state kept under a key, for a title that changes while it is shown
    pub fn sectionKeyed(
        &mut self,
        key: impl Hash,
        title: &str,
        open: bool,
        add: impl FnOnce(&mut Self),
    ) -> Response<'_, 'f> {
        self.disclosure(key, [title, ""], open, add)
    }

    fn disclosure(
        &mut self,
        key: impl Hash,
        [title, trailing]: [&str; 2],
        open: bool,
        add: impl FnOnce(&mut Self),
    ) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let (state, amount): (ItemState, f32) = self.id(("section", key), |ui| {
            let id: Id = ui.makeId("header");
            let width: f32 = ui.available().w;
            let rect: Rect = ui.place(Vec2::new(width, skin.section.height));
            let state: ItemState = ui.interact(id, rect, Sense::click().focusable());
            let mut shown: bool = ui.kept::<Folded>(id).0.unwrap_or(open);
            if state.m_clicked {
                shown = !shown;
                ui.kept::<Folded>(id).0 = Some(shown);
            }

            let amount: f32 = ui.toggled(id.with(super::lights::ON), shown);

            // the open box sits close to its title
            let snug: f32 = ui.theme().spacing.snug;
            let gap: f32 = ui.region().gap();
            ui.region().advance((snug - gap).min(0.0) * amount);

            ui.reveal(shown, |ui| ui.sunk(add));
            (state, amount)
        });
        self.add(state, Look::Section { title: title.to_string(), trailing: trailing.to_string(), open: amount })
    }
}

impl<'f> Ui<'f> {
    // a title over an accent rule that opens a group of rows
    pub fn header(&mut self, text: &str) -> Response<'_, 'f> { self.headerWith(text, "") }

    // the same with a note at its right end
    pub fn headerWith(&mut self, text: &str, trailing: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId(("header", text));
        if let Some(frame) = self.m_frame.take().filter(|_| self.theme().style.card.title != TitlePlace::Above) {
            return self.boxTitle(id, frame, text, trailing);
        }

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

// the room a note takes at the end of a header with the gap before it
fn noteRoom(ui: &mut Ui<'_>, rect: Rect, trailing: &str) -> f32 {
    if trailing.is_empty() {
        return 0.0;
    }

    let look: SectionStyle = ui.theme().style.section;
    ui.measure(TextStyle::Compact, trailing).x.min(rect.w * look.trailing) + look.pad
}

pub(crate) fn paintHeader(ui: &mut Ui<'_>, item: &Item, text: &str, trailing: &str) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let rect: Rect = item.m_state.m_rect;
    let title: Color = theme.palette.get(Slot::HeaderTitle);
    let hovered: bool = item.m_state.m_hovered && item.m_tip.is_some();
    let shape: HeaderShape = if theme.look.tactical_headers {
        HeaderShape::Tactical
    } else {
        skin.section.header
    };
    let inset: f32 = if shape == HeaderShape::Band {
        skin.section.title
    } else {
        0.0
    };
    let past: f32 = match noteRoom(ui, rect, trailing) {
        0.0 => 0.0,
        room => room + inset,
    };
    let end: Rect = Rect::new(rect.right() - past, rect.y, (past - inset).max(0.0), rect.h);
    match shape {
        HeaderShape::Tactical => {
            let room: Rect = Rect::new(rect.x, rect.y, rect.w - past, rect.h);
            tactical(
                ui,
                room,
                text,
                if hovered {
                    shade(theme.palette.get(Slot::Accent), Shade::Bright)
                } else {
                    title
                },
            );
        }

        HeaderShape::Band => {
            let painter: &mut Painter = ui.painter();
            painter.rect(rect, theme.faint());
            if hovered {
                painter.rect(rect, theme.whisper());
            }
            painter.underline(rect, theme.sizes.bar, theme.glow());

            let room: Rect = Rect::new(rect.x + inset, rect.y, (rect.w - inset - past).max(0.0), rect.h);
            ui.caption(room, text, TextStyle::Strong, Align::Start, title);
        }

        HeaderShape::Rule | HeaderShape::Plain => {
            if shape == HeaderShape::Rule {
                ui.painter().underline(rect, skin.section.rule, theme.divider());
            }

            let room: Rect = Rect::new(rect.x, rect.y, (rect.w - past).max(0.0), rect.h);
            ui.caption(room, text, TextStyle::Strong, Align::Start, title);
        }
    }
    ui.caption(end, trailing, TextStyle::Compact, Align::End, theme.palette.get(Slot::MutedText));
}

// capitals with a rule from their end to the far side
fn tactical(ui: &mut Ui<'_>, room: Rect, text: &str, ink: Color) {
    let theme: Theme = *ui.theme();
    let look: SectionStyle = theme.style.section;
    let upper: String = text.to_uppercase();
    let written: f32 = ui.measure(TextStyle::CompactStrong, &upper).x.min(room.w);

    ui.caption(room, &upper, TextStyle::CompactStrong, Align::Start, ink);

    let left: f32 = room.x + written + look.pad;
    let rule: Rect = Rect::new(left, room.center().y - look.rule * 0.5, (room.right() - left).max(0.0), look.rule);
    ui.painter().stroke(rule, theme.divider());
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, [title, trailing]: [&str; 2], open: f32) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let hover: f32 = super::hovered(ui, state);
    let lit: f32 = open.max(hover);
    let (dim, bright): (Color, Color) = (theme.palette.get(Slot::MutedText), theme.palette.get(Slot::Text));
    let ink: Color = dim.lerp(bright, lit);
    let caret: Rect = glyph::slot(rect, rect.x + skin.section.edge, skin.section.caret);
    let painter: &mut Painter = ui.painter();
    painter.rect(rect, theme.faint().faded(hover));

    glyph::caret(painter, caret, open, ink, &skin);

    let left: f32 = caret.right() + theme.spacing.snug;
    let past: f32 = noteRoom(ui, rect, trailing);
    let room: Rect = Rect::new(left, rect.y, (rect.right() - past - left).max(0.0), rect.h);
    ui.caption(room, title, TextStyle::Strong, Align::Start, ink);
    if past > 0.0 {
        let end: Rect = Rect::new(rect.right() - past + skin.section.pad, rect.y, past - skin.section.pad, rect.h);
        ui.caption(end, trailing, TextStyle::Compact, Align::End, dim);
    }

    super::focusRing(ui, state);
}
