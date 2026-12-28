use super::number::Number;
use super::{Item, Look, lights};
use crate::context::{Id, Ui};
use crate::input::Key;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::{Slot, Theme};
use std::ops::RangeInclusive;
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// the options of a segmented choice and which one is picked
#[derive(Clone, Debug)]
pub(crate) struct Segments {
    pub(crate) m_options: Vec<String>,
    m_widths: Vec<f32>,
    pub(crate) m_chosen: usize,
    m_over: Option<usize>,
}

impl Segments {
    // each part's rect in the widget, parts keep their share of the measured width when the widget narrows
    fn parts(&self, rect: Rect) -> Vec<Rect> {
        let total: f32 = self.m_widths.iter().sum();
        let scale: f32 = if total > 0.0 { rect.w / total } else { 0.0 };
        let mut left: f32 = rect.x;
        self.m_widths
            .iter()
            .map(|width| {
                let part: Rect = Rect::new(left, rect.y, width * scale, rect.h);
                left += part.w;
                part
            })
            .collect()
    }

    fn at(&self, rect: Rect, pointer: Vec2) -> Option<usize> {
        let x: f32 = rect.x + pointer.x;
        self.parts(rect).iter().position(|part| x >= part.x && x < part.right())
    }
}

impl<'f> Ui<'f> {
    // several numbers edited as one value such as a position, each led by its axis name
    pub fn vector<T: Number>(&mut self, values: &mut [T], axes: &[&str], range: RangeInclusive<T>, step: T) -> bool {
        let mut changed: bool = false;
        self.id("vector", |ui| {
            ui.row(|ui| {
                for (i, value) in values.iter_mut().enumerate() {
                    let axis: &str = axes.get(i).copied().unwrap_or_default();
                    if !axis.is_empty() {
                        ui.muted(axis);
                    }

                    changed |= ui.fill().number(value, range.clone(), step).changed();
                }
            });
        });
        changed
    }

    // a low and high pair that stay in order, moving one past the other brings the other along
    pub fn range<T: Number>(&mut self, low: &mut T, high: &mut T, bounds: RangeInclusive<T>, step: T) -> bool {
        self.id("range", |ui| {
            ui.row(|ui| {
                let lowMoved: bool = ui.fill().number(low, bounds.clone(), step).changed();

                ui.muted("to");

                let highMoved: bool = ui.fill().number(high, bounds, step).changed();

                (*low, *high) = ordered(*low, *high, lowMoved);
                lowMoved || highMoved
            })
        })
    }

    // one choice from a few shown side by side, a marker glides to the picked part, left and right change it
    pub fn segmented(&mut self, selected: &mut usize, options: &[&str]) -> Response<'_, 'f> {
        let id: Id = self.makeId("segmented");
        let theme: Theme = *self.theme();
        let pad: f32 = theme.spacing.md;
        let widths: Vec<f32> =
            options.iter().map(|option| self.measure(TextStyle::Body, option).x + pad * 2.0).collect();
        let total: f32 = widths.iter().sum();
        let rect: Rect = self.place(Vec2::new(total, theme.sizes.control));
        let mut state: ItemState = self.interact(id, rect, Sense::click().focusable());
        let mut segments: Segments = Segments {
            m_options: options.iter().map(|option| option.to_string()).collect(),
            m_widths: widths,
            m_chosen: *selected,
            m_over: None,
        };
        segments.m_over = state.m_pointer.filter(|_| state.m_hovered).and_then(|pointer| segments.at(rect, pointer));

        let count: usize = options.len();
        let mut next: usize = *selected;
        if state.m_clicked
            && let Some(part) = segments.m_over
        {
            next = part;
        }

        let steps: f64 = if state.m_focused {
            self.keySteps(Key::Right, Key::Left)
        } else {
            0.0
        };
        // nothing picked yet starts the keys from the first part
        if steps != 0.0 && count > 0 {
            let from: f64 = if next < count { next as f64 } else { -1.0 };
            next = (from + steps).clamp(0.0, (count - 1) as f64) as usize;
        }

        if next != *selected {
            *selected = next;
            state.m_changed = true;
        }
        segments.m_chosen = *selected;
        self.add(state, Look::Segments(segments))
    }
}

// the pair in order after one end moved, the end that moved wins
fn ordered<T: PartialOrd + Copy>(low: T, high: T, lowMoved: bool) -> (T, T) {
    if low <= high {
        return (low, high);
    }

    if lowMoved { (low, low) } else { (high, high) }
}

pub(crate) fn paint(ui: &mut Ui<'_>, item: &Item, segments: &Segments) {
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let radius: f32 = theme.rounding.widget;
    let parts: Vec<Rect> = segments.parts(rect);
    let edge: Color = super::edge(ui, state);
    let base: Color = ui.color(Slot::Widget);
    ui.painter().roundRect(rect, radius, base);

    for (i, part) in parts.iter().enumerate() {
        let lit: f32 = ui.light(state.m_id.with((lights::HOVER, i)), segments.m_over == Some(i) && state.m_enabled);
        let hover: Color = ui.color(Slot::WidgetHover);
        ui.painter().roundRect(*part, radius, hover.withAlpha(hover.m_a * lit));
    }

    if let Some(chosen) = parts.get(segments.m_chosen) {
        let marker: Rect = ui.marker(state.m_id.with(lights::ON), *chosen, false);
        let selection: Color = ui.color(Slot::Selection);
        ui.painter().roundRect(marker, radius, selection);
    }

    let size: f32 = theme.fonts.body;
    let ink: Color = ui.color(Slot::Text);
    for (part, option) in parts.iter().zip(&segments.m_options) {
        let shown: String = ui.fit(Face::Sans, size, option, (part.w - theme.spacing.sm * 2.0).max(0.0));
        let measured: Vec2 = ui.fonts().measure(Face::Sans, size, &shown);
        let painter: &mut Painter = ui.painter();
        painter.text(part.center() - measured * 0.5, Face::Sans, size, &shown, ink);
    }

    ui.painter().border(rect, radius, theme.sizes.border, edge);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theEndThatMovedPushesTheOther() {
        assert_eq!(ordered(2, 5, true), (2, 5));
        assert_eq!(ordered(7, 5, true), (7, 7));
        assert_eq!(ordered(7, 5, false), (5, 5));
    }

    #[test]
    fn partsShareANarrowedWidth() {
        let segments: Segments =
            Segments { m_options: Vec::new(), m_widths: vec![10.0, 30.0], m_chosen: 0, m_over: None };
        let parts: Vec<Rect> = segments.parts(Rect::new(0.0, 0.0, 20.0, 8.0));
        assert_eq!(parts[1], Rect::new(5.0, 0.0, 15.0, 8.0));
        assert_eq!(segments.at(Rect::new(0.0, 0.0, 20.0, 8.0), Vec2::new(6.0, 1.0)), Some(1));
    }
}
