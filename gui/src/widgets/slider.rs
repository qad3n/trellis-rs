use super::number::{self, Bounds, Number, Scrub};
use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::input::Key;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::Face;
use crate::theme::{Slot, Theme};
use std::ops::RangeInclusive;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, inverseLerp, lerp};

// what a queued slider paints
#[derive(Clone, Debug)]
pub(crate) struct Slide {
    m_ratio: f32,
    pub(crate) m_text: String,
    m_width: f32,
}

// the track part of a slider rect once the value text took its room on the right
fn track(theme: &Theme, rect: Rect, width: f32) -> Rect {
    Rect::new(rect.x, rect.y, (rect.w - width - theme.spacing.sm).max(theme.sizes.thumb), rect.h)
}

// the share of the track a pointer x sits at, the thumb centre stays inside
fn ratioAt(track: Rect, thumb: f32, x: f32) -> f32 {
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
            .map(|end| self.fonts().measure(Face::Sans, theme.fonts.body, &bounds.format(end)).x)
            .into_iter()
            .fold(0.0, f32::max);
        let size: Vec2 = Vec2::new(theme.sizes.field + widest + theme.spacing.sm, theme.sizes.control);
        let rect: Rect = self.place(size);
        let mut current: f64 = value.toF64();
        if self.state::<Scrub>(id).m_editing {
            let (state, look): (ItemState, Look) = number::editValue(self, id, rect, &mut current, bounds);

            *value = T::fromF64(current);
            return self.add(state, look);
        }

        let mut state: ItemState = self.interact(id, rect, Sense::drag().focusable());
        let bar: Rect = track(&theme, rect, widest);
        let mut next: f64 = current;
        if let Some(pointer) = self.events().pointer()
            && state.m_pressed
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

        if state.m_doubleClicked {
            number::startEdit(self, id, &bounds.format(current));
        }

        if next != current {
            *value = T::fromF64(next);
            state.m_changed = true;
        }

        let shown: f64 = value.toF64();
        let ratio: f32 = inverseLerp(bounds.m_min as f32, bounds.m_max as f32, shown as f32);
        let slide: Slide = Slide { m_ratio: ratio, m_text: bounds.format(shown), m_width: widest };
        self.add(state, Look::Slide(slide))
    }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, slide: &Slide) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let bar: Rect = track(&theme, rect, slide.m_width);
    let thumb: f32 = theme.sizes.thumb;
    let groove: Rect = Rect::new(bar.x, bar.center().y - theme.sizes.track * 0.5, bar.w, theme.sizes.track);
    let ratio: f32 = ui.shown(state.m_id.with(super::lights::ON), slide.m_ratio, state.m_pressed, bar.w);
    let x: f32 = lerp(bar.x, bar.right() - thumb, ratio);
    let knob: Rect = Rect::new(x, bar.center().y - thumb * 0.5, thumb, thumb);
    let filled: Rect = Rect::new(groove.x, groove.y, knob.center().x - groove.x, groove.h);
    let fill: Color = super::fill(ui, state, super::Tone::Normal.fills(&theme));
    let edge: Color = super::edge(ui, state);
    let size: f32 = theme.fonts.body;
    let measured: Vec2 = ui.fonts().measure(Face::Sans, size, &slide.m_text);
    let origin: Vec2 = Vec2::new(rect.right() - measured.x, rect.center().y - measured.y * 0.5);

    let painter: &mut Painter = ui.painter();
    super::frame(painter, &theme, groove, theme.palette.get(Slot::Container), theme.palette.get(Slot::Border));

    painter.rect(filled, theme.palette.get(Slot::Accent));

    super::frame(painter, &theme, knob, fill, edge);

    painter.text(origin, Face::Sans, size, &slide.m_text, theme.palette.get(Slot::Text));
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
