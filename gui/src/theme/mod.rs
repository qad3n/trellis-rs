use crate::error::GuiError;
pub use chrome::{Chrome, Control, Paint};
pub use controls::{Coat, Controls, Skin};
pub use dress::Dress;
pub use few::Few;
pub use look::Look;
pub use motion::{Dwell, Load, Solver, Tokens};
pub use palette::{Palette, Shade, Slot, shade};
pub use pattern::Pattern;
pub use preset::Preset;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::LazyLock;
pub use style::Style;
pub use tint::Tint;
pub(crate) use tint::stepped;

mod chrome;
mod controls;
mod dress;
mod few;
mod look;
mod motion;
mod palette;
mod pattern;
mod preset;
pub mod shape;
pub mod style;
mod tint;

// what a theme file may hold before the editor refuses it
mod limits {
    pub const SPACE_MAX: f32 = 128.0;
    pub const SIZE_MAX: f32 = 1024.0;
    pub const ROUNDING_MAX: f32 = 32.0;
    pub const FONT_MIN: f32 = 6.0;
    pub const FONT_MAX: f32 = 72.0;
}

const SIDEBAR_WIDTH: f32 = 240.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Space {
    None,
    Hair,
    Xs,
    Snug,
    Sm,
    Md,
    Lg,
    Xl,
    Xxl,
}

// the spacing scale on a base unit of 4
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Spacing {
    pub xs: f32,
    pub snug: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
    pub xl: f32,
    pub xxl: f32,
}

impl Spacing {
    pub fn get(&self, space: Space) -> f32 {
        match space {
            Space::None => 0.0,
            Space::Hair => 2.0,
            Space::Xs => self.xs,
            Space::Snug => self.snug,
            Space::Sm => self.sm,
            Space::Md => self.md,
            Space::Lg => self.lg,
            Space::Xl => self.xl,
            Space::Xxl => self.xxl,
        }
    }

