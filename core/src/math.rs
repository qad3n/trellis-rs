use glam::Vec2;
use serde::{Deserialize, Serialize};

pub mod spring;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self { Self { x, y, w, h } }

    pub fn fromPosSize(pos: Vec2, size: Vec2) -> Self { Self::new(pos.x, pos.y, size.x, size.y) }

    pub fn centered(center: Vec2, size: Vec2) -> Self {
        Self::new(center.x - size.x * 0.5, center.y - size.y * 0.5, size.x, size.y)
    }

    pub fn pos(&self) -> Vec2 { Vec2::new(self.x, self.y) }

    pub fn size(&self) -> Vec2 { Vec2::new(self.w, self.h) }

    pub fn right(&self) -> f32 { self.x + self.w }

    pub fn bottom(&self) -> f32 { self.y + self.h }

    pub fn center(&self) -> Vec2 { Vec2::new(self.x + self.w * 0.5, self.y + self.h * 0.5) }

    pub fn contains(&self, point: Vec2) -> bool {
        point.x >= self.x && point.y >= self.y && point.x < self.right() && point.y < self.bottom()
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.x < other.right() && other.x < self.right() && self.y < other.bottom() && other.y < self.bottom()
    }

    pub fn intersection(&self, other: &Self) -> Self {
        let left: f32 = self.x.max(other.x);
        let top: f32 = self.y.max(other.y);
        let right: f32 = self.right().min(other.right());
        let bottom: f32 = self.bottom().min(other.bottom());
        Self::new(left, top, (right - left).max(0.0), (bottom - top).max(0.0))
    }

    pub fn encloses(&self, other: &Self) -> bool {
        other.x >= self.x && other.y >= self.y && other.right() <= self.right() && other.bottom() <= self.bottom()
    }

    pub fn union(&self, other: &Self) -> Self {
        let left: f32 = self.x.min(other.x);
        let top: f32 = self.y.min(other.y);
        Self::new(left, top, self.right().max(other.right()) - left, self.bottom().max(other.bottom()) - top)
    }

    pub fn overlapArea(&self, other: &Self) -> f32 {
        let width: f32 = self.right().min(other.right()) - self.x.max(other.x);
        let height: f32 = self.bottom().min(other.bottom()) - self.y.max(other.y);
        width.max(0.0) * height.max(0.0)
    }

    pub fn keptInside(&self, bounds: &Self) -> Self {
        Self::new(
            self.x.min(bounds.right() - self.w).max(bounds.x),
            self.y.min(bounds.bottom() - self.h).max(bounds.y),
            self.w,
            self.h,
        )
    }

    pub fn translated(&self, offset: Vec2) -> Self { Self::new(self.x + offset.x, self.y + offset.y, self.w, self.h) }

    pub fn inset(&self, amount: f32) -> Self {
        Self::new(self.x + amount, self.y + amount, (self.w - amount * 2.0).max(0.0), (self.h - amount * 2.0).max(0.0))
    }

    pub fn splitTop(&self, height: f32) -> (Self, Self) {
        let topHeight: f32 = height.min(self.h);
        (
            Self::new(self.x, self.y, self.w, topHeight),
            Self::new(self.x, self.y + topHeight, self.w, self.h - topHeight),
        )
    }

    pub fn splitBottom(&self, height: f32) -> (Self, Self) { self.splitTop(self.h - height) }

    pub fn splitLeft(&self, width: f32) -> (Self, Self) {
        let leftWidth: f32 = width.min(self.w);
        (
            Self::new(self.x, self.y, leftWidth, self.h),
            Self::new(self.x + leftWidth, self.y, self.w - leftWidth, self.h),
        )
    }

    pub fn snapped(&self) -> Self { Self::new(self.x.round(), self.y.round(), self.w.round(), self.h.round()) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub m_r: f32,
    pub m_g: f32,
    pub m_b: f32,
    pub m_a: f32,
}

impl Default for Color {
    fn default() -> Self { Self::WHITE }
}

impl Color {
    pub const WHITE: Self = Self::rgba(1.0, 1.0, 1.0, 1.0);
    pub const BLACK: Self = Self::rgba(0.0, 0.0, 0.0, 1.0);

    const CHANNEL_MAX: f32 = 255.0;
    // rec 601 luma weights
    const LUMA: [f32; 3] = [0.299, 0.587, 0.114];

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self { Self { m_r: r, m_g: g, m_b: b, m_a: a } }

    pub const fn hex(rgb: u32) -> Self {
        Self::rgba(
            ((rgb >> 16) & 0xFF) as f32 / Self::CHANNEL_MAX,
            ((rgb >> 8) & 0xFF) as f32 / Self::CHANNEL_MAX,
            (rgb & 0xFF) as f32 / Self::CHANNEL_MAX,
            1.0,
        )
    }

