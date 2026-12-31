use super::field::{self, Field, FieldState, Spec};
use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::host::Cursor;
use crate::input::{Key, Shortcut};
use crate::layout::Align;
use crate::response::{ItemState, Response, Sense};
use crate::text::{CharFilter, EditResult, TextStyle};
use crate::theme::{Control, Paint, Slot, Theme};
use std::ops::RangeInclusive;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// most decimals a value shows when its step does not say
const MAX_DECIMALS: usize = 6;
const LOOSE_DECIMALS: usize = 3;
const TEN: f64 = 10.0;
// how near a scaled step must sit to a whole number to count as one
const WHOLE_SLACK: f64 = 1e-4;

// a value a number field or slider can edit
pub trait Number: Copy + PartialOrd {
    const DECIMAL: bool;

    fn toF64(self) -> f64;

    fn fromF64(value: f64) -> Self;

    // the shortest text that reads back as the value
    fn text(self) -> String { self.toF64().to_string() }
}

// float to integer casts saturate so out of range values land on the type's bounds
macro_rules! integers {
    ($($kind:ty),*) => {
        $(impl Number for $kind {
            const DECIMAL: bool = false;

            fn toF64(self) -> f64 { self as f64 }

            fn fromF64(value: f64) -> Self { value.round() as Self }
        })*
    };
}

integers!(i8, i16, i32, i64, isize, u8, u16, u32, u64, usize);

impl Number for f32 {
    const DECIMAL: bool = true;

    fn toF64(self) -> f64 { f64::from(self) }

    fn fromF64(value: f64) -> Self { value as Self }

    fn text(self) -> String { self.to_string() }
}

impl Number for f64 {
    const DECIMAL: bool = true;

    fn toF64(self) -> f64 { self }

    fn fromF64(value: f64) -> Self { value }
}

// the range and step of an edited number as floats
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bounds {
    pub(crate) m_min: f64,
    pub(crate) m_max: f64,
    pub(crate) m_step: f64,
    pub(crate) m_decimal: bool,
}

impl Bounds {
    pub(crate) fn new<T: Number>(range: &RangeInclusive<T>, step: T) -> Self {
        let (min, max): (f64, f64) = (range.start().toF64(), range.end().toF64());
        Self { m_min: min.min(max), m_max: max.max(min), m_step: step.toF64().abs(), m_decimal: T::DECIMAL }
    }

    pub(crate) fn snap(&self, value: f64) -> f64 { snapValue(value, self.m_min, self.m_max, self.m_step) }

    // a value nothing moved keeps digits finer than the step
    pub(crate) fn stepped(&self, value: f64, by: f64) -> f64 {
        if by == 0.0 {
            return value;
        }

        self.snap(value + by)
    }

    // the value as text with as many decimals as the step uses
    pub(crate) fn format(&self, value: f64) -> String {
        if !self.m_decimal {
            return format!("{value:.0}");
        }

        let places: usize = decimals(self.m_step);
        // plain formatting rounds halves to even
        let scale: f64 = TEN.powi(places as i32);
        let value: f64 = (value * scale).round() / scale;
        format!("{value:.places$}")
    }
}

// typing and scrubbing state of one number field
#[derive(Clone, Debug, Default)]
pub(crate) struct Scrub {
    pub(crate) m_editing: bool,
    m_text: String,
    m_carry: f64,
}

// the nearest step counted from zero inside the range
fn snapValue(value: f64, min: f64, max: f64, step: f64) -> f64 {
    if step <= 0.0 {
        return value.clamp(min, max);
    }

    let steps: f64 = (value / step).round_ties_even();
    let scale: f64 = TEN.powi(decimals(step) as i32);
    let whole: f64 = (step * scale).round();
    // product of steps leaves stray digits
    let snapped: f64 = if (step * scale - whole).abs() < WHOLE_SLACK {
        steps * whole / scale
    } else {
        steps * step
    };
    snapped.clamp(min, max)
}

// decimals a step needs so every step shows apart
fn decimals(step: f64) -> usize {
    if step <= 0.0 {
        return LOOSE_DECIMALS;
    }

    let whole: Option<usize> = (0..MAX_DECIMALS).find(|places| {
        let scaled: f64 = step * TEN.powi(*places as i32);
        scaled.round() >= 1.0 && (scaled - scaled.round()).abs() < WHOLE_SLACK
    });
    whole.unwrap_or(MAX_DECIMALS)
}

