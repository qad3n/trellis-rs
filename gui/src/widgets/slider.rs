use super::number::{self, Bounds, Number, Scrub};
use super::{Item, Look};
use crate::context::{Id, Ui};
use crate::host::PointerButton;
use crate::input::Key;
use crate::layout::Align;
use crate::motion::Part;
use crate::paint::{Painter, grid};
use crate::response::{ItemState, Response, Sense};
use crate::text::Face;
use crate::theme::shape::{ThumbShape, ValuePlace};
use crate::theme::style::SliderStyle;
use crate::theme::{Control, Paint, Slot, Theme};
use std::ops::RangeInclusive;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect, inverseLerp};

mod layout {
    // measured bold text runs a little short
    pub const SLACK: f32 = 2.0;
}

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
    if theme.style.slider.place == ValuePlace::End {
        return rect;
    }

    Rect::new(rect.x, rect.y, (rect.w - width - theme.spacing.sm).max(thumb(theme)), rect.h)
}

// room a thumb takes on its track
pub(crate) fn thumb(theme: &Theme) -> f32 {
    match theme.style.slider.thumb {
        ThumbShape::Round | ThumbShape::Square => theme.sizes.thumb,
        ThumbShape::None => 0.0,
    }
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
            let ratio: f32 = ratioAt(bar, thumb(&theme), pointer.x);
            next = bounds.snap(bounds.m_min + (bounds.m_max - bounds.m_min) * f64::from(ratio));
        }

        if state.m_focused {
            let nudge: f64 = 0.01;
            let unit: f64 = if bounds.m_step > 0.0 {
                bounds.m_step
            } else {
                (bounds.m_max - bounds.m_min) * nudge
            };
            next = bounds.stepped(next, self.keySteps(Key::Right, Key::Left) * unit);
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
pub(crate) fn paintTrack(ui: &mut Ui<'_>, state: &ItemState, bar: Rect, ratio: f32, text: &str) {
    let theme: Theme = *ui.theme();
    let side: f32 = thumb(&theme);
    let held: bool = state.m_enabled && state.m_pressed;
    let ratio: f32 = ui.shown(state.m_id.with(super::lights::ON), ratio, held, bar.w);
    let hover: f32 =
        ui.lightOf(Part::Hover, state.m_id.with(super::lights::HOVER), state.m_hovered && state.m_enabled && !held);
    if side <= 0.0 {
        let end: f32 = paintFilled(ui, state, bar, [ratio, hover]);
        paintValue(ui, bar, end, text);
        return;
    }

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
        super::body(painter, &theme, knob, &body);
    }

    let ring: f32 = super::ring(ui, state);
    let accent: Color = theme.palette.get(Slot::HoverText).faded(ring);
    if round {
        ui.painter().ring(knob.center(), side * 0.5 + theme.sizes.bar, theme.sizes.border, accent);
    } else {
        ui.painter().border(knob.inset(-theme.sizes.bar), theme.rounding.widget, theme.sizes.border, accent);
    }

    paintValue(ui, bar, knob.center().x, text);
}

// a boxed track with a part of it filled inside the edge, returns where the fill ends
pub(crate) fn gauge(
    painter: &mut Painter,
    theme: &Theme,
    outer: Rect,
    [from, to]: [f32; 2],
    [track, fill]: [&Paint; 2],
) -> f32 {
    let edge: f32 = if track.m_border.m_a > 0.0 {
        grid::snapSize(theme.sizes.border, painter.scale())
    } else {
        0.0
    };
    super::body(painter, theme, outer, track);

    let inner: Rect = outer.inset(edge);
    let filled: Rect = painter.snap(Rect::new(inner.x + inner.w * from, inner.y, inner.w * (to - from), inner.h));
    if filled.w > 0.0 {
        painter.pushClip(filled);
        // blend spans whole track
        painter.blended(outer, theme.rounding.widget, 0.0, [fill.m_fill, fill.m_foot], Color::CLEAR);
        painter.popClip();
    }
    filled.right()
}

