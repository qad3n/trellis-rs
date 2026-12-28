use super::{Item, Look, Tone, glyph};
use crate::context::{Id, Ui};
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::{Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// the box a choice draws, a square check or a round radio
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    Check,
    Radio,
}

impl<'f> Ui<'f> {
    // a box that ticks on click with its label to the right
    pub fn checkbox(&mut self, value: &mut bool, text: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId(("checkbox", text));
        let mut state: ItemState = self.choice(id, text);
        if state.m_clicked {
            *value = !*value;
            state.m_changed = true;
        }
        self.add(state, Look::Check { text: text.to_string(), on: *value, mark: Choice::Check })
    }

    // one of a set of choices, picking it sets the value to this option
    pub fn radio<T: PartialEq + Copy>(&mut self, value: &mut T, option: T, text: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId(("radio", text));
        let mut state: ItemState = self.choice(id, text);
        if state.m_clicked && *value != option {
            *value = option;
            state.m_changed = true;
        }
        self.add(state, Look::Check { text: text.to_string(), on: *value == option, mark: Choice::Radio })
    }

    fn choice(&mut self, id: Id, text: &str) -> ItemState {
        let theme: Theme = *self.theme();
        let label: Vec2 = self.measure(TextStyle::Body, text);
        let width: f32 = theme.sizes.check + theme.spacing.sm + label.x;
        let rect: Rect = self.place(Vec2::new(width, theme.sizes.control));
        self.interact(id, rect, Sense::click().focusable())
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, text: &str, on: bool, mark: Choice) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let side: f32 = theme.sizes.check;
    let square: Rect = glyph::slot(rect, rect.x, side);
    let lit: f32 = ui.light(state.m_id.with(super::lights::ON), on);
    let fill: Color = super::fill(ui, state, super::toward(Tone::Normal, Tone::Primary, &theme, lit));
    let edge: Color = super::edge(ui, state);
    let size: f32 = theme.fonts.body;
    let left: f32 = square.right() + theme.spacing.sm;
    let shown: String = ui.fit(Face::Sans, size, text, rect.right() - left);
    let label: Vec2 = ui.fonts().measure(Face::Sans, size, &shown);
    let origin: Vec2 = Vec2::new(left, rect.center().y - label.y * 0.5);
    let ink: Color = theme.palette.get(Slot::Text);
    let stroke: f32 = theme.sizes.border * 2.0;

    let painter: &mut Painter = ui.painter();
    match mark {
        Choice::Check => {
            super::frame(painter, &theme, square, fill, edge);

            if lit > 0.0 {
                glyph::tick(painter, square, stroke, ink.withAlpha(ink.m_a * lit));
            }
        }

        Choice::Radio => {
            let radius: f32 = side * 0.5;
            painter.disc(square.center(), radius, fill);
            painter.ring(square.center(), radius, theme.sizes.border, edge);
            if lit > 0.0 {
                let pip: f32 = 0.4;
                painter.disc(square.center(), radius * pip * lit, ink);
            }
        }
    }
    painter.text(origin, Face::Sans, size, &shown, ink);
}
