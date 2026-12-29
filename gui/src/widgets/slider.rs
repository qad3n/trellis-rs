use super::number::{self, Bounds, Number, Scrub};
use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::host::PointerButton;
use crate::input::Key;
use crate::layout::Align;
use crate::motion::Part;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::shape::ThumbShape;
use crate::theme::{Control, Paint, Slot, Theme};
use std::ops::RangeInclusive;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, inverseLerp};

// what a queued slider paints
#[derive(Clone, Debug)]
pub(crate) struct Slide {
    m_ratio: f32,
    pub(crate) m_text: String,
    m_width: f32,
}

// value before the last press
#[derive(Clone, Copy, Debug, Default)]
struct Before(f64);

// the track part of a slider rect once the value text took its room on the right
fn track(theme: &Theme, rect: Rect, width: f32) -> Rect {
    Rect::new(rect.x, rect.y, (rect.w - width - theme.spacing.sm).max(theme.sizes.thumb), rect.h)
}

// the share of the track a pointer x sits at, the thumb centre stays inside
pub(crate) fn ratioAt(track: Rect, thumb: f32, x: f32) -> f32 {
    let travel: f32 = (track.w - thumb).max(f32::EPSILON);
    ((x - track.x - thumb * 0.5) / travel).clamp(0.0, 1.0)
}

impl<'f> Ui<'f> {
    // a value on a track with the value shown, drag or click to set, double click to type
    pub fn slider<T: Number>(&mut self, value: &mut T, range: RangeInclusive<T>, step: T) -> Response<'_, 'f> {
        let id: Id = self.makeId("slider");
        let theme: Theme = *self.theme();
        let bounds: Bounds = Bounds::new(&range, step);
        let widest: f32 = [bounds.m_min, bounds.m_max]
            .map(|end| self.fonts().measure(Face::Sans, theme.fonts.compact, &bounds.format(end)).x)
            .into_iter()
            .fold(theme.style.slider.value, f32::max);
        let size: Vec2 = Vec2::new(theme.sizes.field + widest + theme.spacing.sm, theme.sizes.entry);
        let rect: Rect = self.place(size);
        let mut current: f64 = value.toF64();
        if self.state::<Scrub>(id).m_editing {
            let (state, look): (ItemState, Look) = number::editValue(self, id, rect, &mut current, bounds);

            *value = T::fromF64(current);
            return self.add(state, look);
        }

        let mut state: ItemState = self.interact(id, rect, Sense::drag().focusable());
        let bar: Rect = track(&theme, rect, widest);
        let pressed: bool = self.events().button(PointerButton::Primary).m_pressed && state.m_pressed;
        if pressed && !state.m_doubleClicked {
            self.state::<Before>(id).0 = current;
        }

        let mut next: f64 = current;
        if let Some(pointer) = self.events().pointer()
            && state.m_pressed
            && !state.m_doubleClicked
        {
            let ratio: f32 = ratioAt(bar, theme.sizes.thumb, pointer.x);
            next = bounds.snap(bounds.m_min + (bounds.m_max - bounds.m_min) * f64::from(ratio));
        }

        if state.m_focused {
            let nudge: f64 = 0.01;
            let unit: f64 = if bounds.m_step > 0.0 {
                bounds.m_step
            } else {
                (bounds.m_max - bounds.m_min) * nudge
            };
            next = bounds.snap(next + self.keySteps(Key::Right, Key::Left) * unit);
        }

        // the first press of a double click moved the value
        if state.m_doubleClicked {
            next = self.state::<Before>(id).0;
        }

        if next != current {
            *value = T::fromF64(next);
            state.m_changed = true;
        }

        if state.m_doubleClicked {
            number::startEdit(self, id, &value.text());
        }

        let shown: f64 = value.toF64();
        let ratio: f32 = inverseLerp(bounds.m_min as f32, bounds.m_max as f32, shown as f32);
        let slide: Slide = Slide { m_ratio: ratio, m_text: bounds.format(shown), m_width: widest };
        self.add(state, Look::Slide(slide))
    }
}

// the track filled up to a round thumb
pub(crate) fn paintTrack(ui: &mut Ui<'_>, state: &ItemState, bar: Rect, ratio: f32) {
    let theme: Theme = *ui.theme();
    let side: f32 = theme.sizes.thumb;
    let held: bool = state.m_enabled && state.m_pressed;
    let ratio: f32 = ui.shown(state.m_id.with(super::lights::ON), ratio, held, bar.w);
    let hover: f32 =
        ui.lightOf(Part::Hover, state.m_id.with(super::lights::HOVER), state.m_hovered && state.m_enabled && !held);
    let body: Paint = theme.chrome(Control::Thumb).paint(hover, held);
    let center: Vec2 = Vec2::new(bar.x + side * 0.5 + ratio * (bar.w - side), bar.center().y);

    let painter: &mut Painter = ui.painter();
    let knob: Rect = painter.snap(Rect::centered(center, Vec2::splat(side)));
    let top: f32 = bar.y + (bar.h - theme.sizes.track) * 0.5;
    let filled: Rect = Rect::new(bar.x, top, knob.x - bar.x, theme.sizes.track);
    let rest: Rect = Rect::new(knob.right(), top, bar.right() - knob.right(), theme.sizes.track);
    if filled.w > 0.0 {
        painter.stroke(filled, theme.palette.get(Slot::Accent));
    }

    if rest.w > 0.0 {
        painter.stroke(rest, theme.palette.get(Slot::SliderTrack));
    }
    let round: bool = theme.style.slider.thumb == ThumbShape::Round;
    if round {
        painter.disc(knob.center(), side * 0.5, body.m_fill);
    } else {
        super::frame(painter, &theme, knob, body.m_fill, body.m_border);
    }

    let ring: f32 = super::ring(ui, state);
    let accent: Color = theme.palette.get(Slot::HoverText).faded(ring);
    if round {
        ui.painter().ring(knob.center(), side * 0.5 + theme.sizes.bar, theme.sizes.border, accent);
    } else {
        ui.painter().border(knob.inset(-theme.sizes.bar), theme.rounding.widget, theme.sizes.border, accent);
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, slide: &Slide) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let bar: Rect = track(&theme, rect, slide.m_width);
    paintTrack(ui, state, bar, slide.m_ratio);

    let value: Rect = Rect::new(bar.right(), rect.y, rect.right() - bar.right(), rect.h);
    ui.caption(value, &slide.m_text, TextStyle::Compact, Align::End, theme.palette.get(Slot::MutedText));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theThumbCentreMapsToTheWholeRange() {
        let bar: Rect = Rect::new(10.0, 0.0, 20.0, 4.0);
        assert_eq!(ratioAt(bar, 4.0, 12.0), 0.0);
        assert_eq!(ratioAt(bar, 4.0, 28.0), 1.0);
        assert_eq!(ratioAt(bar, 4.0, 20.0), 0.5);
        assert_eq!(ratioAt(bar, 4.0, 0.0), 0.0);
    }
}