    fn scale(&self) -> [(&'static str, f32); 7] {
        [
            ("xs", self.xs),
            ("snug", self.snug),
            ("sm", self.sm),
            ("md", self.md),
            ("lg", self.lg),
            ("xl", self.xl),
            ("xxl", self.xxl),
        ]
    }
}

impl Default for Spacing {
    fn default() -> Self { Self { xs: 4.0, snug: 6.0, sm: 8.0, md: 12.0, lg: 16.0, xl: 24.0, xxl: 32.0 } }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sizes {
    pub row: f32,
    pub control: f32,
    pub entry: f32,
    pub progress: f32,
    pub header: f32,
    pub title_band: f32,
    pub nav_rail: f32,
    pub sidebar: f32,
    pub scrollbar: f32,
    pub border: f32,
    pub switch_width: f32,
    pub switch_height: f32,
    pub tip_width: f32,
    pub field: f32,
    pub check: f32,
    pub thumb: f32,
    pub track: f32,
    pub popup: f32,
    pub toast_width: f32,
    pub picker: f32,
    pub column: f32,
    pub window_width: f32,
    pub window_height: f32,
    pub window_min: f32,
    pub dot: f32,
    pub icon: f32,
    pub grip: f32,
    pub bar: f32,
    pub scrub: f32,
    pub pane: f32,
}

impl Sizes {
    fn checked(&self) -> [(&'static str, f32); 30] {
        [
            ("row", self.row),
            ("control", self.control),
            ("entry", self.entry),
            ("progress", self.progress),
            ("header", self.header),
            ("title_band", self.title_band),
            ("nav_rail", self.nav_rail),
            ("sidebar", self.sidebar),
            ("scrollbar", self.scrollbar),
            ("border", self.border),
            ("switch_width", self.switch_width),
            ("switch_height", self.switch_height),
            ("tip_width", self.tip_width),
            ("field", self.field),
            ("check", self.check),
            ("thumb", self.thumb),
            ("track", self.track),
            ("popup", self.popup),
            ("toast_width", self.toast_width),
            ("picker", self.picker),
            ("column", self.column),
            ("window_width", self.window_width),
            ("window_height", self.window_height),
            ("window_min", self.window_min),
            ("dot", self.dot),
            ("icon", self.icon),
            ("grip", self.grip),
            ("bar", self.bar),
            ("scrub", self.scrub),
            ("pane", self.pane),
        ]
    }
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            row: 24.0,
            control: 28.0,
            entry: 24.0,
            progress: 8.0,
            header: 22.0,
            title_band: 32.0,
            nav_rail: 88.0,
            sidebar: SIDEBAR_WIDTH,
            scrollbar: 8.0,
            border: 1.0,
            switch_width: 36.0,
            switch_height: 20.0,
            tip_width: 300.0,
            field: 200.0,
            check: 20.0,
            thumb: 16.0,
            track: 4.0,
            popup: 320.0,
            toast_width: 440.0,
            picker: 168.0,
            column: 48.0,
            window_width: 480.0,
            window_height: 360.0,
            window_min: 160.0,
            dot: 8.0,
            icon: 16.0,
            grip: 6.0,
            bar: 2.0,
            scrub: 4.0,
            pane: 120.0,
        }
    }
}

// corner radius in logical pixels, zero keeps the square trellis look
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rounding {
    pub widget: f32,
    pub panel: f32,
    pub popup: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Fonts {
    pub body: f32,
    pub compact: f32,
    pub small: f32,
    pub popup: f32,
    pub heading: f32,
    pub mono: f32,
}

impl Default for Fonts {
    fn default() -> Self { Self { body: 15.0, compact: 14.0, small: 13.0, popup: 16.0, heading: 17.0, mono: 13.0 } }
}

impl Fonts {
    // every size by the share that brings body to this one
    pub(crate) fn sized(self, body: f32) -> Self {
        let by: f32 = body / self.body;
        Self {
            body,
            compact: self.compact * by,
            small: self.small * by,
            popup: self.popup * by,
            heading: self.heading * by,
            mono: self.mono * by,
        }
    }
}

// every colour, gap, size and timing a widget reads
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default = "Theme::flat", deny_unknown_fields)]
pub struct Theme {
    pub palette: Palette,
    pub look: Look,
    pub spacing: Spacing,
    pub sizes: Sizes,
    pub rounding: Rounding,
    pub fonts: Fonts,
    pub motion: Tokens,
    pub controls: Controls,
    pub style: Style,
    pub disabled: f32,
}

impl Default for Theme {
    fn default() -> Self {
        static THEME: LazyLock<Theme> = LazyLock::new(|| {
            Preset::default().theme().unwrap_or_else(|error| {
                tracing::error!(%error, "default style broken");
                Theme::flat()
            })
        });
        *THEME
    }
}

impl Theme {
    // trellis style, every other style lays over it
    fn flat() -> Self {
        Self {
            palette: Palette::new(),
            look: Look::default(),
            spacing: Spacing::default(),
            sizes: Sizes::default(),
            rounding: Rounding::default(),
            fonts: Fonts::default(),
            motion: Tokens::default(),
            controls: Controls::default(),
            style: Style::default(),
            disabled: 0.35,
        }
    }

    pub fn parse(text: &str) -> Result<Self, GuiError> { Self::fromTable(preset::resolved(text)?) }

    fn fromTable(table: toml::Table) -> Result<Self, GuiError> {
        let mut theme: Self = table.try_into().map_err(|error: toml::de::Error| GuiError::Theme(error.to_string()))?;
        theme.palette.retune(&theme.look);

        theme.validate()?;
        Ok(theme)
    }

    // swaps the look and works the palette out again
    pub fn setLook(&mut self, look: Look) {
        self.look = look;

        self.palette.retune(&look);
    }

    pub fn toToml(&self) -> Result<String, GuiError> {
        self.validate()?;

        let text: String = toml::to_string_pretty(self).map_err(|error| GuiError::Theme(error.to_string()))?;
        Ok(preset::whole(&text))
    }

    pub fn load(path: &Path) -> Result<Self, GuiError> {
        let text: String = std::fs::read_to_string(path).map_err(|error| io(path, error))?;
        Self::parse(&text).map_err(|error| GuiError::Theme(format!("{}: {error}", path.display())))
    }

