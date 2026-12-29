use super::{Chrome, Control, Paint, Palette, Tint};
use serde::de::Error as _;
use serde::ser::SerializeMap;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use trellis_core::math::Color;

// one state of a control, what stays unset keeps the colour the palette gives
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Coat {
    pub top: Option<Tint>,
    // same as top while unset
    pub bottom: Option<Tint>,
    pub edge: Option<Tint>,
    pub line: Option<Tint>,
    pub ink: Option<Tint>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Skin {
    // every state without an edge of its own
    pub edge: Option<Tint>,
    // second line inside edge
    pub line: Option<Tint>,
    pub ink: Option<Tint>,
    pub normal: Coat,
    pub hover: Coat,
    pub active: Coat,
}

struct ControlRow {
    m_control: Control,
    m_key: &'static str,
}

const fn row(control: Control, key: &'static str) -> ControlRow { ControlRow { m_control: control, m_key: key } }

// enum order, so a control indexes its own row
const CONTROLS: [ControlRow; 17] = [
    row(Control::Button, "button"),
    row(Control::Danger, "danger"),
    row(Control::Primary, "primary"),
    row(Control::Tab, "tab"),
    row(Control::ActiveTab, "active_tab"),
    row(Control::SubTab, "sub_tab"),
    row(Control::ActiveSub, "active_sub"),
    row(Control::Dropdown, "dropdown"),
    row(Control::DropdownOpen, "dropdown_open"),
    row(Control::Field, "field"),
    row(Control::Capture, "capture"),
    row(Control::CheckOff, "check_off"),
    row(Control::CheckOn, "check_on"),
    row(Control::Thumb, "thumb"),
    row(Control::Item, "item"),
    row(Control::Track, "track"),
    row(Control::TrackFill, "track_fill"),
];

// colours a theme sets for single controls over the ones from the palette
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    m_skins: [Skin; CONTROLS.len()],
}

impl Control {
    pub(super) fn all() -> impl Iterator<Item = Self> { CONTROLS.iter().map(|row| row.m_control) }
}

impl Controls {
    pub fn get(&self, control: Control) -> &Skin { &self.m_skins[control as usize] }

    pub fn set(&mut self, control: Control, skin: Skin) { self.m_skins[control as usize] = skin; }
}

impl Skin {
    pub(super) fn over(&self, chrome: Chrome, palette: &Palette) -> Chrome {
        if *self == Self::default() {
            return chrome;
        }

        let coat = |coat: &Coat, below: Paint| {
            let color = |tint: Option<Tint>| tint.map(|tint| tint.color(palette));
            let top: Option<Color> = color(coat.top);
            Paint {
                m_fill: top.unwrap_or(below.m_fill),
                m_foot: color(coat.bottom).or(top).unwrap_or(below.m_foot),
                m_border: color(coat.edge.or(self.edge)).unwrap_or(below.m_border),
                m_line: color(coat.line.or(self.line)).unwrap_or(below.m_line),
                m_ink: color(coat.ink.or(self.ink)).or(below.m_ink),
            }
        };
        Chrome {
            m_normal: coat(&self.normal, chrome.m_normal),
            m_hover: coat(&self.hover, chrome.m_hover),
            m_active: coat(&self.active, chrome.m_active),
        }
    }
}

impl Serialize for Controls {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map: S::SerializeMap = serializer.serialize_map(None)?;
        for row in CONTROLS.iter().filter(|row| *self.get(row.m_control) != Skin::default()) {
            map.serialize_entry(row.m_key, self.get(row.m_control))?;
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for Controls {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let entries: BTreeMap<String, Skin> = BTreeMap::deserialize(deserializer)?;
        let mut controls: Self = Self::default();
        for (key, skin) in entries {
            let Some(row) = CONTROLS.iter().find(|row| row.m_key == key) else {
                let known: Vec<&str> = CONTROLS.iter().map(|row| row.m_key).collect();
                return Err(D::Error::custom(format!("unknown control `{key}`, known controls: {}", known.join(", "))));
            };

            controls.set(row.m_control, skin);
        }
        Ok(controls)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Preset, Slot, Theme};

    const FILE: &str = "base = \"trellis\"\n\
         [controls.button]\nedge = \"#0a0a0a\"\nnormal = { top = \"#102030\", bottom = \"#304050\" }\n\
         hover = { top = \"accent\", edge = \"text\", ink = \"window\" }\n";

    #[test]
    fn controlRowsFollowEnumOrder() {
        for (index, row) in CONTROLS.iter().enumerate() {
            assert_eq!(row.m_control as usize, index, "{}", row.m_key);
        }
    }

    #[test]
    fn aSkinReplacesOnlyWhatItSets() {
        let theme: Theme = Theme::parse(FILE).unwrap();
        let flat: Theme = Preset::Trellis.theme().unwrap();
        let (chrome, plain): (Chrome, Chrome) = (theme.chrome(Control::Button), flat.chrome(Control::Button));
        assert_eq!(chrome.m_normal.m_fill, Color::hex(0x102030));
        assert_eq!(chrome.m_normal.m_foot, Color::hex(0x304050));
        assert_eq!(chrome.m_normal.m_border, Color::hex(0x0A0A0A));
        assert_eq!(chrome.m_normal.m_ink, None);

        let accent: Color = theme.palette.get(Slot::Accent);
        assert_eq!((chrome.m_hover.m_fill, chrome.m_hover.m_foot), (accent, accent));
        assert_eq!(chrome.m_hover.m_border, theme.palette.get(Slot::Text));
        assert_eq!(chrome.m_hover.m_ink, Some(theme.palette.get(Slot::Window)));

        assert_eq!(chrome.m_active.m_fill, plain.m_active.m_fill);
        assert_eq!(theme.chrome(Control::Field), flat.chrome(Control::Field));
    }

    // text fields stay flat and tabs and items have no fill
    #[test]
    fn skootSkinsEveryControl() {
        let theme: Theme = Preset::Skoot.theme().unwrap();
        for row in &CONTROLS {
            assert_ne!(*theme.controls.get(row.m_control), Skin::default(), "{} has no skin in skoot", row.m_key);
        }

        let flat: [Control; 4] = [Control::Tab, Control::ActiveTab, Control::Item, Control::Field];
        for row in CONTROLS.iter().filter(|row| !flat.contains(&row.m_control)) {
            let normal: Paint = theme.chrome(row.m_control).m_normal;
            assert_ne!(normal.m_fill, normal.m_foot, "{} is flat in skoot", row.m_key);
        }
    }

    #[test]
    fn skinsRoundTripAndStrangersAreRefused() {
        let theme: Theme = Theme::parse(FILE).unwrap();
        assert_eq!(Theme::parse(&theme.toToml().unwrap()).unwrap(), theme);

        for text in ["[controls.knob]\nedge = \"text\"\n", "[controls.button]\nrim = \"text\"\n"] {
            assert!(Theme::parse(text).is_err(), "{text}");
        }
    }
}
