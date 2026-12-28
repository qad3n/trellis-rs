use super::{Item, Look, Tone};
use crate::context::{Id, Ui};
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::{Sizes, Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, lerp};

impl<'f> Ui<'f> {
    // an on and off switch with its label to the right, changed when a click flips it
    pub fn toggle(&mut self, value: &mut bool, text: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId(("toggle", text));
        let theme: Theme = *self.theme();
        let label: Vec2 = self.measure(TextStyle::Body, text);
        let width: f32 = theme.sizes.switch_width + theme.spacing.sm + label.x;
        let height: f32 = theme.sizes.control.max(theme.sizes.switch_height);
        let rect: Rect = self.place(Vec2::new(width, height));
        let mut state: ItemState = self.interact(id, rect, Sense::click().focusable());
        if state.m_clicked {
            *value = !*value;
            state.m_changed = true;
        }
        self.add(state, Look::Toggle { text: text.to_string(), on: *value })
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, text: &str, on: bool) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let sizes: Sizes = theme.sizes;
    let track: Rect =
        Rect::new(rect.x, rect.y + (rect.h - sizes.switch_height) * 0.5, sizes.switch_width, sizes.switch_height);

    let travel: f32 = ui.glide(state.m_id.with(super::lights::ON), on, sizes.switch_width);
    let fills: (Color, Color, Color) = super::toward(Tone::Normal, Tone::Primary, &theme, travel);
    let fill: Color = super::fill(ui, state, fills);
    let edge: Color = super::edge(ui, state);

    let inset: f32 = theme.spacing.xs * 0.5;
    let knob: f32 = sizes.switch_height - inset * 2.0;
    let left: f32 = track.x + inset;
    let x: f32 = lerp(left, track.right() - inset - knob, travel);
    let thumb: Rect = Rect::new(x, track.y + inset, knob, knob);

    let size: f32 = theme.fonts.body;
    let left: f32 = track.right() + theme.spacing.sm;
    let shown: String = ui.fit(Face::Sans, size, text, rect.right() - left);
    let label: Vec2 = ui.fonts().measure(Face::Sans, size, &shown);
    let origin: Vec2 = Vec2::new(left, rect.center().y - label.y * 0.5);

    let radius: f32 = theme.rounding.widget;
    let painter: &mut Painter = ui.painter();
    painter.roundRect(track, radius, fill);
    painter.border(track, radius, sizes.border, edge);
    painter.roundRect(thumb, radius, theme.palette.get(Slot::Text));
    painter.text(origin, Face::Sans, size, &shown, theme.palette.get(Slot::Text));
}
