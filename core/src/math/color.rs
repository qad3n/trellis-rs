use super::lerp;
use serde::{Deserialize, Serialize};

const HEX_PREFIX: char = '#';
const RGB_HEX_DIGITS: usize = 6;
const RGBA_HEX_DIGITS: usize = 8;
const BITS_PER_CHANNEL: u32 = 8;
const HUE_SECTORS: f32 = 6.0;

mod srgb {
    pub const GAMMA_CUTOFF: f32 = 0.04045;
    pub const LINEAR_SLOPE: f32 = 12.92;
    pub const OFFSET: f32 = 0.055;
    pub const OFFSET_SCALE: f32 = 1.055;
    pub const GAMMA: f32 = 2.4;
    pub const HDR_GAMMA: f32 = 2.2;
}

mod luminance {
    pub const WEIGHTS: [f32; 3] = [0.2126, 0.7152, 0.0722];
    pub const SOLVE_STEPS: u32 = 12;
    pub const SATURATION_DECAY: f32 = 0.5;
    pub const MIN_SATURATION: f32 = 0.01;
    // wcag flare term
    pub const FLARE: f32 = 0.05;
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
    pub const CLEAR: Self = Self::rgba(0.0, 0.0, 0.0, 0.0);

    const CHANNEL_MAX: f32 = 255.0;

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

    // the same colour with its alpha scaled
    pub const fn faded(self, share: f32) -> Self { self.withAlpha(self.m_a * share) }

    pub fn lerp(self, other: Self, t: f32) -> Self { self.mixed(other, t.clamp(0.0, 1.0)) }

    // a share outside 0 to 1 pushes past either end
    pub fn lerpUnclamped(self, other: Self, t: f32) -> Self { self.mixed(other, t).clamped() }

    // a clear end only fades the other
    pub fn lerpVisible(self, other: Self, t: f32) -> Self {
        let t: f32 = t.clamp(0.0, 1.0);
        if self.m_a <= 0.0 {
            return other.faded(t);
        }

        if other.m_a <= 0.0 {
            return self.faded(1.0 - t);
        }

        self.mixed(other, t)
    }

    fn mixed(self, other: Self, t: f32) -> Self {
        Self::rgba(
            lerp(self.m_r, other.m_r, t),
            lerp(self.m_g, other.m_g, t),
            lerp(self.m_b, other.m_b, t),
            lerp(self.m_a, other.m_a, t),
        )
    }

    fn clamped(self) -> Self {
        Self::rgba(
            self.m_r.clamp(0.0, 1.0),
            self.m_g.clamp(0.0, 1.0),
            self.m_b.clamp(0.0, 1.0),
            self.m_a.clamp(0.0, 1.0),
        )
    }

    // this colour blended on top of another
    pub fn over(self, bottom: Self) -> Self {
        let below: f32 = bottom.m_a * (1.0 - self.m_a);
        let alpha: f32 = self.m_a + below;
        if alpha <= 0.0 {
            return Self::CLEAR;
        }

        let inverse: f32 = 1.0 / alpha;
        let channel = |top: f32, bottom: f32| (top * self.m_a + bottom * below) * inverse;
        Self::rgba(channel(self.m_r, bottom.m_r), channel(self.m_g, bottom.m_g), channel(self.m_b, bottom.m_b), alpha)
    }

    pub fn scaled(self, factor: f32) -> Self {
        Self::rgba(self.m_r * factor, self.m_g * factor, self.m_b * factor, self.m_a)
    }

    // wcag relative luminance
    pub fn luminance(self) -> f32 {
        let [red, green, blue]: [f32; 3] = luminance::WEIGHTS;
        red * linear(self.m_r) + green * linear(self.m_g) + blue * linear(self.m_b)
    }

    pub fn contrast(self, other: Self) -> f32 {
        let (mine, theirs): (f32, f32) = (self.luminance(), other.luminance());
        (mine.max(theirs) + luminance::FLARE) / (mine.min(theirs) + luminance::FLARE)
    }

