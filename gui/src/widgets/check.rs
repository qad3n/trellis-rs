use super::{Item, Look, glyph};
use crate::context::{Id, Ui};
use crate::layout::Align;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Control, Paint, Slot, Theme};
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

    pub(super) fn choice(&mut self, id: Id, text: &str) -> ItemState {
        let theme: Theme = *self.theme();
        let label: Vec2 = self.measure(TextStyle::Strong, text);
        let width: f32 = theme.sizes.check + theme.spacing.sm + label.x + 1.0;
        let rect: Rect = self.place(Vec2::new(width, theme.sizes.entry));
        self.interact(id, rect, Sense::click().focusable())
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, text: &str, on: bool, mark: Choice) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let square: Rect = glyph::slot(rect, rect.x, theme.sizes.check);
    let lit: f32 = ui.light(state.m_id.with(super::lights::ON), on);
    let hover: f32 = super::hovered(ui, state);
    let off: Paint = theme.chrome(Control::CheckOff).paint(hover, false);
    let body: Paint = off.lerp(theme.chrome(Control::CheckOn).paint(hover, false), lit);
    let painter: &mut Painter = ui.painter();
    match mark {
        Choice::Check => super::frame(painter, &theme, square, body.m_fill, body.m_border),

        Choice::Radio => {
            painter.disc(square.center(), square.w * 0.5, body.m_fill);
            painter.ring(square.center(), square.w * 0.5, theme.sizes.border, body.m_border);
        }
    }

    let over: bool = state.m_hovered && state.m_enabled;
    let ink: Color = theme.palette.get(if over { Slot::HoverText } else { Slot::Text });
    let left: f32 = square.right() + theme.spacing.sm;
    let label: Rect = Rect::new(left, rect.y, rect.right() - left, rect.h);
    ui.caption(label, text, TextStyle::Strong, Align::Start, ink);

    let lit: f32 = super::ring(ui, state);
    let accent: Color = theme.palette.get(Slot::Accent).faded(lit);
    ui.painter().border(square.inset(-theme.sizes.bar), 0.0, theme.sizes.border, accent);
}
