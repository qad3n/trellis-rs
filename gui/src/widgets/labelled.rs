use super::field::{Field, FieldState, Spec};
use super::number::Number;
use super::rows::LABEL;
use super::unit::{Gauge, Unit};
use super::{Item, Look, slider};
use crate::context::{Id, Ui};
use crate::input::Key;
use crate::layout::Align;
use crate::response::{ItemState, Response, Sense};
use crate::text::{CharFilter, EditResult};
use crate::theme::Slot;
use layout::{reset, row};
use std::ops::RangeInclusive;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

mod layout {
    use crate::text::TextStyle;

    pub mod row {
        use super::TextStyle;

        pub const NAME: TextStyle = TextStyle::Strong;
        pub const VALUE: TextStyle = TextStyle::Body;
        pub const LABEL: f32 = 20.0;
        pub const GAP: f32 = 2.0;
        pub const TRACK: f32 = 20.0;
        pub const EDIT: f32 = 22.0;
        pub const EDIT_GAP: f32 = 10.0;
    }

    pub mod reset {
        pub const HEIGHT: f32 = 24.0;
        pub const WIDTH: f32 = 58.0;
        pub const GAP: f32 = 6.0;
    }
}

const RESET: &str = "Reset";

// the text of a slider being typed into
#[derive(Clone, Debug, Default)]
struct Typing {
    m_open: bool,
    m_text: String,
}

// the last value a slider had inside its range
#[derive(Clone, Copy, Debug, Default)]
struct Safe(Option<f64>);

// what a queued slider row track paints
#[derive(Clone, Debug)]
pub(crate) struct Track {
    m_ratio: f32,
    pub(crate) m_text: String,
}

impl<'f> Ui<'f> {
    // a value named above a full width track, double click the name to type any value
    pub fn sliderRow<T: Number>(
        &mut self,
        label: &str,
        value: &mut T,
        range: RangeInclusive<T>,
        unit: Unit<'_>,
    ) -> Response<'_, 'f> {
        self.gaugeRow(label, value, Gauge::new(&range, None, unit))
    }

    // the same moving by the given step
    pub fn sliderStep<T: Number>(
        &mut self,
        label: &str,
        value: &mut T,
        range: RangeInclusive<T>,
        step: T,
        unit: Unit<'_>,
    ) -> Response<'_, 'f> {
        self.gaugeRow(label, value, Gauge::new(&range, Some(step), unit))
    }

    fn gaugeRow<T: Number>(&mut self, label: &str, value: &mut T, gauge: Gauge<'_>) -> Response<'_, 'f> {
        let id: Id = self.makeId(("slider row", label));
        if self.state::<Typing>(id).m_open {
            return self.typeRow(id, label, value, gauge);
        }

        let current: f64 = value.toF64();
        let outside: bool = gauge.outside(current);
        let head: f32 = if outside { reset::HEIGHT } else { row::LABEL };
        let width: f32 = self.available().w;
        let whole: Rect = self.place(Vec2::new(width, head + row::GAP + row::TRACK));
        let mut host: ItemState = self.interact(id.with("row"), whole, Sense::hover());
        let track: Rect = Rect::new(whole.x, whole.bottom() - row::TRACK, whole.w, row::TRACK);

        self.enabled(host.m_enabled);

        let state: ItemState = self.interact(id, track, Sense::drag().focusable());
        let mut next: f64 = self.gaugeDrag(&state, gauge, current);
        let cut: f32 = if outside {
            reset::WIDTH + reset::GAP
        } else {
            0.0
        };
        let caption: Rect = Rect::new(whole.x, whole.y, whole.w - cut, head);

        host.m_hovered |= state.m_pressed;

        self.gaugeLabel(&host, caption, label, &gauge.text(next));

        let name: ItemState = self.interact(id.with("name"), caption, Sense::click());
        if name.m_doubleClicked {
            self.startTyping(id, value);
        }

        if outside {
            let rect: Rect = Rect::new(whole.right() - reset::WIDTH, whole.y, reset::WIDTH, head);
            let safe: f64 = self.kept::<Safe>(id).0.unwrap_or(current);
            if self.pressAt(id.with("reset"), rect, RESET).clicked() {
                next = gauge.clamp(safe);
            }
        } else {
            self.kept::<Safe>(id).0 = Some(current);
        }

        let look: Look = Look::Track(Track { m_ratio: gauge.ratio(next), m_text: gauge.text(next) });
        let state: ItemState = settle(state, value, next, gauge);
        self.addRow(host, state, look, label)
    }