    pub const fn withAlpha(self, a: f32) -> Self { Self::rgba(self.m_r, self.m_g, self.m_b, a) }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        Self::rgba(
            lerp(self.m_r, other.m_r, t),
            lerp(self.m_g, other.m_g, t),
            lerp(self.m_b, other.m_b, t),
            lerp(self.m_a, other.m_a, t),
        )
    }

    pub fn luma(self) -> f32 {
        let [red, green, blue]: [f32; 3] = Self::LUMA;
        self.m_r * red + self.m_g * green + self.m_b * blue
    }

    pub fn scaled(self, factor: f32) -> Self {
        Self::rgba(self.m_r * factor, self.m_g * factor, self.m_b * factor, self.m_a)
    }

    pub fn toRgba8(self) -> [u8; 4] {
        [channelToU8(self.m_r), channelToU8(self.m_g), channelToU8(self.m_b), channelToU8(self.m_a)]
    }

    pub fn parseHex(text: &str) -> Option<Self> {
        let digits: &str = text.strip_prefix(HEX_PREFIX).unwrap_or(text);
        let value: u32 = u32::from_str_radix(digits, 16).ok()?;
        match digits.len() {
            RGB_HEX_DIGITS => Some(Self::hex(value)),

            RGBA_HEX_DIGITS => {
                Some(Self::hex(value >> BITS_PER_CHANNEL).withAlpha((value & 0xFF) as f32 / Self::CHANNEL_MAX))
            }

            _ => None,
        }
    }

    // hue in turns so 0.5 is cyan, saturation and value in 0 to 1
    pub fn toHsv(self) -> (f32, f32, f32) {
        let high: f32 = self.m_r.max(self.m_g).max(self.m_b);
        let low: f32 = self.m_r.min(self.m_g).min(self.m_b);
        let span: f32 = high - low;
        let saturation: f32 = if high > 0.0 { span / high } else { 0.0 };
        if span <= 0.0 {
            return (0.0, saturation, high);
        }

        let sixths: f32 = if high == self.m_r {
            ((self.m_g - self.m_b) / span).rem_euclid(HUE_SIXTHS)
        } else if high == self.m_g {
            (self.m_b - self.m_r) / span + 2.0
        } else {
            (self.m_r - self.m_g) / span + 4.0
        };
        (sixths / HUE_SIXTHS, saturation, high)
    }

    pub fn fromHsv(hue: f32, saturation: f32, value: f32, alpha: f32) -> Self {
        let sixths: f32 = hue.rem_euclid(1.0) * HUE_SIXTHS;
        let chroma: f32 = value * saturation;
        let second: f32 = chroma * (1.0 - ((sixths % 2.0) - 1.0).abs());
        let low: f32 = value - chroma;
        let (r, g, b): (f32, f32, f32) = match sixths as u32 {
            0 => (chroma, second, 0.0),
            1 => (second, chroma, 0.0),
            2 => (0.0, chroma, second),
            3 => (0.0, second, chroma),
            4 => (second, 0.0, chroma),
            _ => (chroma, 0.0, second),
        };
        Self::rgba(r + low, g + low, b + low, alpha)
    }

    // moves saturation and value by the given amounts and keeps hue and alpha
    pub fn shifted(self, saturation: f32, value: f32) -> Self {
        let (hue, oldSaturation, oldValue): (f32, f32, f32) = self.toHsv();
        // a grey has no hue so it gains none and stays grey
        let shift: f32 = if oldSaturation > 0.0 { saturation } else { 0.0 };
        Self::fromHsv(hue, (oldSaturation + shift).clamp(0.0, 1.0), (oldValue + value).clamp(0.0, 1.0), self.m_a)
    }

    fn toHex(self) -> String {
        let [r, g, b, a]: [u8; 4] = self.toRgba8();
        format!("{HEX_PREFIX}{r:02x}{g:02x}{b:02x}{a:02x}")
    }
}

const HEX_PREFIX: char = '#';
const HUE_SIXTHS: f32 = 6.0;
const RGB_HEX_DIGITS: usize = 6;
const RGBA_HEX_DIGITS: usize = 8;
const BITS_PER_CHANNEL: u32 = 8;

impl Serialize for Color {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.toHex())
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text: String = String::deserialize(deserializer)?;
        Self::parseHex(&text).ok_or_else(|| serde::de::Error::custom(format!("invalid hex color {text}")))
    }
}

fn channelToU8(value: f32) -> u8 { (value.clamp(0.0, 1.0) * Color::CHANNEL_MAX).round() as u8 }

pub fn lerp(a: f32, b: f32, t: f32) -> f32 { a + (b - a) * t }

pub fn easeOut(t: f32) -> f32 {
    let left: f32 = 1.0 - t.clamp(0.0, 1.0);
    1.0 - left * left
}

