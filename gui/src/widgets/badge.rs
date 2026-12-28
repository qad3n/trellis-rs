use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::layout::Align;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Slot, Style, Theme};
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
    // a small chip in its status colour, running pulses
    pub fn badge(&mut self, text: &str, status: Status) -> Response<'_, 'f> { self.pill(text, status, Sense::hover()) }

    // a badge that takes clicks and lights under the pointer, for a status that opens its panel
    pub fn badgeButton(&mut self, text: &str, status: Status) -> Response<'_, 'f> {
        self.pill(text, status, Sense::click().focusable())
    }

    fn pill(&mut self, text: &str, status: Status, sense: Sense) -> Response<'_, 'f> {
        let skin: Style = self.theme().style;
        let id: Id = self.makeId(("badge", text));
        let label: Vec2 = self.measure(TextStyle::SmallStrong, text);
        let rect: Rect = self.place(Vec2::new(label.x + skin.chip.pad, skin.chip.height));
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
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let rect: Rect = item.m_state.m_rect;
    let (before, share): (Status, f32) = ui.changed(item.m_state.m_id.with(super::lights::ON), status);
    let color: Color = theme.palette.get(before.slot()).lerp(theme.palette.get(status.slot()), share);
    let hover: f32 = if press {
        super::hovered(ui, &item.m_state)
    } else {
        0.0
    };
    let lifted: Color = color.lerp(theme.palette.get(Slot::Text), skin.chip.lift * hover);
    let alpha: f32 = if status == Status::Running {
        pulse(ui.time())
    } else {
        1.0
    };
    let edge: Color = Color::BLACK.withAlpha(skin.chip.border);
    super::frame(ui.painter(), &theme, rect, lifted.scaled(skin.chip.shade).faded(alpha), edge);

    ui.caption(rect, text, TextStyle::SmallStrong, Align::Center, theme.palette.get(Slot::Text));
}
