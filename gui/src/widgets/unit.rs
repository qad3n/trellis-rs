use super::number::Number;
use std::ops::RangeInclusive;

mod limits {
    pub const MAGNITUDE: f64 = 1000000.0;
    pub const FLOOR: f64 = 0.0001;
}

const DIVISIONS: f64 = 200.0;
const TEN: f64 = 10.0;
const WHOLE_SLACK: f64 = 0.0001;
const MAX_DECIMALS: usize = 4;
const DISTANCE_STEP: f64 = 50.0;
const NO_LIMIT: &str = "No Limit";

// the step a range takes while its raw step is under the bound
struct StepRow {
    m_below: f64,
    m_step: f64,
}

const STEPS: [StepRow; 5] = [
    StepRow { m_below: 0.001, m_step: 0.001 },
    StepRow { m_below: 0.01, m_step: 0.01 },
    StepRow { m_below: 0.1, m_step: 0.05 },
    StepRow { m_below: 1.0, m_step: 0.1 },
    StepRow { m_below: 10.0, m_step: 1.0 },
];

// what a slider value counts, written after it
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit<'a> {
    #[default]
    Plain,
    Factor,
    Pixels,
    Metres,
    Percent,
    Custom(&'a str),
    // the whole text in place of the number
    Shown(&'a str),
    // whole metres where the maximum means no limit
    Distance,
}

impl<'a> Unit<'a> {
    fn suffix(self) -> &'a str {
        match self {
            Self::Plain | Self::Shown(_) => "",
            Self::Factor => "x",
            Self::Pixels => "px",
            Self::Metres | Self::Distance => "m",
            Self::Percent => "%",
            Self::Custom(text) => text,
        }
    }
}

// the range, step and unit of a slider row
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Gauge<'a> {
    pub(crate) m_min: f64,
    pub(crate) m_max: f64,
    pub(crate) m_step: f64,
    m_unit: Unit<'a>,
}

impl<'a> Gauge<'a> {
    // no step picks one that suits the range and the unit
    pub(crate) fn new<T: Number>(range: &RangeInclusive<T>, step: Option<T>, unit: Unit<'a>) -> Self {
        let (min, max): (f64, f64) = (range.start().toF64(), range.end().toF64());
        let picked: f64 = match unit {
            Unit::Distance => DISTANCE_STEP,
            Unit::Percent => 1.0,
            _ if !T::DECIMAL => 1.0,
            _ => autoStep(min, max),
        };
        let step: f64 = step.map(T::toF64).filter(|step| *step > 0.0).unwrap_or(picked);
        Self { m_min: min, m_max: max, m_step: step, m_unit: unit }
    }

    pub(crate) fn outside(&self, value: f64) -> bool { value < self.m_min || value > self.m_max }

    pub(crate) fn clamp(&self, value: f64) -> f64 { value.min(self.m_max).max(self.m_min) }

    pub(crate) fn ratio(&self, value: f64) -> f32 {
        trellis_core::math::inverseLerp(self.m_min as f32, self.m_max as f32, value as f32)
    }

    pub(crate) fn steps(&self) -> f64 { (self.m_max - self.m_min) / self.m_step }

    // the stepped value at a share of the range
    pub(crate) fn at(&self, ratio: f32) -> f64 { self.snap(self.m_min + f64::from(ratio) * (self.m_max - self.m_min)) }

    // the nearest whole count of steps inside the range
    pub(crate) fn snap(&self, value: f64) -> f64 { self.clamp((value / self.m_step).round_ties_even() * self.m_step) }

    pub(crate) fn text(&self, value: f64) -> String {
        if self.m_unit == Unit::Distance && value >= self.m_max {
            return NO_LIMIT.to_string();
        }

        if let Unit::Shown(text) = self.m_unit {
            return text.to_string();
        }

        let places: usize = match self.m_unit {
            Unit::Distance | Unit::Percent => 0,
            _ => decimals(self.m_step),
        };
        let shown: f64 = quantize(value, places);
        let suffix: &str = self.m_unit.suffix();
        format!("{shown:.places$}{suffix}")
    }

    // typed text as a value that may lie outside the range, none when it is no number
    pub(crate) fn parse(&self, text: &str) -> Option<f64> {
        let typed: f64 = text.trim().parse::<f64>().ok().filter(|value| value.is_finite())?;
        let bounded: f64 = typed.clamp(-limits::MAGNITUDE, limits::MAGNITUDE);
        if self.m_min < 0.0 {
            return Some(bounded);
        }
        Some(bounded.max(limits::FLOOR.min(self.m_min)))
    }
}

