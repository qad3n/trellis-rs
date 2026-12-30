use super::Theme;
use crate::error::GuiError;
use toml::{Table, Value};

// key that names the style a file starts from
const BASE: &str = "base";

// a style that ships with the library
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Preset {
    #[default]
    Skoot,
    Trellis,
}

struct PresetRow {
    m_preset: Preset,
    m_key: &'static str,
    m_label: &'static str,
    // only what differs from trellis
    m_text: &'static str,
}

// enum order, so a preset indexes its own row
const PRESETS: [PresetRow; 2] = [
    PresetRow {
        m_preset: Preset::Skoot,
        m_key: "skoot",
        m_label: "Skoot",
        m_text: include_str!("../../styles/skoot.toml"),
    },
    PresetRow { m_preset: Preset::Trellis, m_key: "trellis", m_label: "Trellis", m_text: "" },
];

impl Preset {
    pub fn key(self) -> &'static str { PRESETS[self as usize].m_key }

    pub fn label(self) -> &'static str { PRESETS[self as usize].m_label }

    pub fn parse(key: &str) -> Option<Self> { PRESETS.iter().find(|row| row.m_key == key).map(|row| row.m_preset) }

    pub fn all() -> impl Iterator<Item = Self> { PRESETS.iter().map(|row| row.m_preset) }

    pub fn theme(self) -> Result<Theme, GuiError> { Theme::fromTable(read(PRESETS[self as usize].m_text)?) }
}

// a complete theme, unset keys must not take another style's
pub(super) fn whole(text: &str) -> String { format!("{BASE} = \"{}\"\n{text}", Preset::Trellis.key()) }

// a style file laid over the preset it names, else over the default one
pub(super) fn resolved(text: &str) -> Result<Table, GuiError> {
    let mut table: Table = read(text)?;
    let preset: Preset = match table.remove(BASE) {
        Some(base) => named(&base)?,
        None => Preset::default(),
    };
    let mut merged: Table = read(PRESETS[preset as usize].m_text)?;
    lay(&mut merged, table);
    Ok(merged)
}

fn named(base: &Value) -> Result<Preset, GuiError> {
    base.as_str().and_then(Preset::parse).ok_or_else(|| {
        let known: Vec<&str> = Preset::all().map(Preset::key).collect();
        GuiError::Theme(format!("unknown base {base}, known styles: {}", known.join(", ")))
    })
}

fn read(text: &str) -> Result<Table, GuiError> {
    text.parse::<Table>().map_err(|error| GuiError::Theme(error.to_string()))
}

fn lay(below: &mut Table, over: Table) {
    for (key, value) in over {
        match (below.get_mut(&key), value) {
            (Some(Value::Table(below)), Value::Table(value)) => lay(below, value),
            (_, value) => {
                below.insert(key, value);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Slot;
    use trellis_core::math::Color;

    #[test]
    fn everyPresetLoadsAndRoundTrips() {
        for (index, preset) in Preset::all().enumerate() {
            assert_eq!(preset as usize, index);
            assert_eq!(Preset::parse(preset.key()), Some(preset));

            let theme: Theme = preset.theme().unwrap();
            assert_eq!(Theme::parse(&theme.toToml().unwrap()).unwrap(), theme, "{}", preset.key());
        }
        assert_eq!(Preset::Trellis.theme().unwrap(), Theme::flat());
    }

    #[test]
    fn aSwatchFitsTheRowItEnds() {
        for preset in Preset::all() {
            let theme: Theme = preset.theme().unwrap();
            let height: f32 = theme.style.swatch.height.unwrap_or(theme.style.swatch.size);
            assert!(height + theme.sizes.border * 2.0 <= theme.sizes.entry, "{}", preset.key());
        }
    }

    #[test]
    fn theDefaultIsBlueSkoot() {
        let theme: Theme = Theme::default();
        assert_eq!((Preset::default(), theme), (Preset::Skoot, Preset::Skoot.theme().unwrap()));
        assert_eq!(Theme::parse("").unwrap(), theme);

        assert_eq!(theme.palette.get(Slot::Accent), Color::hex(0x00AAFF));
        assert_eq!(theme.style.crown.colors.len(), 1);
    }

    #[test]
    fn aFileChangesOnlyWhatItListsOverItsBase() {
        let trellis: Theme = Preset::Trellis.theme().unwrap();
        let file: &str = "base = \"trellis\"\n[palette]\naccent = \"#ff8800\"\n[style.check]\nedge = 5.0\n";
        let theme: Theme = Theme::parse(file).unwrap();
        assert_eq!(theme.palette.get(Slot::Accent), Color::hex(0xFF8800));
        assert_eq!(theme.palette.get(Slot::Window), trellis.palette.get(Slot::Window));
        assert_eq!(theme.style.check.edge, 5.0);
        assert_eq!(theme.style.check.text, trellis.style.check.text);
        assert_eq!(theme.fonts, trellis.fonts);
    }

    #[test]
    fn anUnknownBaseNamesTheKnownStyles() {
        let error: String = Theme::parse("base = \"glass\"\n").unwrap_err().to_string();
        assert!(error.contains("glass") && error.contains("skoot, trellis"), "{error}");
    }
}