// the slider's own track, returns where the fill ends
fn paintFilled(ui: &mut Ui<'_>, state: &ItemState, bar: Rect, [ratio, hover]: [f32; 2]) -> f32 {
    let theme: Theme = *ui.theme();
    let held: bool = state.m_enabled && state.m_pressed;
    let radius: f32 = theme.rounding.widget;
    let [track, fill]: [Paint; 2] =
        [Control::Track, Control::TrackFill].map(|control| theme.chrome(control).paint(hover, held));
    let painter: &mut Painter = ui.painter();
    let top: f32 = bar.y + (bar.h - theme.sizes.track) * 0.5;
    let outer: Rect = painter.snap(Rect::new(bar.x, top, bar.w, theme.sizes.track));
    let end: f32 = gauge(painter, &theme, outer, [0.0, ratio], [&track, &fill]);

    let accent: Color = theme.palette.get(Slot::HoverText).faded(super::ring(ui, state));
    ui.painter().border(outer.inset(-theme.sizes.bar), radius, theme.sizes.border, accent);
    end
}

// value text over the track for styles that place it there
fn paintValue(ui: &mut Ui<'_>, bar: Rect, at: f32, text: &str) {
    let theme: Theme = *ui.theme();
    let look: SliderStyle = theme.style.slider;
    if look.place == ValuePlace::Beside {
        return;
    }

    let ink: Color = theme.tinted(look.ink, Slot::Text);
    let size: Vec2 = Vec2::new(ui.measure(look.text, text).x + layout::SLACK, theme.sizes.header);
    let center: Vec2 = Vec2::new(at, bar.center().y + look.drop);
    let room: Rect = held(Rect::centered(center, size), bar);
    ui.captionEdged(room, text, look.text, Align::Center, ink, look.relief);
}

// step areas, down then up
pub(crate) fn tickAreas(theme: &Theme, bar: Rect) -> [Rect; 2] {
    let look: SliderStyle = theme.style.slider;
    let wide: f32 = look.ticks + look.tick_gap;
    [bar.x - wide, bar.right()].map(|x| Rect::new(x, bar.y, wide, bar.h))
}

// minus and plus past track ends
pub(crate) fn paintTicks(ui: &mut Ui<'_>, bar: Rect, shown: [bool; 2]) {
    let theme: Theme = *ui.theme();
    let look: SliderStyle = theme.style.slider;
    let ink: Color = theme.tinted(look.tick_ink, Slot::MutedText);
    let line: f32 = theme.sizes.border;
    let [down, up]: [Rect; 2] = tickAreas(&theme, bar);
    let arm = |x: f32, size: Vec2| Rect::centered(Vec2::new(x + look.ticks * 0.5, bar.center().y), size);
    let painter: &mut Painter = ui.painter();
    let thin: f32 = painter.whole(line);
    // odd pixels around line keep plus even
    let long: f32 = thin + painter.whole((look.ticks - line) * 0.5) * 2.0;
    let across: Vec2 = Vec2::new(long, thin);
    if shown[0] {
        let minus: Rect = painter.fixed(arm(down.x, across));
        painter.rect(minus, ink);
    }

    if shown[1] {
        let bar: Rect = painter.fixed(arm(up.right() - look.ticks, across));
        let side: f32 = (long - thin) * 0.5;

        painter.rect(bar, ink);
        painter.rect(Rect::new(bar.x + side, bar.y - side, thin, long), ink);
    }
}

// value text stays between both ends of the track
fn held(room: Rect, bar: Rect) -> Rect {
    let most: f32 = (bar.right() - room.w).max(bar.x);
    Rect::new(room.x.clamp(bar.x, most), room.y, room.w, room.h)
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, slide: &Slide) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let bar: Rect = track(&theme, rect, slide.m_width);
    paintTrack(ui, state, bar, slide.m_ratio, &slide.m_text);

    if theme.style.slider.place == ValuePlace::End {
        return;
    }

    let value: Rect = Rect::new(bar.right(), rect.y, rect.right() - bar.right(), rect.h);
    ui.caption(value, &slide.m_text, theme.style.slider.text, Align::End, theme.palette.get(Slot::MutedText));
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

    #[test]
    fn theValueTextNeverLeavesTheTrack() {
        let bar: Rect = Rect::new(10.0, 0.0, 100.0, 4.0);
        assert_eq!(held(Rect::new(4.0, 6.0, 12.0, 8.0), bar), Rect::new(10.0, 6.0, 12.0, 8.0));
        assert_eq!(held(Rect::new(104.0, 6.0, 12.0, 8.0), bar), Rect::new(98.0, 6.0, 12.0, 8.0));
        assert_eq!(held(Rect::new(50.0, 6.0, 12.0, 8.0), bar), Rect::new(50.0, 6.0, 12.0, 8.0));
    }
}