fn autoStep(min: f64, max: f64) -> f64 {
    let range: f64 = max - min;
    if range <= 0.0 {
        return 1.0;
    }

    let raw: f64 = range / DIVISIONS;
    STEPS.iter().find(|row| raw < row.m_below).map_or_else(|| raw.round_ties_even(), |row| row.m_step)
}

// the decimals that show every step apart
fn decimals(step: f64) -> usize {
    let whole = |places: &usize| {
        let scaled: f64 = step * TEN.powi(*places as i32);
        (scaled - scaled.round()).abs() < WHOLE_SLACK
    };
    (0..MAX_DECIMALS).find(whole).unwrap_or(MAX_DECIMALS)
}

// halves round away from zero and never leave a negative zero
fn quantize(value: f64, places: usize) -> f64 {
    let scale: f64 = TEN.powi(places as i32);
    (value * scale).round() / scale + 0.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gauge(min: f32, max: f32, step: Option<f32>, unit: Unit<'_>) -> Gauge<'_> {
        Gauge::new(&(min..=max), step, unit)
    }

    #[test]
    fn stepsFollowTheRange() {
        assert_eq!(autoStep(0.0, 0.1), 0.001);
        assert_eq!(autoStep(0.0, 1.0), 0.01);
        assert_eq!(autoStep(0.0, 10.0), 0.05);
        assert_eq!(autoStep(0.0, 100.0), 0.1);
        assert_eq!(autoStep(0.0, 1000.0), 1.0);
        assert_eq!(autoStep(0.0, 5000.0), 25.0);
        assert_eq!(autoStep(5.0, 5.0), 1.0);
    }

    #[test]
    fn unitsAndWholeNumbersPickTheirOwnStep() {
        assert_eq!(gauge(0.0, 1000.0, None, Unit::Distance).m_step, 50.0);
        assert_eq!(gauge(0.0, 100.0, None, Unit::Percent).m_step, 1.0);
        assert_eq!(gauge(0.0, 100.0, Some(5.0), Unit::Percent).m_step, 5.0);
        assert_eq!(Gauge::new(&(0..=10), None, Unit::Plain).m_step, 1.0);
    }

    #[test]
    fn decimalsStopAtFour() {
        assert_eq!(decimals(50.0), 0);
        assert_eq!(decimals(0.1), 1);
        assert_eq!(decimals(0.05), 2);
        assert_eq!(decimals(0.001), 3);
        assert_eq!(decimals(0.00025), MAX_DECIMALS);
    }

    #[test]
    fn valuesSnapToStepsCountedFromZero() {
        let odd: Gauge<'_> = gauge(1.0, 10.0, Some(2.0), Unit::Plain);
        assert_eq!(odd.snap(7.4), 8.0);
        assert_eq!(odd.snap(0.0), 1.0);
        assert_eq!(odd.snap(40.0), 10.0);
        assert_eq!(odd.snap(5.0), 4.0);
        assert_eq!(gauge(0.0, 4.0, Some(1.0), Unit::Plain).at(0.5), 2.0);
    }

    #[test]
    fn valuesReadWithTheirUnit() {
        assert_eq!(gauge(0.5, 4.0, None, Unit::Factor).text(1.25), "1.25x");
        assert_eq!(gauge(0.0, 100.0, None, Unit::Percent).text(42.4), "42%");
        assert_eq!(gauge(0.0, 9.0, Some(1.0), Unit::Custom(" turns/s")).text(2.5), "3 turns/s");
        assert_eq!(gauge(-1.0, 1.0, Some(1.0), Unit::Pixels).text(-0.2), "0px");
    }

    #[test]
    fn theFarthestDistanceHasNoLimit() {
        let far: Gauge<'_> = gauge(0.0, 1000.0, None, Unit::Distance);
        assert_eq!(far.text(950.0), "950m");
        assert_eq!(far.text(1000.0), "No Limit");
    }

    #[test]
    fn typedValuesMayLeaveTheRangeButNotItsSign() {
        let above: Gauge<'_> = gauge(0.5, 4.0, None, Unit::Factor);
        assert_eq!(above.parse(" 9 "), Some(9.0));
        assert_eq!(above.parse("-3"), Some(limits::FLOOR));
        assert_eq!(above.parse("1e9"), Some(limits::MAGNITUDE));
        assert_eq!(above.parse("nan"), None);
        assert_eq!(above.parse("inf"), None);
        assert_eq!(above.parse("two"), None);
        assert_eq!(gauge(0.0, 4.0, None, Unit::Plain).parse("-3"), Some(0.0));
        assert_eq!(gauge(-1.0, 4.0, None, Unit::Plain).parse("-3"), Some(-3.0));

        assert!(above.outside(9.0) && !above.outside(4.0));
    }
}
