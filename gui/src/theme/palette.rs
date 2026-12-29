use super::look::Look;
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
    WidgetBorder,
    ContainerBorder,
    PopupBorder,
    Text,
    MutedText,
    HeaderTitle,
    Accent,
    AccentHover,
    AccentPressed,
    TabActiveFill,
    SliderTrack,
    SliderThumb,
    CheckboxOn,
    ScrollThumb,
    EdgeHighlight,
    Positive,
    Warning,
    Danger,
    DangerText,
    HoverText,
    Selection,
    Veil,
}

// how far a derived state moves from its base colour in hsv
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Hover,
    Pressed,
    Title,
    Bright,
    Status,
}

struct ShadeRow {
    m_shade: Shade,
    m_saturation: f32,
    m_value: f32,
}

const SHADES: [ShadeRow; 5] = [
    ShadeRow { m_shade: Shade::Hover, m_saturation: -0.15, m_value: 0.15 },
    ShadeRow { m_shade: Shade::Pressed, m_saturation: 0.1, m_value: -0.2 },
    ShadeRow { m_shade: Shade::Title, m_saturation: -0.35, m_value: 0.25 },
    ShadeRow { m_shade: Shade::Bright, m_saturation: -0.2, m_value: 0.3 },
    ShadeRow { m_shade: Shade::Status, m_saturation: -0.1, m_value: 0.03 },
];

pub fn shade(color: Color, shade: Shade) -> Color {
    match SHADES.iter().find(|row| row.m_shade == shade) {
        Some(row) => color.shifted(row.m_saturation, row.m_value),
        None => color,
    }
}

// where a slot gets its colour while no override is set
#[derive(Clone, Copy, Debug)]
enum Source {
    // contrast never moves the window it is measured from
    Base(Color),
    Surface(Color),
    // a border fades into its neighbour
    Edge(Color, Slot),
    Text(Color),
    Plain(Color),
    Shaded(Slot, Shade),
    Mixed(Slot, Slot, f32),
    Copy(Slot),
    // luminance over a dark and a light window
    Lit(Slot, [f32; 2]),
    Alpha(Slot, f32),
}

struct SlotRow {
    m_slot: Slot,
    m_key: &'static str,
    m_source: Source,
}

const fn row(slot: Slot, key: &'static str, source: Source) -> SlotRow {
    SlotRow { m_slot: slot, m_key: key, m_source: source }
}

// the trellis look, greys from window to widget with a blue accent
mod colors {
    use trellis_core::math::Color;

    pub const WINDOW: Color = Color::hex(0x1B1B1B);
    pub const TITLE_BAR: Color = Color::hex(0x141414);
    pub const PANEL: Color = Color::hex(0x202020);
    pub const CONTAINER: Color = Color::hex(0x262626);
    pub const WIDGET: Color = Color::hex(0x303030);
    pub const WIDGET_HOVER: Color = Color::hex(0x3A3A3A);
    pub const WIDGET_PRESSED: Color = Color::hex(0x474747);
    pub const BORDER: Color = Color::hex(0x0D0D0D);
    pub const WIDGET_BORDER: Color = Color::hex(0x333333);
    pub const TEXT: Color = Color::hex(0xECECEC);
    pub const MUTED_TEXT: Color = Color::hex(0x9E9E9E);
    pub const ACCENT: Color = Color::hex(0x00AAFF);
    pub const POSITIVE: Color = Color::hex(0x4CAF50);
    pub const WARNING: Color = Color::hex(0xD4A017);
    pub const DANGER: Color = Color::hex(0xE05555);
    // scrims, shadows and film over held controls
    pub const VEIL: Color = Color::BLACK;
}

mod shares {
    pub const POPUP_BORDER: f32 = 0.5;
    pub const BLOCK_BORDER: f32 = 0.35;
    pub const TAB_FILL: f32 = 0.14;
    pub const SELECTION: f32 = 0.4;
    pub const HOVER_LUMINANCE: f32 = 0.55;
    // the same over a light window
    pub const HOVER_DARK: f32 = 0.09;
    pub const LIGHT_WINDOW: f32 = 0.5;
}

