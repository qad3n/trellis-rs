use super::{Item, Look, glyph};
use crate::context::{Id, Ui};
use crate::layout::{Align, Axis};
use crate::motion::Part;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::{Control, Paint, Slot, Style, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod layout {
    pub const SLACK: f32 = 1.0;
}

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
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let line: Option<f32> = self.region().line();
        let left: f32 = theme.sizes.check + theme.spacing.sm;
        let room: f32 = line.unwrap_or_else(|| self.available().w) - left;
        let single: Vec2 = self.measure(TextStyle::Strong, text);
        let wraps: bool = !self.region().yields() && single.x + layout::SLACK > room && room > 0.0;
        let label: Vec2 = if wraps {
            let (face, size): (Face, f32) = (TextStyle::Strong.face(), TextStyle::Strong.size(&theme.fonts));
            Vec2::new(room, self.fonts().measureWrapped(face, size, text, room).y)
        } else {
            Vec2::new(single.x + layout::SLACK, 0.0)
        };
        let height: f32 = theme.sizes.check.max(label.y) + skin.check.edge * 2.0;
        let rect: Rect = self.place(Vec2::new(left + label.x, height));
        if self.region().axis() == Axis::Vertical {
            self.region().advance(skin.check.below);
        }

        self.interact(id, rect, Sense::click().focusable())
    }
}

// the fill and edge of a box as its lights have them
pub(crate) fn body(ui: &mut Ui<'_>, id: Id, on: bool, hovered: bool) -> Paint {
    let theme: Theme = *ui.theme();
    let lit: f32 = ui.toggled(id.with(super::lights::ON), on);
    let hover: f32 = ui.lightOf(Part::Hover, id.with(super::lights::HOVER), hovered);
    let off: Paint = theme.chrome(Control::CheckOff).paint(hover, false);
    off.lerp(theme.chrome(Control::CheckOn).paint(hover, false), lit)
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, text: &str, on: bool, mark: Choice) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let (face, size): (Face, f32) = (TextStyle::Strong.face(), TextStyle::Strong.size(&theme.fonts));
    let left: f32 = rect.x + theme.sizes.check + theme.spacing.sm;
    let room: f32 = rect.right() - left;
    let tall: bool = rect.h > theme.sizes.check + skin.check.edge * 2.0;
    let wraps: bool = tall && ui.fonts().measure(face, size, text).x > room;
    let row: Rect = if wraps {
        Rect::new(rect.x, rect.y, rect.w, theme.sizes.check + skin.check.edge * 2.0)
    } else {
        rect
    };
    let square: Rect = glyph::slot(row, rect.x, theme.sizes.check);
    let body: Paint = body(ui, state.m_id, on, state.m_hovered && state.m_enabled);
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
    if wraps {
        let at: Vec2 = Vec2::new(left, rect.y + skin.check.edge - skin.touch.lift);
        ui.painter().textWrapped(at, face, size, room, text, ink);
    } else {
        ui.caption(Rect::new(left, rect.y, room, rect.h), text, TextStyle::Strong, Align::Start, ink);
    }

    let lit: f32 = super::ring(ui, state);
    let accent: Color = theme.palette.get(Slot::Accent).faded(lit);
    ui.painter().border(square.inset(-theme.sizes.bar), 0.0, theme.sizes.border, accent);
}
