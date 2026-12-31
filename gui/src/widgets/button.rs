use super::image::{Fit, fitRect};
use super::{Item, Look, Tone, glyph};
use crate::context::{Id, Ui};
use crate::layout::{Align, Axis};
use crate::paint::Painter;
use crate::pictures::Source;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Paint, Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};
use trellis_render::Sprite;

impl<'f> Ui<'f> {
    // a push button sized to its text, chain primary or danger for the main or a destructive action
    pub fn button(&mut self, text: &str) -> Response<'_, 'f> { self.press(text, None) }

    // a push button with a picture before its text, empty text makes a square button that needs a tip
    pub fn iconButton(&mut self, source: impl Into<Source>, text: &str) -> Response<'_, 'f> {
        let icon: Option<Sprite> = self.sprite(source);
        self.press(text, icon)
    }

    fn press(&mut self, text: &str, icon: Option<Sprite>) -> Response<'_, 'f> {
        let id: Id = self.makeId(("button", text));
        let theme: Theme = *self.theme();
        let width: f32 = buttonWidth(self, text, icon.is_some());
        let rect: Rect = self.short(|ui| ui.place(Vec2::new(width, theme.sizes.control)));
        // a button sits a little further from the next row
        if self.region().axis() == Axis::Vertical {
            self.region().advance(theme.spacing.sm - theme.spacing.snug);
        }

        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        self.add(state, Look::Button { text: text.to_string(), icon })
    }
}

pub(crate) fn buttonWidth(ui: &mut Ui<'_>, text: &str, icon: bool) -> f32 {
    let theme: Theme = *ui.theme();
    content(ui, text, icon) + inset(&theme, text) * 2.0
}

// room between the edge and the content, a lone icon sits square in the button
fn inset(theme: &Theme, text: &str) -> f32 {
    if text.is_empty() {
        return ((theme.sizes.control - theme.sizes.icon) * 0.5).max(0.0);
    }

    theme.spacing.md
}

// the width of the icon, the gap after it and the text
fn content(ui: &mut Ui<'_>, text: &str, icon: bool) -> f32 {
    let theme: Theme = *ui.theme();
    let written: f32 = if text.is_empty() {
        0.0
    } else {
        ui.measure(TextStyle::Strong, text).x
    };
    if !icon {
        return written;
    }

    let gap: f32 = if text.is_empty() {
        0.0
    } else {
        theme.spacing.sm
    };
    theme.sizes.icon + gap + written
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, text: &str, icon: Option<&Sprite>) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let held: bool = super::held(state);
    // disabled solid box drops tone colour
    let tone: Tone = if skin.button.solid && !state.m_enabled {
        Tone::Normal
    } else {
        item.m_tone
    };
    let body: Paint = super::chrome(ui, state, tone.control());
    let (style, ink): (TextStyle, Color) = match tone {
        Tone::Normal => (theme.style.button.text, theme.palette.get(Slot::Text)),
        Tone::Primary => (TextStyle::Strong, theme.onAccent()),
        Tone::Danger => (TextStyle::Strong, theme.inkOn(theme.palette.get(Slot::Danger))),
    };

    let ink: Color = body.ink(ink);

    let painter: &mut Painter = ui.painter();
    if skin.button.solid {
        painter.undimmed(|painter| super::body(painter, &theme, rect, &body));
    } else {
        super::body(painter, &theme, rect, &body);
    }

    // held text moves down a pixel
    let shift: f32 = super::sink(held, &skin) - skin.button.lift;
    let label: Rect = Rect::new(rect.x, rect.y + shift, rect.w, rect.h);
    match icon {
        Some(sprite) => paintIcon(ui, label, text, sprite, style, ink),
        None => {
            // short names on narrow buttons keep every letter
            let slack: f32 = (label.w - ui.measure(style, text).x) * 0.5;
            let side: f32 = theme.spacing.sm.min(slack.max(theme.sizes.border));
            let room: Rect = Rect::new(label.x + side, label.y, label.w - side * 2.0, label.h);
            ui.captionEdged(room, text, style, Align::Center, ink, skin.button.relief);
        }
    }

    super::pressTint(ui, rect, state.m_id, held);

    match tone {
        Tone::Normal => super::focusRing(ui, state),
        Tone::Primary | Tone::Danger => super::outerRing(ui, state),
    }
}

// icon and text centre together
fn paintIcon(ui: &mut Ui<'_>, rect: Rect, text: &str, sprite: &Sprite, style: TextStyle, ink: Color) {
    let theme: Theme = *ui.theme();
    let side: f32 = theme.sizes.icon;
    let gap: f32 = if text.is_empty() {
        0.0
    } else {
        theme.spacing.sm
    };
    let written: f32 = if text.is_empty() {
        0.0
    } else {
        ui.measure(style, text).x
    };
    let left: f32 = (rect.center().x - (side + gap + written) * 0.5).max(rect.x);
    let slot: Rect = glyph::slot(rect, left, side);
    ui.painter().sprite(sprite, fitRect(sprite.m_size, slot, Fit::Pixel), Color::WHITE);

    let start: f32 = left + side + gap;
    let room: Rect = Rect::new(start, rect.y, (rect.right() - start).max(0.0), rect.h);
    ui.captionEdged(room, text, style, Align::Start, ink, theme.style.button.relief);
}
