use crate::context::{Id, Ui};
use crate::headless::Role;
use crate::paint::Painter;
use crate::response::{ItemState, Response, Sense};
use crate::text::{Face, TextStyle};
use crate::theme::{Control, Paint, Slot, Theme};
use trellis_core::Vec2;
use trellis_core::math::{Color, Rect};

// one colour per line in order, wrapping past the last
const INKS: [Slot; 5] = [Slot::Accent, Slot::Positive, Slot::Warning, Slot::Danger, Slot::MutedText];
// neighbouring parts of a share bar alternate so thin ones stay apart
const PART_INKS: [Slot; 2] = [Slot::Accent, Slot::WidgetPressed];
// grid steps are one of these times a power of ten
const NICE: [f64; 4] = [1.0, 2.0, 5.0, 10.0];

mod look {
    // grid lines a plot aims for, the nice step may give one more or less
    pub const TICKS: f64 = 4.0;
    pub const PERCENT: f64 = 100.0;
}

// how lines of different size share a plot
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Scale {
    // one axis for every line, with grid lines and values at the side
    #[default]
    Shared,
    // each line stretched to its own low and high, for comparing shapes
    Own,
}

impl<'f> Ui<'f> {
    // lines over the full width, hovering shows a guide and each line's value at that point
    pub fn plot(&mut self, lines: &[(&str, &[f64])], scale: Scale, height: f32) -> Response<'_, 'f> {
        let (_, rect, state): (Id, Rect, ItemState) = self.chartRect("plot", height);
        let theme: Theme = *self.theme();
        let all: Option<(f64, f64)> = bounds(lines.iter().flat_map(|(_, values)| values.iter().copied()));
        let (low, high, step): (f64, f64, f64) = all.map_or((0.0, 1.0, 1.0), |(low, high)| span(low, high));
        let gutter: f32 = match scale {
            Scale::Shared => {
                self.measure(TextStyle::Small, &number(low)).x.max(self.measure(TextStyle::Small, &number(high)).x)
            }
            Scale::Own => 0.0,
        };
        let pad: f32 = theme.spacing.sm;
        // axis numbers reach half a line past the plot
        let half: f32 = match scale {
            Scale::Shared => self.measure(TextStyle::Small, "0").y * 0.5,
            Scale::Own => 0.0,
        };
        let (left, top): (f32, f32) = (gutter + pad * 2.0, pad + half);
        let area: Rect = Rect::new(rect.x + left, rect.y + top, rect.w - left - pad, rect.h - top * 2.0);

        backdrop(self.painter(), &theme, rect);

        if scale == Scale::Shared {
            self.ticks(area, rect.x + pad, (low, high, step));
        }

        let mut readings: Vec<String> = Vec::new();
        let longest: usize = lines.iter().map(|(_, values)| values.len()).max().unwrap_or_default();
        let at: Option<usize> = state
            .m_pointer
            .filter(|_| state.m_hovered)
            .map(|pointer| nearest(rect.x + pointer.x - area.x, area.w, longest));
        for (i, (name, values)) in lines.iter().enumerate() {
            let (bottom, top): (f64, f64) = match scale {
                Scale::Shared => (low, high),
                Scale::Own => bounds(values.iter().copied()).map_or((0.0, 1.0), |(low, high)| widened(low, high)),
            };
            let points: Vec<Vec2> =
                values.iter().enumerate().map(|(n, value)| point(n, longest, *value, (bottom, top), area)).collect();
            let ink: Color = self.color(INKS[i % INKS.len()]);
            self.painter().polyline(&points, theme.style.chart.line, ink, false);
            let Some(index) = at.filter(|index| *index < values.len()) else {
                continue;
            };

            self.painter().disc(points[index], theme.style.chart.point, ink);

            readings.push(reading(name, &number(values[index])));
        }

        if let Some(index) = at.filter(|_| longest > 0) {
            let x: f32 = point(index, longest, low, (low, high), area).x;
            let guide: Color = self.color(Slot::MutedText);
            self.painter().vline(x, area.y, area.bottom(), theme.sizes.border, guide);

            self.readout(Vec2::new(x, area.y), &readings);
        }
        self.add(state, super::Look::None).note(Role::Chart, "", false)
    }

