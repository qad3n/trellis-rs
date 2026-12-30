use super::{Item, Look, glyph};
use crate::context::{Id, Ui};
use crate::layout::{Align, Axis};
use crate::motion::Part;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::Face;
use crate::theme::shape::CheckMark;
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
        let mut state: ItemState = self.choice(id, text, slotSize(self.theme()));
        if state.m_clicked {
            *value = !*value;
            state.m_changed = true;
        }
        self.add(state, Look::Check { text: text.to_string(), on: *value, mark: Choice::Check })
    }

    // one of a set of choices, picking it sets the value to this option
    pub fn radio<T: PartialEq + Copy>(&mut self, value: &mut T, option: T, text: &str) -> Response<'_, 'f> {
        let id: Id = self.makeId(("radio", text));
        let mut state: ItemState = self.choice(id, text, Vec2::splat(self.theme().sizes.check));
        if state.m_clicked && *value != option {
            *value = option;
            state.m_changed = true;
        }
        self.add(state, Look::Check { text: text.to_string(), on: *value == option, mark: Choice::Radio })
    }

    pub(super) fn choice(&mut self, id: Id, text: &str, slot: Vec2) -> ItemState {
        let skin: Style = self.theme().style;
        let theme: Theme = *self.theme();
        let line: Option<f32> = self.region().line();
        let left: f32 = slot.x + skin.check.room(theme.spacing.sm);
        let next: Rect = self.available();
        let room: f32 = line.unwrap_or_else(|| self.outdented(next).w) - left;
        let single: Vec2 = self.measure(skin.check.text, text);
        let wraps: bool = !self.region().yields() && single.x + layout::SLACK > room && room > 0.0;
        let label: Vec2 = if wraps {
            let (face, size): (Face, f32) = (skin.check.text.face(), skin.check.text.size(&theme.fonts));
            Vec2::new(room, self.linesSize((face, size), text, room).y)
        } else {
            Vec2::new(single.x + layout::SLACK, 0.0)
        };
        let height: f32 = slot.y.max(label.y) + skin.check.edge * 2.0;
        let rect: Rect = self.placeOut(Vec2::new(left + label.x, height));
        if self.region().axis() == Axis::Vertical {
            self.region().advance(skin.check.below);
        }

        self.interact(id, rect, Sense::click().focusable())
    }
}

// the slot every check box and switch takes beside its label
pub(crate) fn slotSize(theme: &Theme) -> Vec2 {
    match theme.style.check.mark {
        CheckMark::Fill | CheckMark::Tick => Vec2::splat(theme.sizes.check),
        CheckMark::Switch => Vec2::new(theme.sizes.switch_width, theme.sizes.switch_height),
    }
}

// a check box in any slot, a square one never holds a switch
pub(crate) fn mark(ui: &mut Ui<'_>, id: Id, slot: Rect, on: bool, hovered: bool) {
    let theme: Theme = *ui.theme();
    let lit: f32 = ui.toggled(id.with(super::lights::ON), on);
    let body: Paint = body(ui, id, lit, hovered);
    let ink: Color = body.ink(theme.onAccent());
    let painter: &mut Painter = ui.painter();
    if theme.style.check.mark == CheckMark::Switch && slot.w > slot.h {
        painter.blended(slot, slot.h * 0.5, theme.sizes.border, [body.m_fill, body.m_foot], body.m_border);

        let radius: f32 = slot.h * 0.5 - theme.style.check.knob;
        let travel: f32 = slot.w - slot.h;
        let center: Vec2 = Vec2::new(slot.x + slot.h * 0.5 + travel * lit, slot.center().y);
        painter.disc(center, radius.max(0.0), theme.palette.get(Slot::MutedText).lerp(ink, lit));
        return;
    }

    super::body(painter, &theme, slot, &body);
    if theme.style.check.mark == CheckMark::Tick {
        glyph::tick(painter, slot, theme.sizes.border * theme.style.glyph.stroke, ink.faded(lit));
    }
}

fn body(ui: &mut Ui<'_>, id: Id, lit: f32, hovered: bool) -> Paint {
    let theme: Theme = *ui.theme();
    let hover: f32 = ui.lightOf(Part::Hover, id.with(super::lights::HOVER), hovered);
    let off: Paint = theme.chrome(Control::CheckOff).paint(hover, false);
    off.lerp(theme.chrome(Control::CheckOn).paint(hover, false), lit)
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, text: &str, on: bool, mark: Choice) {
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let (face, size): (Face, f32) = (skin.check.text.face(), skin.check.text.size(&theme.fonts));
    let slot: Vec2 = match mark {
        Choice::Check => slotSize(&theme),
        Choice::Radio => Vec2::splat(theme.sizes.check),
    };
    let left: f32 = rect.x + slot.x + skin.check.room(theme.spacing.sm);
    let room: f32 = rect.right() - left;
    let tall: bool = rect.h > slot.y + skin.check.edge * 2.0;
    let wraps: bool = tall && ui.fonts().measure(face, size, text).x > room;
    let row: Rect = if wraps {
        Rect::new(rect.x, rect.y, rect.w, slot.y + skin.check.edge * 2.0)
    } else {
        rect
    };
    let square: Rect = ui.painter().fixed(Rect::new(rect.x, row.y + (row.h - slot.y) * 0.5, slot.x, slot.y));
    let over: bool = state.m_hovered && state.m_enabled;
    match mark {
        Choice::Check => self::mark(ui, state.m_id, square, on, over),

        Choice::Radio => {
            let lit: f32 = ui.toggled(state.m_id.with(super::lights::ON), on);
            let body: Paint = body(ui, state.m_id, lit, over);
            let painter: &mut Painter = ui.painter();
            if body.m_fill == body.m_foot {
                painter.disc(square.center(), square.w * 0.5, body.m_fill);
            } else {
                painter.roundGradient(square, square.w * 0.5, [body.m_fill, body.m_fill, body.m_foot, body.m_foot]);
            }
            painter.ring(square.center(), square.w * 0.5, theme.sizes.border, body.m_border);
        }
    }

    let ink: Color = theme.palette.get(if over { Slot::HoverText } else { Slot::Text });
    if wraps {
        let at: Vec2 = Vec2::new(left, rect.y + skin.check.edge - skin.touch.lift - skin.check.lift);
        ui.linesAt(at, (face, size), text, room, ink);
    } else {
        ui.caption(Rect::new(left, rect.y - skin.check.lift, room, rect.h), text, skin.check.text, Align::Start, ink);
    }

    let lit: f32 = super::ring(ui, state);
    let accent: Color = theme.palette.get(Slot::Accent).faded(lit);
    let ringed: Rect = square.inset(-theme.sizes.bar);
    let round: bool = mark == Choice::Radio || slot.x > slot.y;
    let radius: f32 = if round { ringed.h * 0.5 } else { 0.0 };
    ui.painter().border(ringed, radius, theme.sizes.border, accent);
}
