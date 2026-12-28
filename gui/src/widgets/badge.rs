use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::{Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, timeWave};

// seconds one pulse of a running badge's dot takes
const PULSE: f64 = 1.2;
// the dimmest a running dot breathes down to
const PULSE_LOW: f32 = 0.5;

// the state a badge reports, which sets its dot colour
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    Neutral,
    Running,
    Ok,
    Warning,
    Error,
}

impl Status {
    fn slot(self) -> Slot {
        match self {
            Self::Neutral => Slot::MutedText,
            Self::Running => Slot::Accent,
            Self::Ok => Slot::Positive,
            Self::Warning => Slot::Warning,
            Self::Error => Slot::Danger,
        }
    }
}

impl<'f> Ui<'f> {
    // a small pill with a coloured status dot and a short text, running pulses
    pub fn badge(&mut self, text: &str, status: Status) -> Response<'_, 'f> { self.pill(text, status, Sense::hover()) }

    // a badge that takes clicks and lights under the pointer, for a status that opens its panel
    pub fn badgeButton(&mut self, text: &str, status: Status) -> Response<'_, 'f> {
        self.pill(text, status, Sense::click().focusable())
    }

    fn pill(&mut self, text: &str, status: Status, sense: Sense) -> Response<'_, 'f> {
        let id: Id = self.makeId(("badge", text));
        let theme: Theme = *self.theme();
        let label: Vec2 = self.measure(TextStyle::Small, text);
        let gaps: f32 = 3.0;
        let width: f32 = theme.spacing.sm * gaps + theme.sizes.dot + label.x;
        let rect: Rect = self.place(Vec2::new(width, label.y + theme.spacing.xs * 2.0));
        let state: ItemState = self.interact(id, rect, sense);
        if status == Status::Running {
            self.animate();
        }
        self.add(state, Look::Badge { text: text.to_string(), status, press: sense.m_click })
    }
}

// a running dot breathes between dim and full
fn pulse(time: f64) -> f32 { 1.0 - timeWave(time, PULSE) * (1.0 - PULSE_LOW) }

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, text: &str, status: Status, press: bool) {
    let theme: Theme = *ui.theme();
    let rect: Rect = item.m_state.m_rect;
    let gap: f32 = theme.spacing.sm;
    let dot: f32 = theme.sizes.dot;
    let size: f32 = theme.fonts.small;
    let left: f32 = rect.x + gap * 2.0 + dot;
    let shown: String = ui.fit(Face::Sans, size, text, rect.right() - gap - left);
    let label: Vec2 = ui.fonts().measure(Face::Sans, size, &shown);
    let (before, share): (Status, f32) = ui.changed(item.m_state.m_id.with(super::lights::ON), status);
    let alpha: f32 = if status == Status::Running {
        pulse(ui.time())
    } else {
        1.0
    };
    let color: Color = theme.palette.get(before.slot()).lerp(theme.palette.get(status.slot()), share);
    let center: Vec2 = Vec2::new(rect.x + gap + dot * 0.5, rect.center().y);
    let rest: Color = theme.palette.get(Slot::Container);
    let (fill, edge): (Color, Color) = if press {
        let fills: (Color, Color, Color) =
            (rest, theme.palette.get(Slot::WidgetHover), theme.palette.get(Slot::WidgetPressed));
        (super::fill(ui, &item.m_state, fills), super::edge(ui, &item.m_state))
    } else {
        (rest, theme.palette.get(Slot::Border))
    };

    let painter: &mut Painter = ui.painter();
    painter.roundRect(rect, rect.h * 0.5, fill);
    painter.border(rect, rect.h * 0.5, theme.sizes.border, edge);
    painter.disc(center, dot * 0.5, color.withAlpha(color.m_a * alpha));

    let origin: Vec2 = Vec2::new(left, rect.center().y - label.y * 0.5);
    painter.text(origin, Face::Sans, size, &shown, theme.palette.get(Slot::Text));
}