impl<'f> Ui<'f> {
    // a number field, drag sideways to scrub by the step, click to type, up and down step it
    pub fn number<T: Number>(&mut self, value: &mut T, range: RangeInclusive<T>, step: T) -> Response<'_, 'f> {
        let id: Id = self.makeId("number");
        let theme: Theme = *self.theme();
        let rect: Rect = self.short(|ui| ui.place(Vec2::new(theme.sizes.field, theme.sizes.entry)));
        let bounds: Bounds = Bounds::new(&range, step);
        let mut current: f64 = value.toF64();
        if self.state::<Scrub>(id).m_editing {
            let (state, look): (ItemState, Look) = editValue(self, id, rect, &mut current, bounds);

            *value = T::fromF64(current);
            return self.add(state, look);
        }

        let mut state: ItemState = self.interact(id, rect, Sense::drag().focusable());
        if state.m_hovered || state.m_dragged {
            self.setCursor(Cursor::ResizeColumn);
        }

        let unit: f64 = if bounds.m_step > 0.0 {
            bounds.m_step
        } else {
            1.0
        };
        let mut next: f64 = current;
        if state.m_dragged {
            let moved: f64 = f64::from(self.events().delta().x / theme.sizes.scrub);
            let scrub: &mut Scrub = self.state::<Scrub>(id);
            scrub.m_carry += moved;

            let steps: f64 = scrub.m_carry.trunc();
            scrub.m_carry -= steps;
            next = bounds.stepped(next, steps * unit);
        }

        if state.m_focused {
            next = bounds.stepped(next, self.keySteps(Key::Up, Key::Down) * unit);
        }

        if state.m_clicked {
            startEdit(self, id, &value.text());
        }

        if next != current {
            *value = T::fromF64(next);
            state.m_changed = true;
        }
        // keys and outside changes count up to the value while a scrub follows the hand
        let real: f64 = value.toF64();
        let shown: f32 = self.shown(id.with(super::lights::ON), real as f32, state.m_dragged, theme.sizes.field);
        let display: f64 = if shown == real as f32 {
            real
        } else {
            bounds.snap(f64::from(shown))
        };
        self.add(state, Look::Value { text: bounds.format(display), editing: false })
    }

    // how far a pair of keys moved a value this frame, the up key counts plus and takes the presses
    pub(crate) fn keySteps(&mut self, up: Key, down: Key) -> f64 {
        let mut steps: f64 = 0.0;
        while self.m_gui.m_input.take(Shortcut::plain(up)) {
            steps += 1.0;
        }

        while self.m_gui.m_input.take(Shortcut::plain(down)) {
            steps -= 1.0;
        }
        steps
    }
}

// switches a number into typing with its text selected and focused
pub(crate) fn startEdit(ui: &mut Ui<'_>, id: Id, text: &str) {
    let field: Id = id.with("edit");
    let scrub: &mut Scrub = ui.state::<Scrub>(id);
    scrub.m_editing = true;
    scrub.m_text = text.to_string();

    ui.state::<FieldState>(field).m_edit.selectAll(text);
    ui.setFocus(Some(field));
}

// the number as text in a field until enter or focus loss commits it and escape drops it
pub(crate) fn editValue(ui: &mut Ui<'_>, id: Id, rect: Rect, value: &mut f64, bounds: Bounds) -> (ItemState, Look) {
    let field: Id = id.with("edit");
    let filter: CharFilter = if bounds.m_decimal {
        CharFilter::Decimal
    } else {
        CharFilter::Integer
    };
    let spec: Spec = Spec::inner(filter);
    let mut text: String = std::mem::take(&mut ui.state::<Scrub>(id).m_text);
    let (mut state, result): (ItemState, EditResult) = field::edit(ui, field, rect, &mut text, spec);
    let look: Look = Look::Field(Field::new(&text, "", spec));
    let commit: bool = result.m_submitted || !state.m_focused;
    if result.m_cancelled || commit {
        ui.state::<Scrub>(id).m_editing = false;
    }

    if result.m_cancelled {
        ui.setFocus(Some(id));
        return (state, look);
    }

    if !commit {
        ui.state::<Scrub>(id).m_text = text;
        return (state, look);
    }

    if let Ok(typed) = text.trim().parse::<f64>() {
        let next: f64 = typed.clamp(bounds.m_min, bounds.m_max);
        state.m_changed = next != *value;
        *value = next;
    }

    if result.m_submitted {
        ui.setFocus(Some(id));
    }
    (state, look)
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, text: &str, editing: bool) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let hover: f32 = super::hovered(ui, state);
    let body: Paint = theme.chrome(Control::Field).paint(hover, super::held(state));
    let ink: Color = body.ink(theme.palette.get(if editing { Slot::MutedText } else { Slot::Text }));

    super::body(ui.painter(), &theme, state.m_rect, &body);

    ui.caption(state.m_rect, text, TextStyle::Compact, Align::Center, ink);

    super::focusRing(ui, state);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valuesSnapToStepsFromZeroAndStayInRange() {
        assert_eq!(snapValue(7.4, 1.0, 10.0, 2.0), 8.0);
        assert_eq!(snapValue(12.0, 1.0, 10.0, 2.0), 10.0);
        assert_eq!(snapValue(0.5, 1.0, 10.0, 2.0), 1.0);
        assert_eq!(snapValue(-3.0, 0.0, 10.0, 0.0), 0.0);
        assert_eq!(snapValue(0.26, 0.0, 1.0, 0.25), 0.25);
        assert_eq!(snapValue(0.82, 0.0, 1.0, 0.01), 0.82);
    }

    #[test]
    fn decimalsFollowTheStep() {
        assert_eq!(decimals(1.0), 0);
        assert_eq!(decimals(0.1), 1);
        assert_eq!(decimals(0.25), 2);
        assert_eq!(decimals(0.01), 2);
        assert_eq!(decimals(0.0), LOOSE_DECIMALS);
        assert_eq!(decimals(f64::from(0.1f32)), 1);
        assert_eq!(decimals(f64::from(0.05f32)), 2);

        let bounds: Bounds = Bounds::new(&(0.0..=1.0), 0.05);
        assert_eq!(bounds.format(0.5), "0.50");
        assert_eq!(bounds.format(0.125), "0.13");
    }
}
