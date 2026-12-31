use super::field::{self, Field, FieldState, Spec};
use super::number::Number;
use super::unit::{Gauge, Unit};
use super::{Item, Look, slider};
use crate::context::{Id, Ui};
use crate::input::Key;
use crate::layout::Align;
use crate::response::{ItemState, Response, Sense};
use crate::text::{CharFilter, EditResult};
use crate::theme::shape::ValuePlace;
use crate::theme::style::SliderStyle;
use crate::theme::{Slot, Style};
use std::ops::RangeInclusive;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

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
    // shown step marks, down then up
    m_ticks: [bool; 2],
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
        let skin: Style = self.theme().style;
        let id: Id = self.makeId(("slider row", label));
        if self.state::<Typing>(id).m_open {
            return self.typeRow(id, label, value, gauge);
        }

        let current: f64 = value.toF64();
        let outside: bool = gauge.outside(current);
        let head: f32 = if outside {
            skin.labelled.reset_height
        } else {
            skin.labelled.label
        };
        let width: f32 = self.available().w;
        let placed: Rect = self.place(Vec2::new(width, head + skin.labelled.gap + skin.labelled.track));
        let whole: Rect = skin.rows.body(placed);
        let mut host: ItemState = self.interact(id.with("row"), whole, Sense::hover());
        let body: Rect = self.trimmed(whole);
        let track: Rect = Rect::new(body.x, body.bottom() - skin.labelled.track, body.w, skin.labelled.track);

        self.enabled(host.m_enabled);

        let state: ItemState = self.interact(id, track, Sense::drag().focusable());
        let mut next: f64 = self.gaugeDrag(&state, gauge, current);
        let written: f32 = if outside {
            body.w - skin.labelled.reset_width - skin.labelled.reset_gap
        } else {
            whole.w
        };
        let caption: Rect = Rect::new(whole.x, whole.y, written, head);

        host.m_hovered |= state.m_pressed;

        self.gaugeLabel(&host, caption, label, &gauge.text(next));

        let name: ItemState = self.interact(id.with("name"), caption, Sense::click());
        if name.m_doubleClicked {
            self.startTyping(id, value);
        }

        if outside {
            let rect: Rect =
                Rect::new(body.right() - skin.labelled.reset_width, whole.y, skin.labelled.reset_width, head);
            let safe: f64 = self.kept::<Safe>(id).0.unwrap_or(current);
            if self.pressAt(id.with("reset"), rect, RESET).clicked() {
                next = gauge.clamp(safe);
            }
        } else {
            self.kept::<Safe>(id).0 = Some(current);
        }

        let mut ticks: [bool; 2] = [false; 2];
        if self.ticked(track, gauge) {
            let ends: [f64; 2] = [-gauge.m_step, gauge.m_step];
            for (index, area) in slider::tickAreas(self.theme(), track).into_iter().enumerate() {
                let press: ItemState = self.interact(id.with(("tick", index)), area, Sense::click());
                let stepped: f64 = gauge.snap(next + ends[index]);
                ticks[index] = stepped != next;

                if press.m_clicked {
                    next = stepped;
                }
            }
        }

        let look: Look = Look::Track(Track { m_ratio: gauge.ratio(next), m_text: gauge.text(next), m_ticks: ticks });
        let state: ItemState = settle(state, value, next, gauge);
        self.addRow(host, state, look, label)
    }

    // range too long for exact dragging
    fn ticked(&mut self, track: Rect, gauge: Gauge<'_>) -> bool {
        let look: SliderStyle = self.theme().style.slider;
        let room: f32 = self.region().hang(track);
        look.ticks > 0.0 && room >= look.ticks + look.tick_gap && gauge.steps() > f64::from(track.w)
    }

    // where the pointer or the arrow keys moved the value this frame
    fn gaugeDrag(&mut self, state: &ItemState, gauge: Gauge<'_>, current: f64) -> f64 {
        if let Some(pointer) = self.events().pointer().filter(|_| state.m_pressed) {
            return gauge.at(slider::ratioAt(state.m_rect, slider::thumb(self.theme()), pointer.x));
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
        let skin: Style = self.theme().style;
        // value stands on track
        if skin.slider.place == ValuePlace::End {
            self.rowLabel(host, rect, label);
            return;
        }

        let name: String = format!("{label}: ");
        self.rowLabel(host, rect, &name);

        let muted: Color = self.color(Slot::MutedText);
        let left: f32 = rect.x + self.measure(skin.labelled.name, &name).x;
        let room: Rect = Rect::new(left, rect.y, rect.right() - left, rect.h);
        self.dimmed(host, |ui| ui.caption(room, value, skin.labelled.value, Align::Start, muted));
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
        let skin: Style = self.theme().style;
        let width: f32 = self.available().w;
        let whole: Rect = self.place(Vec2::new(width, skin.rows.height(skin.labelled.edit)));

        self.trail(skin.labelled.edit_gap);

        let host: ItemState = self.interact(id.with("row"), whole, Sense::hover());
        let ink: Color = self.color(Slot::Text);
        let (name, rect): (Rect, Rect) = self.rowParts(whole);
        self.dimmed(&host, |ui| ui.caption(name, &format!("{label}:"), skin.labelled.name, Align::Start, ink));

        self.enabled(host.m_enabled);

        let spec: Spec = Spec::inner(CharFilter::Any);
        let mut text: String = std::mem::take(&mut self.state::<Typing>(id).m_text);
        let (state, result): (ItemState, EditResult) = field::edit(self, id.with("edit"), rect, &mut text, spec);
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
    slider::paintTrack(ui, &item.m_state, item.m_state.m_rect, track.m_ratio, &track.m_text);
    slider::paintTicks(ui, item.m_state.m_rect, track.m_ticks);
}