    // the least alpha that reads at a contrast ratio
    pub fn contrastAlpha(self, bottom: Self, ratio: f32) -> f32 {
        let bottom: Self = bottom.withAlpha(1.0);
        solve(|alpha| self.withAlpha(alpha).over(bottom).contrast(bottom) < ratio)
    }

    // the hue at the value that reaches a luminance
    pub fn atLuminance(hue: f32, saturation: f32, target: f32, alpha: f32) -> Self {
        let mut usable: f32 = saturation;
        while usable > 0.0 && Self::fromHsv(hue, usable, 1.0, alpha).luminance() < target {
            usable *= luminance::SATURATION_DECAY;
            if usable < luminance::MIN_SATURATION {
                usable = 0.0;
            }
        }

        let value: f32 = solve(|value| Self::fromHsv(hue, usable, value, alpha).luminance() < target);
        Self::fromHsv(hue, usable, value, alpha)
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
        let high: f32 = self.m_r.max(self.m_g.max(self.m_b));
        let low: f32 = self.m_r.min(self.m_g.min(self.m_b));
        let span: f32 = high - low;
        if span <= 0.0 || high <= 0.0 {
            return (0.0, 0.0, high);
        }

        let hue: f32 = if high == self.m_r {
            (self.m_g - self.m_b) / span / HUE_SECTORS
        } else if high == self.m_g {
            (2.0 + (self.m_b - self.m_r) / span) / HUE_SECTORS
        } else {
            (4.0 + (self.m_r - self.m_g) / span) / HUE_SECTORS
        };
        (if hue < 0.0 { hue + 1.0 } else { hue }, span / high, high)
    }

    pub fn fromHsv(hue: f32, saturation: f32, value: f32, alpha: f32) -> Self {
        if saturation == 0.0 {
            return Self::rgba(value, value, value, alpha);
        }

        let scaled: f32 = hue * HUE_SECTORS;
        let sector: f32 = scaled.floor();
        let fraction: f32 = scaled - sector;
        let bottom: f32 = value * (1.0 - saturation);
        let falling: f32 = value * (1.0 - saturation * fraction);
        let rising: f32 = value * (1.0 - saturation * (1.0 - fraction));
        let (r, g, b): (f32, f32, f32) = match sector as i32 {
            0 | 6 => (value, rising, bottom),
            1 => (falling, value, bottom),
            2 => (bottom, value, rising),
            3 => (bottom, falling, value),
            4 => (rising, bottom, value),
            _ => (value, bottom, falling),
        };
        Self::rgba(r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), b.clamp(0.0, 1.0), alpha)
    }

    // an opaque shade, more saturation scales with what is there so greys stay grey
    pub fn shifted(self, saturation: f32, value: f32) -> Self {
        let (hue, oldSaturation, oldValue): (f32, f32, f32) = self.toHsv();
        let shift: f32 = if saturation > 0.0 {
            saturation * oldSaturation
        } else {
            saturation
        };
        Self::fromHsv(hue, (oldSaturation + shift).clamp(0.0, 1.0), (oldValue + value).clamp(0.0, 1.0), 1.0)
    }

    fn toHex(self) -> String {
        let [r, g, b, a]: [u8; 4] = self.toRgba8();
        format!("{HEX_PREFIX}{r:02x}{g:02x}{b:02x}{a:02x}")
    }
}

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

fn channelToU8(value: f32) -> u8 { (value.clamp(0.0, 1.0) * Color::CHANNEL_MAX).round_ties_even() as u8 }

fn linear(channel: f32) -> f32 {
    if channel <= srgb::GAMMA_CUTOFF {
        return channel / srgb::LINEAR_SLOPE;
    }

    if channel < 1.0 {
        return ((channel + srgb::OFFSET) / srgb::OFFSET_SCALE).powf(srgb::GAMMA);
    }

    channel.powf(srgb::HDR_GAMMA)
}

// the least value in 0 to 1 no longer short
fn solve(short: impl Fn(f32) -> bool) -> f32 {
    let (mut low, mut high): (f32, f32) = (0.0, 1.0);
    for _ in 0..luminance::SOLVE_STEPS {
        let mid: f32 = (low + high) * 0.5;
        if short(mid) {
            low = mid;
        } else {
            high = mid;
        }
    }
    high
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
