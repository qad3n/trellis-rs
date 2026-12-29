use super::number::Number;
use super::{Item, Look, lights};
use crate::context::{Id, Ui};
use crate::input::Key;
use crate::layout::Align;
use crate::motion::Part;
use crate::response::{ItemState, Response, Sense};
use crate::text::TextStyle;
use crate::theme::{Control, Slot, Style, Theme};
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
    // one below the other where they do not fit beside each other
    m_stacked: bool,
}

impl Segments {
    // each part's rect in the widget, a wide one shares its room evenly while a narrow one keeps measured shares
    fn parts(&self, rect: Rect, skin: &Style) -> Vec<Rect> {
        if self.m_stacked {
            let count: f32 = self.m_widths.len() as f32;
            let tall: f32 = (rect.h - skin.segments.gap * (count - 1.0)) / count.max(1.0);
            let top = |index: usize| rect.y + index as f32 * (tall + skin.segments.gap);
            return (0..self.m_widths.len()).map(|index| Rect::new(rect.x, top(index), rect.w, tall)).collect();
        }

        let total: f32 = self.m_widths.iter().sum();
        let gaps: f32 = skin.segments.gap * self.m_widths.len().saturating_sub(1) as f32;
        let room: f32 = (rect.w - gaps).max(0.0);
        let even: f32 = room / self.m_widths.len().max(1) as f32;
        let roomy: bool = room > total && self.m_widths.iter().all(|width| *width <= even);
        let scale: f32 = if total > 0.0 { room / total } else { 0.0 };
        let mut left: f32 = rect.x;
        self.m_widths
            .iter()
            .map(|width| {
                let wide: f32 = if roomy { even } else { width * scale };
                let part: Rect = Rect::new(left, rect.y, wide, rect.h);
                left += part.w + skin.segments.gap;
                part
            })
            .collect()
    }

    fn at(&self, rect: Rect, pointer: Vec2, skin: &Style) -> Option<usize> {
        let point: Vec2 = rect.pos() + pointer;
        self.parts(rect, skin).iter().position(|part| part.contains(point))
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
        let skin: Style = self.theme().style;
        let id: Id = self.makeId("segmented");
        let theme: Theme = *self.theme();
        let pad: f32 = theme.spacing.md;
        let widths: Vec<f32> = options
            .iter()
            .map(|option| self.measure(TextStyle::CompactStrong, &option.to_uppercase()).x + pad * 2.0)
            .collect();
        let gaps: f32 = skin.segments.gap * widths.len().saturating_sub(1) as f32;
        let total: f32 = widths.iter().sum::<f32>() + gaps;
        let rows: f32 = widths.len() as f32;
        let stacked: bool = self.breakAt(total).is_some();
        let size: Vec2 = if stacked {
            Vec2::new(widths.iter().copied().fold(0.0, f32::max), (theme.sizes.control + skin.segments.gap) * rows)
                - Vec2::new(0.0, skin.segments.gap)
        } else {
            Vec2::new(total, theme.sizes.control)
        };
        let rect: Rect = self.place(size);
        let mut state: ItemState = self.interact(id, rect, Sense::click().focusable());
        let mut segments: Segments = Segments {
            m_options: options.iter().map(|option| option.to_string()).collect(),
            m_widths: widths,
            m_chosen: *selected,
            m_over: None,
            m_stacked: stacked,
        };
        segments.m_over =
            state.m_pointer.filter(|_| state.m_hovered).and_then(|pointer| segments.at(rect, pointer, &skin));

        let count: usize = options.len();
        let mut next: usize = *selected;
        if state.m_clicked
            && let Some(part) = segments.m_over
        {
            next = part;
        }

        let steps: f64 = if state.m_focused {
            self.keySteps(Key::Right, Key::Left)
                + if stacked {
                    self.keySteps(Key::Down, Key::Up)
                } else {
                    0.0
                }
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
    let skin: Style = ui.theme().style;
    let theme: Theme = *ui.theme();
    let state: &ItemState = &item.m_state;
    let rect: Rect = state.m_rect;
    let (radius, pad): (f32, f32) = (theme.rounding.widget, theme.spacing.md);
    let parts: Vec<Rect> = segments.parts(rect, &skin);
    for (i, (part, option)) in parts.iter().zip(&segments.m_options).enumerate() {
        let chosen: bool = i == segments.m_chosen;
        let over: bool = segments.m_over == Some(i) && state.m_enabled;
        let held: bool = over && state.m_pressed;
        let lit: f32 = ui.lightOf(Part::Hover, state.m_id.with((lights::HOVER, i)), over && !held);
        let control: Control = if chosen {
            Control::ActiveSub
        } else {
            Control::SubTab
        };
        let fill: Color = theme.chrome(control).paint(lit, held).m_fill;
        ui.painter().roundRect(*part, radius, fill);

        let (style, slot): (TextStyle, Slot) = if chosen {
            (TextStyle::CompactStrong, Slot::Text)
        } else {
            (TextStyle::Compact, Slot::MutedText)
        };
        let shift: f32 = super::sink(held, &skin);
        let label: Rect = Rect::new(part.x + pad, part.y + shift, (part.w - pad * 2.0).max(0.0), part.h);
        ui.caption(label, &option.to_uppercase(), style, Align::Center, theme.palette.get(slot));

        super::pressTint(ui, *part, state.m_id.with(i), held);
    }

    if let Some(chosen) = parts.get(segments.m_chosen) {
        let bar: Rect = Rect::new(chosen.x, chosen.bottom() - theme.sizes.bar, chosen.w, theme.sizes.bar);
        ui.accent(state.m_id.with(lights::ON), rect.pos(), bar, true);
    }
    super::focusRing(ui, state);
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

    fn pair() -> Segments {
        Segments { m_options: Vec::new(), m_widths: vec![10.0, 30.0], m_chosen: 0, m_over: None, m_stacked: false }
    }

    #[test]
    fn partsShareAWideRowEvenly() {
        let gap: f32 = Style::default().segments.gap;
        let parts: Vec<Rect> = pair().parts(Rect::new(0.0, 0.0, 80.0 + gap, 8.0), &Style::default());
        assert_eq!(parts.iter().map(|part| part.w).collect::<Vec<f32>>(), [40.0, 40.0]);
    }

    #[test]
    fn partsShareANarrowedWidth() {
        let segments: Segments = pair();
        let parts: Vec<Rect> = segments.parts(Rect::new(0.0, 0.0, 20.0, 8.0), &Style::default());
        assert_eq!(parts[1], Rect::new(14.0, 0.0, 6.0, 8.0));
        assert_eq!(segments.at(Rect::new(0.0, 0.0, 20.0, 8.0), Vec2::new(15.0, 1.0), &Style::default()), Some(1));
    }
}