// enum order, so a slot indexes its own row
const SLOTS: [SlotRow; 30] = [
    row(Slot::Window, "window", Source::Base(colors::WINDOW)),
    row(Slot::TitleBar, "title_bar", Source::Surface(colors::TITLE_BAR)),
    row(Slot::Panel, "panel", Source::Surface(colors::PANEL)),
    row(Slot::Container, "container", Source::Surface(colors::CONTAINER)),
    row(Slot::Widget, "widget", Source::Surface(colors::WIDGET)),
    row(Slot::WidgetHover, "widget_hover", Source::Surface(colors::WIDGET_HOVER)),
    row(Slot::WidgetPressed, "widget_pressed", Source::Surface(colors::WIDGET_PRESSED)),
    row(Slot::Border, "border", Source::Edge(colors::BORDER, Slot::Window)),
    row(Slot::WidgetBorder, "widget_border", Source::Edge(colors::WIDGET_BORDER, Slot::Widget)),
    row(
        Slot::ContainerBorder,
        "container_border",
        Source::Mixed(Slot::WidgetBorder, Slot::Accent, shares::BLOCK_BORDER),
    ),
    row(Slot::PopupBorder, "popup_border", Source::Mixed(Slot::Accent, Slot::Border, shares::POPUP_BORDER)),
    row(Slot::Text, "text", Source::Text(colors::TEXT)),
    row(Slot::MutedText, "muted_text", Source::Text(colors::MUTED_TEXT)),
    row(Slot::HeaderTitle, "header_title", Source::Shaded(Slot::Accent, Shade::Title)),
    row(Slot::Accent, "accent", Source::Plain(colors::ACCENT)),
    row(Slot::AccentHover, "accent_hover", Source::Shaded(Slot::Accent, Shade::Hover)),
    row(Slot::AccentPressed, "accent_pressed", Source::Shaded(Slot::Accent, Shade::Pressed)),
    row(Slot::TabActiveFill, "tab_active_fill", Source::Mixed(Slot::Widget, Slot::Accent, shares::TAB_FILL)),
    row(Slot::SliderTrack, "slider_track", Source::Copy(Slot::Widget)),
    row(Slot::SliderThumb, "slider_thumb", Source::Copy(Slot::Accent)),
    row(Slot::CheckboxOn, "checkbox_on", Source::Copy(Slot::Accent)),
    row(Slot::ScrollThumb, "scroll_thumb", Source::Copy(Slot::Accent)),
    row(Slot::EdgeHighlight, "edge_highlight", Source::Copy(Slot::Accent)),
    row(Slot::Positive, "positive", Source::Plain(colors::POSITIVE)),
    row(Slot::Warning, "warning", Source::Plain(colors::WARNING)),
    row(Slot::Danger, "danger", Source::Plain(colors::DANGER)),
    row(Slot::DangerText, "danger_text", Source::Copy(Slot::Danger)),
    row(Slot::HoverText, "hover_text", Source::Lit(Slot::Accent, [shares::HOVER_LUMINANCE, shares::HOVER_DARK])),
    row(Slot::Selection, "selection", Source::Alpha(Slot::Accent, shares::SELECTION)),
    row(Slot::Veil, "veil", Source::Plain(colors::VEIL)),
];

impl Slot {
    pub fn key(self) -> &'static str { SLOTS[self as usize].m_key }

    pub fn parse(key: &str) -> Option<Self> { SLOTS.iter().find(|row| row.m_key == key).map(|row| row.m_slot) }

    // follows other slots until a theme sets it
    pub fn derived(self) -> bool {
        !matches!(
            SLOTS[self as usize].m_source,
            Source::Base(_) | Source::Surface(_) | Source::Text(_) | Source::Plain(_)
        )
    }

    // every slot in palette order
    pub fn all() -> impl Iterator<Item = Self> { SLOTS.iter().map(|row| row.m_slot) }
}

// one colour per slot worked out from the look and any overrides
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    m_colors: [Color; SLOTS.len()],
    m_explicit: [bool; SLOTS.len()],
    m_look: Look,
}

