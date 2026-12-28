use serde::de::Error as _;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use trellis_core::math::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot {
    Window,
    TitleBar,
    Panel,
    Container,
    Widget,
    WidgetHover,
    WidgetPressed,
    Border,
    Text,
    MutedText,
    Accent,
    AccentHover,
    Selection,
    Positive,
    Warning,
    Danger,
}

// how far a derived state moves from its base colour in hsv
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Hover,
    Pressed,
}

struct ShadeRow {
    m_shade: Shade,
    m_saturation: f32,
    m_value: f32,
}

const SHADES: [ShadeRow; 2] = [
    ShadeRow { m_shade: Shade::Hover, m_saturation: -0.15, m_value: 0.04 },
    ShadeRow { m_shade: Shade::Pressed, m_saturation: 0.05, m_value: -0.04 },
];

struct SlotRow {
    m_slot: Slot,
    m_key: &'static str,
    m_color: Color,
    m_from: Option<(Slot, Shade)>,
}

const fn base(slot: Slot, key: &'static str, color: Color) -> SlotRow {
    SlotRow { m_slot: slot, m_key: key, m_color: color, m_from: None }
}

const fn derived(slot: Slot, key: &'static str, from: Slot, shade: Shade) -> SlotRow {
    SlotRow { m_slot: slot, m_key: key, m_color: Color::BLACK, m_from: Some((from, shade)) }
}

// the trellis look, greys from window to widget with a blue accent
mod colors {
    use trellis_core::math::Color;

    pub const WINDOW: Color = Color::hex(0x1B1B1B);
    pub const TITLE_BAR: Color = Color::hex(0x141414);
    pub const PANEL: Color = Color::hex(0x202020);
    pub const CONTAINER: Color = Color::hex(0x262626);
    pub const WIDGET: Color = Color::hex(0x303030);
    pub const BORDER: Color = Color::hex(0x0D0D0D);
    pub const TEXT: Color = Color::hex(0xECECEC);
    pub const MUTED_TEXT: Color = Color::hex(0x9E9E9E);
    pub const ACCENT: Color = Color::hex(0x00AAFF);
    pub const POSITIVE: Color = Color::hex(0x4CAF50);
    pub const WARNING: Color = Color::hex(0xD4A017);
    pub const DANGER: Color = Color::hex(0xE05555);
}

// 35 percent on a whole byte, so a saved theme reads back the same colour
const SELECTION_ALPHA: f32 = 89.0 / 255.0;

// enum order, so a slot indexes its own row
const SLOTS: [SlotRow; 16] = [
    base(Slot::Window, "window", colors::WINDOW),
    base(Slot::TitleBar, "title_bar", colors::TITLE_BAR),
    base(Slot::Panel, "panel", colors::PANEL),
    base(Slot::Container, "container", colors::CONTAINER),
    base(Slot::Widget, "widget", colors::WIDGET),
    derived(Slot::WidgetHover, "widget_hover", Slot::Widget, Shade::Hover),
    derived(Slot::WidgetPressed, "widget_pressed", Slot::Widget, Shade::Pressed),
    base(Slot::Border, "border", colors::BORDER),
    base(Slot::Text, "text", colors::TEXT),
    base(Slot::MutedText, "muted_text", colors::MUTED_TEXT),
    base(Slot::Accent, "accent", colors::ACCENT),
    derived(Slot::AccentHover, "accent_hover", Slot::Accent, Shade::Hover),
    base(Slot::Selection, "selection", colors::ACCENT.withAlpha(SELECTION_ALPHA)),
    base(Slot::Positive, "positive", colors::POSITIVE),
    base(Slot::Warning, "warning", colors::WARNING),
    base(Slot::Danger, "danger", colors::DANGER),
];

impl Slot {
    pub fn key(self) -> &'static str { SLOTS[self as usize].m_key }

    pub fn parse(key: &str) -> Option<Self> { SLOTS.iter().find(|row| row.m_key == key).map(|row| row.m_slot) }

    pub fn derived(self) -> bool { SLOTS[self as usize].m_from.is_some() }

    // every slot in palette order
    pub fn all() -> impl Iterator<Item = Self> { SLOTS.iter().map(|row| row.m_slot) }
}

