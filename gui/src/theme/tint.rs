use super::{Palette, Slot};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use trellis_core::math::Color;

const PERCENT: f32 = 100.0;
const OPAQUE: u8 = u8::MAX;

// a colour in a style file, hex or a palette slot with an alpha such as "accent 50%"
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    Fixed([u8; 4]),
    Slot(Slot, u8),
    // slot moved by same step in each channel such as "accent -60"
    Step(Slot, i16),
}

impl Default for Tint {
    fn default() -> Self { Self::Fixed([0; 4]) }
}

impl Tint {
    pub fn color(self, palette: &Palette) -> Color {
        match self {
            Self::Fixed([r, g, b, a]) => {
                let [r, g, b, a]: [f32; 4] = [r, g, b, a].map(share);
                Color::rgba(r, g, b, a)
            }

            Self::Slot(slot, alpha) => palette.get(slot).faded(share(alpha)),
            Self::Step(slot, step) => stepped(palette.get(slot), f32::from(step) / f32::from(OPAQUE)),
        }
    }

    pub(crate) fn parse(text: &str) -> Option<Self> {
        if text.starts_with('#') {
            return Color::parseHex(text).map(|color| Self::Fixed(color.toRgba8()));
        }

        let Some((slot, alpha)) = text.split_once(' ') else {
            return Slot::parse(text).map(|slot| Self::Slot(slot, OPAQUE));
        };

        if alpha.starts_with(['+', '-']) {
            let step: i16 = alpha.parse().ok()?;
            let known: bool = step.unsigned_abs() <= u16::from(OPAQUE);
            return Slot::parse(slot).filter(|_| known).map(|slot| Self::Step(slot, step));
        }

        let alpha: f32 = alpha.trim().strip_suffix('%')?.parse().ok()?;
        if !(0.0..=PERCENT).contains(&alpha) {
            return None;
        }

        let alpha: u8 = (alpha / PERCENT * f32::from(OPAQUE)).round() as u8;
        Slot::parse(slot).map(|slot| Self::Slot(slot, alpha))
    }

    fn text(self) -> String {
        match self {
            Self::Fixed([r, g, b, OPAQUE]) => format!("#{r:02x}{g:02x}{b:02x}"),
            Self::Fixed([r, g, b, a]) => format!("#{r:02x}{g:02x}{b:02x}{a:02x}"),
            Self::Slot(slot, OPAQUE) => slot.key().to_string(),
            Self::Slot(slot, alpha) => format!("{} {:.1}%", slot.key(), share(alpha) * PERCENT),
            Self::Step(slot, step) => format!("{} {step:+}", slot.key()),
        }
    }
}

// every channel moved by a share of full
pub(crate) fn stepped(color: Color, by: f32) -> Color {
    let [r, g, b]: [f32; 3] = [color.m_r, color.m_g, color.m_b].map(|channel| (channel + by).clamp(0.0, 1.0));
    Color::rgba(r, g, b, color.m_a)
}

fn share(channel: u8) -> f32 { f32::from(channel) / f32::from(OPAQUE) }

impl Serialize for Tint {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.text())
    }
}

impl<'de> Deserialize<'de> for Tint {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text: String = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| D::Error::custom(format!("invalid colour `{text}`")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyAlphaSurvivesItsText() {
        for alpha in 0..=OPAQUE {
            let tint: Tint = Tint::Slot(Slot::Accent, alpha);
            assert_eq!(Tint::parse(&tint.text()), Some(tint), "{alpha}");
        }
        assert_eq!(Tint::parse("#0a141eff"), Some(Tint::Fixed([10, 20, 30, 255])));
        assert_eq!(Tint::parse("#0a141e80").map(Tint::text), Some("#0a141e80".to_string()));
    }

    #[test]
    fn badTextIsRefused() {
        for text in ["", "accents", "accent 120%", "accent 5", "#12", "accent fifty%"] {
            assert_eq!(Tint::parse(text), None, "{text}");
        }
    }

    #[test]
    fn aSlotFollowsThePalette() {
        let mut palette: Palette = Palette::new();
        palette.set(Slot::Accent, Color::hex(0x336699));

        let half: Color = Tint::Slot(Slot::Accent, 0).color(&palette);
        assert_eq!(half, Color::hex(0x336699).faded(0.0));
        assert_eq!(Tint::Slot(Slot::Accent, OPAQUE).color(&palette), Color::hex(0x336699));
    }
}
