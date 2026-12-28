use super::image::{Fit, fitRect};
use super::{Item, Look, glyph};
use crate::context::{Id, Ui};
use crate::paint::Painter;
use crate::pictures::Source;
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::{Slot, Theme};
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
        let width: f32 = content(self, text, icon.is_some()) + inset(&theme, text) * 2.0;
        let rect: Rect = self.place(Vec2::new(width, theme.sizes.control));
        let state: ItemState = self.interact(id, rect, Sense::click().focusable());
        self.add(state, Look::Button { text: text.to_string(), icon })
    }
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
        ui.measure(TextStyle::Body, text).x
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
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let fill: Color = super::fill(ui, state, item.m_tone.fills(&theme));
    let edge: Color = super::edge(ui, state);
    let radius: f32 = theme.rounding.widget;

    let size: f32 = theme.fonts.body;
    let side: f32 = if icon.is_some() {
        theme.sizes.icon
    } else {
        0.0
    };
    let gap: f32 = if icon.is_some() && !text.is_empty() {
        theme.spacing.sm
    } else {
        0.0
    };
    let room: f32 = (rect.w - inset(&theme, text) * 2.0 - side - gap).max(0.0);
    let shown: String = ui.fit(Face::Sans, size, text, room);
    let measured: Vec2 = ui.fonts().measure(Face::Sans, size, &shown);
    // icon and text centre together so a narrowed button keeps them as one group
    let left: f32 = rect.center().x - (side + gap + measured.x) * 0.5;

    let painter: &mut Painter = ui.painter();
    painter.roundRect(rect, radius, fill);
    painter.border(rect, radius, theme.sizes.border, edge);
    if let Some(sprite) = icon {
        let slot: Rect = glyph::slot(rect, left, side);
        painter.sprite(sprite, fitRect(sprite.m_size, slot, Fit::Pixel), Color::WHITE);
    }

    let origin: Vec2 = Vec2::new(left + side + gap, rect.center().y - measured.y * 0.5);
    painter.text(origin, Face::Sans, size, &shown, theme.palette.get(Slot::Text));
}