pub fn shade(color: Color, shade: Shade) -> Color {
    match SHADES.iter().find(|row| row.m_shade == shade) {
        Some(row) => color.shifted(row.m_saturation, row.m_value),
        None => color,
    }
}

// one colour per slot where derived slots follow their base unless a theme sets them
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    m_colors: [Color; SLOTS.len()],
    m_explicit: [bool; SLOTS.len()],
}

impl Palette {
    pub fn new() -> Self {
        let mut palette: Self =
            Self { m_colors: SLOTS.map(|row| row.m_color), m_explicit: SLOTS.map(|row| row.m_from.is_none()) };
        palette.derive();
        palette
    }

    pub fn get(&self, slot: Slot) -> Color { self.m_colors[slot as usize] }

    pub fn set(&mut self, slot: Slot, color: Color) {
        self.m_colors[slot as usize] = color;
        self.m_explicit[slot as usize] = true;

        self.derive();
    }

    // drops a derived slot override so it follows its base again
    pub fn reset(&mut self, slot: Slot) {
        if !slot.derived() {
            self.m_colors[slot as usize] = SLOTS[slot as usize].m_color;
            return;
        }

        self.m_explicit[slot as usize] = false;

        self.derive();
    }

    fn derive(&mut self) {
        for row in &SLOTS {
            let Some((from, how)) = row.m_from else {
                continue;
            };

            if !self.m_explicit[row.m_slot as usize] {
                self.m_colors[row.m_slot as usize] = shade(self.get(from), how);
            }
        }
    }
}

impl Default for Palette {
    fn default() -> Self { Self::new() }
}

impl Serialize for Palette {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let written: usize = self.m_explicit.iter().filter(|explicit| **explicit).count();
        let mut map: S::SerializeMap = serializer.serialize_map(Some(written))?;
        for row in SLOTS.iter().filter(|row| self.m_explicit[row.m_slot as usize]) {
            map.serialize_entry(row.m_key, &self.get(row.m_slot))?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Palette {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let entries: BTreeMap<String, Color> = BTreeMap::deserialize(deserializer)?;
        let mut palette: Self = Self::new();
        for (key, color) in entries {
            let Some(slot) = Slot::parse(&key) else {
                let known: Vec<&str> = SLOTS.iter().map(|row| row.m_key).collect();
                return Err(D::Error::custom(format!(
                    "unknown palette slot `{key}`, known slots: {}",
                    known.join(", ")
                )));
            };

            palette.set(slot, color);
        }
        Ok(palette)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HOVER_GREY: Color = Color::hex(0x3A3A3A);
    const LIGHT_GREY: Color = Color::hex(0x404040);
    const LIGHTER_GREY: Color = Color::hex(0x505050);
    const NAVY: Color = Color::hex(0x112233);

    #[test]
    fn slotRowsFollowEnumOrder() {
        for (index, row) in SLOTS.iter().enumerate() {
            assert_eq!(row.m_slot as usize, index, "{}", row.m_key);
            assert_eq!(Slot::parse(row.m_key), Some(row.m_slot));
        }
    }

    #[test]
    fn hoverLiftsTheWidgetGreyAndPressDarkensIt() {
        let palette: Palette = Palette::new();
        assert_eq!(palette.get(Slot::WidgetHover).toRgba8(), HOVER_GREY.toRgba8());
        assert_eq!(palette.get(Slot::WidgetPressed).toRgba8(), colors::CONTAINER.toRgba8());

        let (_, accentSaturation, _): (f32, f32, f32) = palette.get(Slot::AccentHover).toHsv();
        assert!(accentSaturation < 1.0);
    }

    #[test]
    fn derivedSlotsFollowANewBaseUntilSet() {
        let mut palette: Palette = Palette::new();
        palette.set(Slot::Widget, LIGHT_GREY);

        assert_eq!(palette.get(Slot::WidgetHover), shade(LIGHT_GREY, Shade::Hover));

        palette.set(Slot::WidgetHover, NAVY);
        palette.set(Slot::Widget, LIGHTER_GREY);

        assert_eq!(palette.get(Slot::WidgetHover), NAVY);

        palette.reset(Slot::WidgetHover);

        assert_eq!(palette.get(Slot::WidgetHover), shade(LIGHTER_GREY, Shade::Hover));
    }
}
