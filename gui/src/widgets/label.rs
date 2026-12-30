use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::host::Cursor;
use crate::layout::{Align, Region, Stack};
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, Layout, TextStyle};
use crate::theme::{Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

#[derive(Clone, Debug)]
pub(crate) struct Text {
    pub(crate) m_text: String,
    m_style: TextStyle,
    m_slot: Slot,
    m_wrap: Option<f32>,
    m_height: f32,
    m_align: Align,
}

impl<'f> Ui<'f> {
    pub fn label(&mut self, text: &str) -> Response<'_, 'f> { self.text(text, TextStyle::Body, Slot::Text) }

    // a title closer to what it heads than to what came before
    pub fn heading(&mut self, text: &str) -> Response<'_, 'f> {
        self.flushItem();

        let (above, below): (f32, f32) = (self.theme().spacing.lg, self.theme().spacing.snug);
        let region: &mut Region = self.region();
        let gap: f32 = region.gap();
        if region.begun() {
            region.advance((above - gap).max(0.0));
        }

        let below: f32 = (below - gap).min(0.0);
        self.written(text, TextStyle::Heading, Slot::Text, Align::Start, below)
    }

    // small grey text for hints under a field or an empty page
    pub fn muted(&mut self, text: &str) -> Response<'_, 'f> { self.text(text, TextStyle::Small, Slot::MutedText) }

    // text in any style and colour, wrapped when it is wider than the room left
    pub fn text(&mut self, text: &str, style: TextStyle, slot: Slot) -> Response<'_, 'f> {
        self.written(text, style, slot, Align::Start, 0.0)
    }

    // text whose wrapped lines each sit in the middle
    pub(crate) fn centred(&mut self, text: &str, style: TextStyle, slot: Slot) {
        self.written(text, style, slot, Align::Center, 0.0);
    }

    // the width text of this width wraps at
    pub(crate) fn breakAt(&mut self, width: f32) -> Option<f32> {
        // a wrapping row moves whole lines down first
        let line: Option<f32> = self.region().line();
        let room: f32 = line.unwrap_or_else(|| self.available().w);
        // past a spacer the room is last frame's
        let yields: bool = self.region().yields();
        (!yields && width > room && room > 0.0).then_some(room)
    }

    // below moves the next item of a vertical stack
    fn written(&mut self, text: &str, style: TextStyle, slot: Slot, align: Align, below: f32) -> Response<'_, 'f> {
        let id: Id = self.makeId(("text", text));
        let single: Vec2 = self.measure(style, text);
        let cut: bool = self.region().m_single;
        let wrap: Option<f32> = self.breakAt(single.x).filter(|_| !cut);
        let desired: Vec2 = match wrap {
            Some(width) => {
                let size: f32 = style.size(&self.theme().fonts);
                self.linesSize((style.face(), size), text, width)
            }

            None if cut => Vec2::new(single.x.min(self.available().w), single.y),
            None => single,
        };
        let lead: f32 = if wrap.is_none() {
            self.region().lead()
        } else {
            0.0
        };
        let rect: Rect = self.place(Vec2::new(desired.x, desired.y.max(lead)));
        if self.region().begun() {
            self.region().advance(below);
        }

        let state: ItemState = self.interact(id, rect, Sense::hover());
        let look: Text = Text {
            m_text: text.to_string(),
            m_style: style,
            m_slot: slot,
            m_wrap: wrap,
            m_height: desired.y,
            m_align: align,
        };
        self.add(state, Look::Text(look))
    }
}

impl<'f> Ui<'f> {
    // accent text that acts on a click, underlined while pointed at, for jumps to another page or file
    pub fn link(&mut self, text: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId(("link", text));
        let measured: Vec2 = self.measure(TextStyle::Body, text);
        let lead: f32 = self.region().lead();
        let placed: Rect = self.place(Vec2::new(measured.x, measured.y.max(lead)));
        // a stretching stack widens the room but only the words take the click
        let rect: Rect = Rect::new(placed.x, placed.y, measured.x.min(placed.w), placed.h);
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        if state.m_hovered && state.m_enabled {
            self.setCursor(Cursor::Pointer);
        }
        self.add(state, Look::Link(text.to_string()))
    }

    // a line of text after a dot, wrapped lines stay under the text, for short lists in notes and help
    pub fn bullet(&mut self, text: &str) {
        let dot: f32 = self.theme().sizes.dot * 0.5;
        let line: f32 = self.measure(TextStyle::Body, text).y;
        let ink: Color = self.color(Slot::MutedText);
        self.stack(Stack::horizontal().withAlign(Align::Start), |ui| {
            let mark: Rect = ui.place(Vec2::new(dot, line));
            ui.painter().disc(mark.center(), dot * 0.5, ink);
            ui.fill().label(text);
        });
    }
}

pub(crate) fn paintLink(ui: &mut Ui<'_>, item: &Item, text: &str) {
    let skin: Style = ui.theme().style;
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let lit: f32 = super::hovered(ui, state).max(super::ring(ui, state));
    let theme: Theme = *ui.theme();
    let ink: Color =
        theme.tinted(skin.link.ink, Slot::Accent).lerp(theme.tinted(skin.link.hover, Slot::AccentHover), lit);
    let size: f32 = ui.theme().fonts.body;
    let thickness: f32 = ui.theme().sizes.border;
    let shown: String = ui.fit(Face::Sans, size, text, rect.w);
    let measured: Vec2 = ui.fonts().measure(Face::Sans, size, &shown);
    let origin: Vec2 = Vec2::new(rect.x, rect.y + ((rect.h - measured.y) * 0.5).max(0.0) - skin.touch.lift);
    ui.painter().text(origin, Face::Sans, size, &shown, ink);

    let under: f32 = origin.y + measured.y;
    ui.painter().hline(origin.x, origin.x + measured.x, under, thickness, ink.withAlpha(ink.m_a * lit));
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, text: &Text) {
    let skin: Style = ui.theme().style;
    let rect: Rect = item.m_state.m_rect;
    let size: f32 = text.m_style.size(&ui.theme().fonts);
    let color: Color = ui.color(text.m_slot);
    let origin: Vec2 = Vec2::new(rect.x, rect.y + ((rect.h - text.m_height) * 0.5).max(0.0) - skin.touch.lift);
    let face: Face = text.m_style.face();
    if text.m_align == Align::Center {
        paintCentred(ui, text, Rect::new(rect.x, origin.y, rect.w, text.m_height), color);
        return;
    }

    match text.m_wrap {
        Some(width) => ui.linesAt(origin, (face, size), &text.m_text, width, color),
        None if ui.captionTagged(rect, &text.m_text, text.m_style, 0.0, color) => {}
        None => {
            let shown: String = ui.fit(face, size, &text.m_text, rect.w);
            ui.painter().text(origin, face, size, &shown, color);
        }
    }
}

fn paintCentred(ui: &mut Ui<'_>, text: &Text, rect: Rect, color: Color) {
    let (face, size): (Face, f32) = (text.m_style.face(), text.m_style.size(&ui.theme().fonts));
    let height: f32 = ui.fonts().lineHeight(face, size);
    let written: &str = &text.m_text;
    let layout: Layout = Layout::new(written, rect.w, |run| ui.fonts().measure(face, size, run).x);
    for (row, range) in layout.ranges().enumerate() {
        let line: &str = written[range].trim_end();
        let width: f32 = ui.fonts().measure(face, size, line).x;
        let at: Vec2 = Vec2::new(rect.x + (rect.w - width) * 0.5, rect.y + height * row as f32);
        ui.painter().text(at, face, size, line, color);
    }
}