    pub fn save(&self, path: &Path) -> Result<(), GuiError> {
        let text: String = self.toToml()?;
        trellis_core::disk::saveText(path, &text)?;

        tracing::info!(path = %path.display(), "theme saved");
        Ok(())
    }

    pub fn validate(&self) -> Result<(), GuiError> {
        let mut previous: f32 = 0.0;
        for (name, value) in self.spacing.scale() {
            within(&format!("spacing.{name}"), value, 0.0, limits::SPACE_MAX)?;
            if value < previous {
                return Err(GuiError::Theme(format!("spacing.{name} is {value}, smaller than the step before it")));
            }
            previous = value;
        }

        for (name, value) in self.sizes.checked() {
            within(&format!("sizes.{name}"), value, 1.0, limits::SIZE_MAX)?;
        }

        let rounding: [(&str, f32); 3] =
            [("widget", self.rounding.widget), ("panel", self.rounding.panel), ("popup", self.rounding.popup)];
        for (name, value) in rounding {
            within(&format!("rounding.{name}"), value, 0.0, limits::ROUNDING_MAX)?;
        }

        let fonts: [(&str, f32); 6] = [
            ("body", self.fonts.body),
            ("compact", self.fonts.compact),
            ("small", self.fonts.small),
            ("popup", self.fonts.popup),
            ("heading", self.fonts.heading),
            ("mono", self.fonts.mono),
        ];
        for (name, value) in fonts {
            within(&format!("fonts.{name}"), value, limits::FONT_MIN, limits::FONT_MAX)?;
        }

        self.look.validate()?;

        self.style.validate()?;

        self.motion.validate()?;
        within("disabled", self.disabled, 0.0, 1.0)
    }
}

pub(super) fn within(name: &str, value: f32, low: f32, high: f32) -> Result<(), GuiError> {
    if (low..=high).contains(&value) {
        return Ok(());
    }

    Err(GuiError::Theme(format!("{name} is {value}, it must be between {low} and {high}")))
}

fn io(path: &Path, error: std::io::Error) -> GuiError { GuiError::Io { path: path.to_path_buf(), source: error } }

#[cfg(test)]
mod tests {
    use super::*;
    use trellis_core::math::Color;

    const CUSTOM_ACCENT: Color = Color::hex(0xFF8800);

    #[test]
    fn theDefaultThemeRoundTripsThroughToml() {
        let mut theme: Theme = Theme::default();
        theme.palette.set(Slot::Accent, CUSTOM_ACCENT);

        theme.spacing.md = 14.0;

        let text: String = theme.toToml().unwrap();
        assert_eq!(Theme::parse(&text).unwrap(), theme);
    }

    #[test]
    fn aPartialFileKeepsDefaultsForWhatItLeavesOut() {
        let theme: Theme = Theme::parse("[fonts]\nbody = 15.0\n[palette]\naccent = \"#ff8800\"\n").unwrap();
        assert_eq!(theme.fonts.body, 15.0);

        let small: Fonts = theme.fonts.sized(5.0);
        assert_eq!((small.body, small.mono * 3.0), (5.0, theme.fonts.mono));
        assert_eq!((theme.sizes, theme.style), (Theme::default().sizes, Theme::default().style));
        assert_eq!(theme.palette.get(Slot::Accent), CUSTOM_ACCENT);
        assert_eq!(theme.palette.get(Slot::AccentHover), shade(CUSTOM_ACCENT, Shade::Hover));
    }

    #[test]
    fn badValuesAreRefusedWithTheFieldName() {
        let unknown: String = Theme::parse("[palette]\nbackground = \"#000000\"\n").unwrap_err().to_string();
        assert!(unknown.contains("background"), "{unknown}");

        let small: String = Theme::parse("[fonts]\nbody = 2.0\n").unwrap_err().to_string();
        assert!(small.contains("fonts.body"), "{small}");

        let order: String = Theme::parse("[spacing]\nsm = 40.0\n").unwrap_err().to_string();
        assert!(order.contains("spacing.md"), "{order}");

        assert!(Theme::parse("[sizes]\nwidth = 3.0\n").is_err());
    }
}