    // one bar per value from a zero line, labels under the bars, hovering shows the value
    pub fn bars(&mut self, bars: &[(&str, f64)], height: f32) -> Response<'_, 'f> {
        let (id, rect, state): (Id, Rect, ItemState) = self.chartRect("bars", height);
        let theme: Theme = *self.theme();
        let pad: f32 = theme.spacing.sm;
        let label: f32 = self.measure(TextStyle::Small, "0").y;
        let area: Rect = Rect::new(rect.x + pad, rect.y + pad, rect.w - pad * 2.0, rect.h - label - pad * 3.0);

        backdrop(self.painter(), &theme, rect);

        let values: Option<(f64, f64)> = bounds(bars.iter().map(|(_, value)| *value));
        let (low, high): (f64, f64) = values.map_or((0.0, 1.0), |(low, high)| widened(low.min(0.0), high.max(0.0)));
        let slot: f32 = area.w / bars.len().max(1) as f32;
        let over: Option<usize> = state
            .m_pointer
            .filter(|_| state.m_hovered)
            .map(|pointer| ((rect.x + pointer.x - area.x) / slot).floor().max(0.0) as usize);
        let zero: f32 = level(0.0, (low, high), area);
        for (i, (name, value)) in bars.iter().enumerate() {
            let left: f32 = area.x + slot * i as f32 + slot * (1.0 - theme.style.chart.bar) * 0.5;
            let top: f32 = level(*value, (low, high), area);
            let bar: Rect = Rect::new(left, top.min(zero), slot * theme.style.chart.bar, (top - zero).abs());
            let lit: f32 = self.light(id.with(i), over == Some(i));
            let fill: Paint = theme.chrome(Control::TrackFill).m_normal;
            let bright: Color = self.color(Slot::AccentHover);
            let inks: [Color; 2] = [fill.m_fill, fill.m_foot].map(|ink| ink.lerp(bright, lit));
            self.painter().blended(bar, 0.0, 0.0, inks, Color::CLEAR);

            let shown: String = self.fit(Face::Sans, theme.fonts.small, name, slot);
            let width: f32 = self.measure(TextStyle::Small, &shown).x;
            let origin: Vec2 = Vec2::new(area.x + slot * (i as f32 + 0.5) - width * 0.5, area.bottom() + pad);
            let muted: Color = self.color(Slot::MutedText);
            self.painter().text(origin, Face::Sans, theme.fonts.small, &shown, muted);
        }

        if let Some((name, value)) = over.and_then(|index| bars.get(index)) {
            let at: Vec2 = Vec2::new(rect.x + state.m_pointer.map_or(0.0, |pointer| pointer.x), area.y);
            self.readout(at, &[reading(name, &number(*value))]);
        }
        self.add(state, super::Look::None).note(Role::Chart, "", false)
    }

    // one bar split by each part's share of the total, names show inside the parts wide enough for them
    pub fn shares(&mut self, parts: &[(&str, f64)], height: f32) -> Response<'_, 'f> {
        let (id, rect, state): (Id, Rect, ItemState) = self.chartRect("shares", height);
        let theme: Theme = *self.theme();
        backdrop(self.painter(), &theme, rect);

        let values: Vec<f64> = parts.iter().map(|(_, value)| value.max(0.0)).collect();
        let total: f64 = values.iter().sum();
        let spans: Vec<Rect> = split(&values, rect);
        let pointer: Option<Vec2> = state.m_pointer.filter(|_| state.m_hovered).map(|pointer| rect.pos() + pointer);
        let over: Option<usize> = pointer.and_then(|pointer| spans.iter().position(|part| part.contains(pointer)));
        for (i, (part, (name, _))) in spans.iter().zip(parts).enumerate() {
            let lit: f32 = self.light(id.with(i), over == Some(i));
            let base: Color = self.color(PART_INKS[i % PART_INKS.len()]);
            let ink: Color = base.lerp(self.color(Slot::AccentHover), lit);
            self.painter().rect(*part, ink);

            let measured: Vec2 = self.measure(TextStyle::SmallStrong, name);
            if measured.x > part.w - theme.spacing.sm * 2.0 {
                continue;
            }

            let text: Color = theme.clearInk(ink);
            self.painter().text(part.center() - measured * 0.5, Face::Bold, theme.fonts.small, name, text);
        }

        if let (Some(index), Some(pointer)) = (over, pointer)
            && total > 0.0
        {
            let share: f64 = values[index] / total * look::PERCENT;
            self.readout(Vec2::new(pointer.x, rect.y), &[reading(parts[index].0, &format!("{share:.1}%"))]);
        }
        self.add(state, super::Look::None).note(Role::Chart, "", false)
    }

    // the id, full width rect and hover state every chart starts from
    fn chartRect(&mut self, key: &str, height: f32) -> (Id, Rect, ItemState) {
        let id: Id = self.makeId(key);
        let width: f32 = self.available().w;
        let rect: Rect = self.place(Vec2::new(width, height));
        let state: ItemState = self.interact(id, rect, Sense::hover());
        (id, rect, state)
    }

