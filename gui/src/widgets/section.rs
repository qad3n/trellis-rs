use super::{Item, Look, glyph};
use crate::context::{Id, OpenReveal, OpenSunk, Ui};
use crate::layout::{Align, Stack};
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

#[derive(Debug)]
#[must_use]
pub struct OpenSection {
    m_state: ItemState,
    m_amount: f32,
    m_content: Option<(OpenReveal, OpenSunk)>,
}

impl OpenSection {
    pub fn shown(&self) -> bool { self.m_content.is_some() }

    pub fn changed(&self) -> bool { self.m_state.m_changed }
}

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
        let scope: OpenSection = self.beginSection(key, open);
        if scope.shown() {
            add(self);
        }
        self.endSection(scope, title, trailing)
    }

    // content is drawn only while the scope is shown, it ends either way
    pub fn beginSection(&mut self, key: impl Hash, open: bool) -> OpenSection {
        self.beginId(("section", key));

        let id: Id = self.makeId("fold");
        let mut shown: bool = self.kept::<Folded>(id).0.unwrap_or(open);
        let section: OpenSection = self.foldIn(&mut shown);
        if section.changed() {
            self.kept::<Folded>(id).0 = Some(shown);
        }
        section
    }

    // the same with its open state held by the caller
    pub fn beginFold(&mut self, key: impl Hash, open: &mut bool) -> OpenSection {
        self.beginId(("section", key));
        self.foldIn(open)
    }

    fn foldIn(&mut self, shown: &mut bool) -> OpenSection {
        let skin: Style = self.theme().style;

        let id: Id = self.makeId("header");
        let width: f32 = self.available().w;
        let placed: Rect = self.place(Vec2::new(width, skin.section.height));
        let rect: Rect = self.outdented(placed);
        let mut state: ItemState = self.interact(id, rect, Sense::click().focusable());
        if state.m_clicked {
            *shown = !*shown;
            state.m_changed = true;
        }

        let amount: f32 = self.toggled(id.with(super::lights::ON), *shown);

        // the open box sits close to its title
        let snug: f32 = self.theme().spacing.snug;
        let gap: f32 = self.region().gap();
        self.region().advance((snug - gap).min(0.0) * amount);

        let reveal: Option<OpenReveal> = self.beginReveal(*shown, Stack::vertical());
        let content: Option<(OpenReveal, OpenSunk)> = reveal.map(|reveal| (reveal, self.beginSunk()));
        OpenSection { m_state: state, m_amount: amount, m_content: content }
    }

    pub fn endSection(&mut self, open: OpenSection, title: &str, trailing: &str) -> Response<'_, 'f> {
        if let Some((reveal, sunk)) = open.m_content {
            self.endSunk(sunk);

            self.endReveal(reveal);
        }
        self.endId();

        let look: Look =
            Look::Section { title: title.to_string(), trailing: trailing.to_string(), open: open.m_amount };
        self.add(open.m_state, look)
    }
}

impl<'f> Ui<'f> {
    // title that opens a group of rows
    pub fn header(&mut self, text: &str) -> Response<'_, 'f> { self.headerWith(text, "") }

    // the same with a note at its right end
    pub fn headerWith(&mut self, text: &str, trailing: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId(("header", text));
        let theme: Theme = *self.theme();
        let boxed: bool = theme.style.card.title != TitlePlace::Above && !theme.look.tactical_headers;
        if let Some(frame) = self.m_frame.take().filter(|_| boxed) {
            return self.boxTitle(id, frame, text, trailing);
        }

        let width: f32 = self.available().w;
        let height: f32 = theme.sizes.header;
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
            ui.painter().rect(rect, theme.tinted(skin.card.bar, Slot::TitleBar));

            let room: Rect = Rect::new(rect.x + inset, rect.y, (rect.w - inset - past).max(0.0), rect.h);
            let ink: Color = theme.tinted(skin.section.ink, Slot::HeaderTitle);
            ui.caption(room, text, TextStyle::Strong, Align::Start, ink);
        }

        HeaderShape::Line => {
            let room: Rect = Rect::new(rect.x, rect.y, rect.w - past, rect.h);
            let written: f32 = ui.measure(TextStyle::Strong, text).x.min(room.w);

            ui.caption(room, text, TextStyle::Strong, Align::Start, title);

            ruled(ui, room, written, skin.section.line.map_or(theme.divider(), |tint| tint.color(&theme.palette)));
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
    let upper: String = text.to_uppercase();
    let written: f32 = ui.measure(TextStyle::CompactStrong, &upper).x.min(room.w);

    ui.caption(room, &upper, TextStyle::CompactStrong, Align::Start, ink);

    ruled(ui, room, written, theme.divider());
}

// a rule from the end of a written title to the far side
fn ruled(ui: &mut Ui<'_>, room: Rect, written: f32, color: Color) {
    let look: SectionStyle = ui.theme().style.section;
    let left: f32 = room.x + written + look.pad;
    let rule: Rect = Rect::new(left, room.center().y - look.rule * 0.5, (room.right() - left).max(0.0), look.rule);
    ui.painter().stroke(rule, color);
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

    // level with labels of check boxes
    let left: f32 = (caret.right() + theme.spacing.snug).max(rect.x + skin.rows.indent);
    let past: f32 = noteRoom(ui, rect, trailing);
    let room: Rect = Rect::new(left, rect.y, (rect.right() - past - left).max(0.0), rect.h);
    ui.caption(room, title, TextStyle::Strong, Align::Start, ink);
    if past > 0.0 {
        let end: Rect = Rect::new(rect.right() - past + skin.section.pad, rect.y, past - skin.section.pad, rect.h);
        ui.caption(end, trailing, TextStyle::Compact, Align::End, dim);
    }

    super::focusRing(ui, state);
}