impl Palette {
    pub fn new() -> Self {
        let mut palette: Self =
            Self { m_colors: [Color::BLACK; SLOTS.len()], m_explicit: [false; SLOTS.len()], m_look: Look::default() };
        palette.derive();
        palette
    }

    pub fn get(&self, slot: Slot) -> Color { self.m_colors[slot as usize] }

    pub fn set(&mut self, slot: Slot, color: Color) {
        self.m_colors[slot as usize] = color;
        self.m_explicit[slot as usize] = true;

        self.derive();
    }

    // drops an override so the slot follows the look again
    pub fn reset(&mut self, slot: Slot) {
        self.m_explicit[slot as usize] = false;

        self.derive();
    }

    // works every colour out again for a changed look
    pub fn retune(&mut self, look: &Look) {
        self.m_look = *look;

        self.derive();
    }

    // the look over colours a style set itself
    pub(super) fn relight(&mut self, look: &Look) {
        let accent: Color = self.get(Slot::Accent);
        for slot in Slot::all().filter(|slot| self.m_explicit[*slot as usize]) {
            let (own, window): (Color, Color) = (self.get(slot), self.get(Slot::Window));
            let color: Color = match SLOTS[slot as usize].m_source {
                Source::Base(_) => look.surface(own, accent),
                Source::Surface(_) => look.contrasted(look.surface(own, accent), window),
                Source::Edge(_, beside) => {
                    look.edge(look.contrasted(look.surface(own, accent), window), self.get(beside))
                }

                Source::Text(_) => look.text(own, accent),
                _ => own,
            };
            self.m_colors[slot as usize] = color.withAlpha(own.m_a);
        }

        self.retune(look);
    }

    // the accent comes first since tints and mixes read it
    fn derive(&mut self) {
        self.resolve(Slot::Accent);

        for slot in Slot::all() {
            self.resolve(slot);
        }
    }

    fn resolve(&mut self, slot: Slot) {
        if self.m_explicit[slot as usize] {
            return;
        }

        let look: &Look = &self.m_look;
        let accent: Color = self.get(Slot::Accent);
        let window: Color = self.get(Slot::Window);
        let color: Color = match SLOTS[slot as usize].m_source {
            Source::Base(color) => look.surface(color, accent),
            Source::Surface(color) => look.contrasted(look.surface(color, accent), window),
            Source::Edge(color, beside) => {
                look.edge(look.contrasted(look.surface(color, accent), window), self.get(beside))
            }

            Source::Text(color) => look.text(color, accent),
            Source::Plain(color) => color,
            Source::Shaded(from, how) => shade(self.get(from), how),
            Source::Mixed(from, to, share) => self.get(from).lerp(self.get(to), share),
            Source::Copy(from) => self.get(from),
            Source::Lit(from, [dark, light]) => {
                let luminance: f32 = if window.luminance() > shares::LIGHT_WINDOW {
                    light
                } else {
                    dark
                };
                let (hue, saturation, _): (f32, f32, f32) = self.get(from).toHsv();
                Color::atLuminance(hue, saturation, luminance, 1.0)
            }

            Source::Alpha(from, alpha) => self.get(from).faded(alpha),
        };
        self.m_colors[slot as usize] = color;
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

    const LIGHT_GREY: Color = Color::hex(0x404040);
    const NAVY: Color = Color::hex(0x112233);

    #[test]
    fn slotRowsFollowEnumOrder() {
        for (index, row) in SLOTS.iter().enumerate() {
            assert_eq!(row.m_slot as usize, index, "{}", row.m_key);
            assert_eq!(Slot::parse(row.m_key), Some(row.m_slot));
        }
    }

    #[test]
    fn derivedSlotsFollowANewBaseUntilSet() {
        let mut palette: Palette = Palette::new();
        palette.set(Slot::Widget, LIGHT_GREY);

        assert_eq!(palette.get(Slot::SliderTrack), LIGHT_GREY);

        palette.set(Slot::SliderTrack, NAVY);
        palette.set(Slot::Widget, Color::WHITE);

        assert_eq!(palette.get(Slot::SliderTrack), NAVY);

        palette.reset(Slot::SliderTrack);

        assert_eq!(palette.get(Slot::SliderTrack), Color::WHITE);
    }
}