    // grid lines at each step with the value at the left
    fn ticks(&mut self, area: Rect, left: f32, (low, high, step): (f64, f64, f64)) {
        let theme: Theme = *self.theme();
        let (line, muted): (Color, Color) = (self.color(Slot::Border), self.color(Slot::MutedText));
        let half: f32 = self.measure(TextStyle::Small, "0").y * 0.5;
        let count: usize = ((high - low) / step).round() as usize;
        for n in 0..=count {
            let value: f64 = low + step * n as f64;
            let y: f32 = level(value, (low, high), area);
            let painter: &mut Painter = self.painter();
            painter.hline(area.x, area.right(), y, theme.sizes.border, line);
            painter.text(Vec2::new(left, y - half), Face::Sans, theme.fonts.small, &number(value), muted);
        }
    }
}

fn backdrop(painter: &mut Painter, theme: &Theme, rect: Rect) {
    painter.roundRect(rect, theme.rounding.widget, theme.blockFill());
    painter.border(rect, theme.rounding.widget, theme.sizes.border, theme.blockEdge());

    if let Some(line) = theme.style.card.line {
        super::innerLine(painter, theme, rect, theme.rounding.widget, line.color(&theme.palette));
    }
}

fn reading(name: &str, value: &str) -> String {
    if name.is_empty() {
        value.to_string()
    } else {
        format!("{name}: {value}")
    }
}

// whole values without decimals, others to two places with trailing zeros dropped
fn number(value: f64) -> String {
    if value.fract() == 0.0 {
        return format!("{value:.0}");
    }

    let text: String = format!("{value:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

// the lowest and highest finite value, none when there is none
fn bounds(values: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    values.filter(|value| value.is_finite()).fold(None, |found, value| match found {
        Some((low, high)) => Some((f64::min(low, value), f64::max(high, value))),
        None => Some((value, value)),
    })
}

// a flat range opened by one either way so its line sits in the middle
fn widened(low: f64, high: f64) -> (f64, f64) {
    if high > low {
        (low, high)
    } else {
        (low - 1.0, high + 1.0)
    }
}

// the range rounded out to whole steps and the step, a step of 1, 2 or 5 times a power of ten
fn span(low: f64, high: f64) -> (f64, f64, f64) {
    let (low, high): (f64, f64) = widened(low, high);
    let rough: f64 = (high - low) / look::TICKS;
    let power: f64 = 10f64.powf(rough.log10().floor());
    let nice: f64 = NICE.iter().copied().find(|nice| nice * power >= rough).unwrap_or(1.0);
    let step: f64 = nice * power;
    ((low / step).floor() * step, (high / step).ceil() * step, step)
}

// the height in the area a value sits at
fn level(value: f64, (low, high): (f64, f64), area: Rect) -> f32 {
    area.bottom() - area.h * ((value - low) / (high - low)) as f32
}

// where the nth of count values lands, spread from the left edge to the right
fn point(n: usize, count: usize, value: f64, range: (f64, f64), area: Rect) -> Vec2 {
    let last: f32 = (count.max(2) - 1) as f32;
    Vec2::new(area.x + area.w * n as f32 / last, level(value, range, area))
}

// the index of the value nearest an x from the area's left edge
fn nearest(x: f32, width: f32, count: usize) -> usize {
    let last: f32 = (count.max(1) - 1) as f32;
    ((x / width.max(1.0)).clamp(0.0, 1.0) * last).round() as usize
}

// each value's part of the rect laid end to end, empty when nothing is above zero
fn split(values: &[f64], rect: Rect) -> Vec<Rect> {
    let total: f64 = values.iter().sum();
    if total <= 0.0 {
        return Vec::new();
    }

    let mut left: f32 = rect.x;
    values
        .iter()
        .map(|value| {
            let width: f32 = (value / total) as f32 * rect.w;
            let part: Rect = Rect::new(left, rect.y, width, rect.h);

            left += width;
            part
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spansRoundOutToNiceSteps() {
        assert_eq!(span(0.0, 9.0), (0.0, 10.0, 5.0));
        assert_eq!(span(3.0, 97.0), (0.0, 100.0, 50.0));
        assert_eq!(span(5.0, 5.0), (4.0, 6.0, 0.5));
    }

    #[test]
    fn numbersDropNeedlessDecimals() {
        assert_eq!(number(3.0), "3");
        assert_eq!(number(2.5), "2.5");
        assert_eq!(number(0.126), "0.13");
    }

    #[test]
    fn pointerPicksTheNearestValue() {
        assert_eq!(nearest(0.0, 100.0, 5), 0);
        assert_eq!(nearest(60.0, 100.0, 5), 2);
        assert_eq!(nearest(500.0, 100.0, 5), 4);
    }

    #[test]
    fn partsFillTheRectByShare() {
        let parts: Vec<Rect> = split(&[1.0, 3.0], Rect::new(0.0, 0.0, 40.0, 4.0));
        assert_eq!(parts[1], Rect::new(10.0, 0.0, 30.0, 4.0));

        assert!(split(&[0.0], Rect::new(0.0, 0.0, 40.0, 4.0)).is_empty());
    }
}