    // where the pointer or the arrow keys moved the value this frame
    fn gaugeDrag(&mut self, state: &ItemState, gauge: Gauge<'_>, current: f64) -> f64 {
        if let Some(pointer) = self.events().pointer().filter(|_| state.m_pressed) {
            return gauge.at(slider::ratioAt(state.m_rect, self.theme().sizes.thumb, pointer.x));
        }

        if !state.m_focused {
            return current;
        }

        let steps: f64 = self.keySteps(Key::Right, Key::Left);
        if steps == 0.0 {
            current
        } else {
            gauge.snap(current + steps * gauge.m_step)
        }
    }

    // the name in bold then the value in grey
    fn gaugeLabel(&mut self, host: &ItemState, rect: Rect, label: &str, value: &str) {
        let name: String = format!("{label}: ");
        self.rowLabel(host, rect, &name);

        let muted: Color = self.color(Slot::MutedText);
        let left: f32 = rect.x + self.measure(row::NAME, &name).x;
        let room: Rect = Rect::new(left, rect.y, rect.right() - left, rect.h);
        self.dimmed(host, |ui| ui.caption(room, value, row::VALUE, Align::Start, muted));
    }

    fn startTyping<T: Number>(&mut self, id: Id, value: &T) {
        // a single reads with its own digits
        let text: String = (value.toF64() as f32).to_string();
        let field: Id = id.with("edit");
        self.state::<FieldState>(field).m_edit.selectAll(&text);

        *self.state::<Typing>(id) = Typing { m_open: true, m_text: text };

        self.setFocus(Some(field));

        self.repaint();
    }

    // enter or a click away keeps the typed value and escape drops it
    fn typeRow<T: Number>(&mut self, id: Id, label: &str, value: &mut T, gauge: Gauge<'_>) -> Response<'_, 'f> {
        let width: f32 = self.available().w;
        let whole: Rect = self.place(Vec2::new(width, row::EDIT));

        self.trail(row::EDIT_GAP);

        let host: ItemState = self.interact(id.with("row"), whole, Sense::hover());
        let ink: Color = self.color(Slot::Text);
        let name: Rect = Rect::new(whole.x, whole.y, LABEL, whole.h);
        self.dimmed(&host, |ui| ui.caption(name, &format!("{label}:"), row::NAME, Align::Start, ink));

        self.enabled(host.m_enabled);

        let spec: Spec = Spec::line(CharFilter::Any);
        let rect: Rect = Rect::new(name.right(), whole.y, whole.w - LABEL, whole.h);
        let mut text: String = std::mem::take(&mut self.state::<Typing>(id).m_text);
        let (state, result): (ItemState, EditResult) = self.typed(id.with("edit"), rect, &mut text, spec);
        let current: f64 = value.toF64();
        let commit: bool = result.m_submitted || (!state.m_focused && !result.m_cancelled);
        let next: f64 = if commit {
            gauge.parse(&text).unwrap_or(current)
        } else {
            current
        };
        if commit || result.m_cancelled {
            if state.m_focused {
                self.setFocus(None);
            }
            self.repaint();
        } else {
            self.state::<Typing>(id).m_text = text.clone();
        }
        self.state::<Typing>(id).m_open = !(commit || result.m_cancelled);

        let look: Look = Look::Field(Field::new(&text, "", spec));
        let state: ItemState = settle(ItemState { m_changed: false, ..state }, value, next, gauge);
        self.addRow(host, state, look, label)
    }
}

// writes the value back and flags a change and a value out of range
fn settle<T: Number>(state: ItemState, value: &mut T, next: f64, gauge: Gauge<'_>) -> ItemState {
    let changed: bool = next != value.toF64();
    if changed {
        *value = T::fromF64(next);
    }
    ItemState { m_changed: changed, m_outside: gauge.outside(value.toF64()), ..state }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, track: &Track) {
    slider::paintTrack(ui, &item.m_state, item.m_state.m_rect, track.m_ratio);
}
