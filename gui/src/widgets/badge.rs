use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::layout::Align;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::style::ChipStyle;
use crate::theme::{Slot, Style, Theme, stepped};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, timeWave};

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
        let wide: f32 = label.x + skin.chip.pad;
        let placed: Rect = self.place(Vec2::new(wide, skin.chip.height));
        // a stretching stack never widens the chip
        let rect: Rect = Rect::new(placed.x, placed.y, wide.min(placed.w), placed.h);
        let state: ItemState = self.interact(id, rect, sense);
        let pulses: bool = status == Status::Running && self.m_gui.prefs().m_on;
        let clip: Rect = self.m_gui.m_painter.clip().unwrap_or(rect).intersection(&rect);
        if pulses && clip.w > 0.0 && clip.h > 0.0 {
            self.animate();
        }
        self.add(state, Look::Badge { text: text.to_string(), status, press: sense.m_click })
    }
}

// a running dot breathes between dim and full
fn pulse(time: f64, chip: &ChipStyle) -> f32 { 1.0 - timeWave(time, f64::from(chip.pulse)) * (1.0 - chip.pulse_low) }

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
    let alpha: f32 = if status == Status::Running && ui.m_gui.prefs().m_on {
        pulse(ui.time(), &skin.chip)
    } else {
        1.0
    };
    let edge: Color = theme.palette.get(Slot::Veil).withAlpha(skin.chip.border);
    let fill: Color = lifted.scaled(skin.chip.shade);
    let blend: [Color; 2] = [fill, stepped(fill, -skin.chip.bevel)].map(|shade| shade.faded(alpha));
    let painter: &mut Painter = ui.painter();
    painter.blended(rect, theme.rounding.widget, theme.sizes.border, blend, edge);
    if let Some(line) = skin.chip.inner {
        super::innerLine(painter, &theme, rect, theme.rounding.widget, line.color(&theme.palette));
    }

    ui.caption(rect, text, TextStyle::SmallStrong, Align::Center, theme.clearInk(fill));

    super::outerRing(ui, &item.m_state);
}