pub fn smoothstep(t: f32) -> f32 { t * t * (3.0 - 2.0 * t) }

pub fn shortestTurns(from: f32, to: f32) -> f32 { (to - from + 0.5).rem_euclid(1.0) - 0.5 }

// places a value inside the window that starts at start and repeats every span
pub fn wrapFrom(value: f32, start: f32, span: f32) -> f32 { start + (value - start).rem_euclid(span) }

// rises from 0 to 1 and back once per period of seconds
pub fn timeWave(seconds: f64, period: f64) -> f32 {
    let turn: f32 = (seconds / period).fract() as f32;
    0.5 - 0.5 * (turn * std::f32::consts::TAU).cos()
}

pub fn inverseLerp(a: f32, b: f32, value: f32) -> f32 { ((value - a) / (b - a)).clamp(0.0, 1.0) }

pub fn approach(current: f32, target: f32, maxDelta: f32) -> f32 {
    if current < target {
        (current + maxDelta).min(target)
    } else {
        (current - maxDelta).max(target)
    }
}

// steps a vector straight toward its target by at most the given length
pub fn approachVec(current: Vec2, target: Vec2, maxDelta: f32) -> Vec2 {
    let gap: Vec2 = target - current;
    let length: f32 = gap.length();
    if length <= maxDelta || length <= f32::EPSILON {
        target
    } else {
        current + gap / length * maxDelta
    }
}

const MAX_ARC_SEGMENTS: usize = 512;

// chords an arc needs so none strays more than the max error from the curve, as imgui does
pub fn arcSegments(radius: f32, sweep: f32, maxError: f32) -> usize {
    if radius <= 0.0 || maxError <= 0.0 {
        return 1;
    }

    let error: f32 = maxError.min(radius);
    let step: f32 = 2.0 * (1.0 - error / radius).acos();
    ((sweep.abs() / step).ceil() as usize).clamp(1, MAX_ARC_SEGMENTS)
}

// points along an arc from start turning by sweep, angles in radians with y down
pub fn arcPoints(center: Vec2, radius: f32, start: f32, sweep: f32, maxError: f32) -> Vec<Vec2> {
    let segments: usize = arcSegments(radius, sweep, maxError);
    let step: f32 = sweep / segments as f32;
    (0..=segments).map(|index| center + Vec2::from_angle(start + step * index as f32) * radius).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectContainsIsHalfOpen() {
        let rect: Rect = Rect::new(0.0, 0.0, 10.0, 10.0);
        assert!(rect.contains(Vec2::new(0.0, 0.0)));
        assert!(!rect.contains(Vec2::new(10.0, 5.0)));
    }

    #[test]
    fn parseHexReadsAlpha() {
        assert_eq!(Color::parseHex("#ff000080").map(super::Color::toRgba8), Some([255, 0, 0, 128]));
        assert_eq!(Color::parseHex("00ff00").map(super::Color::toRgba8), Some([0, 255, 0, 255]));

        assert!(Color::parseHex("#12").is_none());
    }

    #[test]
    fn colorHexRoundTrips() {
        assert_eq!(Color::hex(0x336699).toRgba8(), [0x33, 0x66, 0x99, 0xFF]);
    }

    #[test]
    fn hsvRoundTripsPrimariesAndGreys() {
        for color in [Color::hex(0x00AAFF), Color::hex(0xE05555), Color::hex(0x4CAF50), Color::hex(0x303030)] {
            let (hue, saturation, value): (f32, f32, f32) = color.toHsv();
            assert_eq!(Color::fromHsv(hue, saturation, value, 1.0).toRgba8(), color.toRgba8());
        }
        assert_eq!(Color::hex(0x303030).toHsv().1, 0.0);
    }

    #[test]
    fn shiftingAGreyOnlyMovesItsValue() {
        let lighter: Color = Color::hex(0x303030).shifted(-0.2, 0.04);
        assert_eq!(lighter.toRgba8(), Color::hex(0x3A3A3A).toRgba8());
    }

    #[test]
    fn arcsTakeMoreChordsAsTheyGrowAndStayOnTheCircle() {
        let small: usize = arcSegments(4.0, std::f32::consts::TAU, 0.3);
        let large: usize = arcSegments(100.0, std::f32::consts::TAU, 0.3);
        assert!(small >= 4 && large > small);

        assert_eq!(arcSegments(0.0, 1.0, 0.3), 1);

        let points: Vec<Vec2> = arcPoints(Vec2::ZERO, 10.0, 0.0, std::f32::consts::PI, 0.3);
        assert!(points.iter().all(|point| (point.length() - 10.0).abs() < 0.001));
        assert!((points[points.len() - 1] - Vec2::new(-10.0, 0.0)).length() < 0.001);
    }
}
