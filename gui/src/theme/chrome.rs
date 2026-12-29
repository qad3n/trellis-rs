use super::style::MixesStyle;
use super::{Shade, Slot, Theme, Tint, shade};
use trellis_core::math::Color;

// a luminance past this takes dark text
const LIGHT_ACCENT: f32 = 0.4;
// wcag ratio a hint must reach
const READABLE: f32 = 4.5;

// the box a control draws, border then fill per state
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Control {
    Button,
    Danger,
    Primary,
    Tab,
    ActiveTab,
    SubTab,
    ActiveSub,
    Dropdown,
    DropdownOpen,
    Field,
    Capture,
    CheckOff,
    CheckOn,
    Thumb,
    Item,
    Track,
    TrackFill,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub m_fill: Color,
    // fill at bottom edge
    pub m_foot: Color,
    pub m_border: Color,
    // second line inside border
    pub m_line: Color,
    // label colour in place of the widget's own
    pub m_ink: Option<Color>,
}

impl Paint {
    const fn new(fill: Color, border: Color) -> Self {
        Self { m_fill: fill, m_foot: fill, m_border: border, m_line: Color::CLEAR, m_ink: None }
    }

    pub fn lerp(self, other: Self, share: f32) -> Self {
        let ink: Option<Color> = match (self.m_ink, other.m_ink) {
            (Some(ink), Some(over)) => Some(ink.lerpVisible(over, share)),
            (ink, over) => {
                if share < 0.5 {
                    ink
                } else {
                    over
                }
            }
        };
        Self {
            m_fill: self.m_fill.lerpVisible(other.m_fill, share),
            m_foot: self.m_foot.lerpVisible(other.m_foot, share),
            m_border: self.m_border.lerpVisible(other.m_border, share),
            m_line: self.m_line.lerpVisible(other.m_line, share),
            m_ink: ink,
        }
    }

    pub(crate) fn faded(self, share: f32) -> Self {
        Self {
            m_fill: self.m_fill.faded(share),
            m_foot: self.m_foot.faded(share),
            m_border: self.m_border.faded(share),
            m_line: self.m_line.faded(share),
            m_ink: self.m_ink,
        }
    }

    pub fn ink(&self, plain: Color) -> Color { self.m_ink.unwrap_or(plain) }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Chrome {
    pub m_normal: Paint,
    pub m_hover: Paint,
    pub m_active: Paint,
}

impl Chrome {
    // a held control shows its active state at once
    pub fn paint(&self, hover: f32, active: bool) -> Paint {
        if active {
            self.m_active
        } else {
            self.m_normal.lerp(self.m_hover, hover)
        }
    }
}

impl Theme {
    // box colours of a control with what the theme sets for it on top
    pub fn chrome(&self, control: Control) -> Chrome {
        self.controls.get(control).over(self.derived(control), &self.palette)
    }

    fn derived(&self, control: Control) -> Chrome {
        let get = |slot: Slot| self.palette.get(slot);
        let plain = |fill: Color| Paint::new(fill, Color::CLEAR);
        let flat = |normal: Color, hover: Color, active: Color| Chrome {
            m_normal: plain(normal),
            m_hover: plain(hover),
            m_active: plain(active),
        };
        let accent: Color = get(Slot::Accent);
        let (hover, dim): (Color, Color) = (get(Slot::AccentHover), get(Slot::AccentPressed));
        let (widget, lifted, pressed): (Color, Color, Color) =
            (get(Slot::Widget), get(Slot::WidgetHover), get(Slot::WidgetPressed));
        match control {
            Control::Button => flat(widget, lifted, get(Slot::Container)),

            Control::Danger => {
                let (red, lit): (Color, Color) = (get(Slot::Danger), shade(get(Slot::Danger), Shade::Status));
                Chrome {
                    m_normal: Paint::new(red, red),
                    m_hover: Paint::new(lit, lit),
                    m_active: Paint::new(red.scaled(self.style.mixes.press), red),
                }
            }

            Control::Primary => Chrome {
                m_normal: Paint::new(accent, dim),
                m_hover: Paint::new(hover, accent),
                m_active: Paint::new(dim, dim),
            },

            Control::Tab => flat(Color::CLEAR, self.accentAt(self.style.accents.tab_hover), lifted),

            Control::ActiveTab => {
                let fill: Color = get(Slot::TabActiveFill);
                flat(fill, fill.lerp(accent, self.style.mixes.tab_lift), self.accentAt(self.style.accents.dim))
            }

            Control::SubTab => flat(widget, lifted, pressed),
            Control::ActiveSub => flat(lifted, lifted, pressed),

            Control::Dropdown => Chrome {
                m_normal: plain(widget),
                m_hover: Paint::new(lifted, accent),
                m_active: Paint::new(widget, dim),
            },

            Control::DropdownOpen => Chrome {
                m_normal: Paint::new(lifted, accent),
                m_hover: Paint::new(lifted, hover),
                m_active: Paint::new(widget, dim),
            },

            Control::Field => Chrome {
                m_normal: plain(widget),
                m_hover: plain(lifted),
                m_active: Paint::new(lifted, get(Slot::WidgetBorder).lerp(accent, self.style.mixes.focus)),
            },

            Control::Capture => {
                let [normal, lit, held]: [Paint; 3] = {
                    let looks: &MixesStyle = &self.style.mixes;
                    [looks.capture, looks.capture_hover, looks.capture_held]
                }
                .map(|share| Paint::new(lifted.lerp(accent, share), hover));
                Chrome { m_normal: normal, m_hover: lit, m_active: held }
            }

            Control::CheckOff => flat(widget, lifted, lifted),

            Control::CheckOn => {
                let on: Color = get(Slot::CheckboxOn);
                let edge: Color = shade(on, Shade::Pressed);
                Chrome {
                    m_normal: Paint::new(on, edge),
                    m_hover: Paint::new(shade(on, Shade::Hover), on),
                    m_active: Paint::new(on, edge),
                }
            }

            Control::Thumb => {
                let thumb: Color = get(Slot::SliderThumb);
                flat(thumb, shade(thumb, Shade::Hover), thumb)
            }

            Control::Item => {
                let lit: Paint = Paint::new(self.accentAt(self.style.accents.hover), dim);
                Chrome { m_normal: plain(Color::CLEAR), m_hover: lit, m_active: lit }
            }

            Control::Track => {
                let track: Color = get(Slot::SliderTrack);
                flat(track, track, track)
            }

            Control::TrackFill => flat(accent, accent, accent),
        }
    }

    fn accentAt(&self, alpha: f32) -> Color { self.palette.get(Slot::Accent).faded(self.look.accentAlpha(alpha)) }

    // the wash behind section headers and picked rows
    pub fn faint(&self) -> Color { self.accentAt(self.style.accents.dim) }

    // the edge of a block that hops to a new place
    pub(crate) fn hopGlow(&self) -> Color { self.accentAt(self.style.accents.glow) }

    pub fn whisper(&self) -> Color { self.accentAt(self.style.accents.faint) }

    // dividers and tactical header rules
    pub fn divider(&self) -> Color { self.accentAt(self.style.accents.acute) }

    // the rule under a title band
    pub fn glow(&self) -> Color { self.accentAt(self.style.accents.glow) }

    pub fn scrollThumb(&self) -> Color {
        let usual: Color = self.palette.get(Slot::ScrollThumb).faded(self.style.accents.hover);
        self.style.scroll.thumb.map_or(usual, |tint| tint.color(&self.palette))
    }

    pub fn scrollGlow(&self) -> Color { self.palette.get(Slot::ScrollThumb).faded(self.style.accents.glow) }

    pub fn panelFill(&self) -> Color { self.palette.get(Slot::Panel).faded(self.look.panel_opacity) }

    pub fn blockFill(&self) -> Color { self.blockTone().faded(self.look.block_opacity) }

    // block fill before its opacity
    pub(crate) fn blockTone(&self) -> Color { self.tinted(self.style.card.fill, Slot::Container) }

    pub(crate) fn blockEdge(&self) -> Color { self.tinted(self.style.card.edge, Slot::ContainerBorder) }

    pub fn sidebarFill(&self) -> Color {
        self.style.side.fill.map_or(self.bandFill(), |tint| tint.color(&self.palette))
    }

    pub fn bandFill(&self) -> Color { self.palette.get(Slot::TitleBar).faded(self.look.panel_opacity) }

    // area behind menu pages
    pub fn pageFill(&self) -> Color { self.style.menu.panel.map_or(self.panelFill(), |tint| tint.color(&self.palette)) }

    pub(crate) fn windowRadius(&self) -> f32 { self.style.frame.radius.unwrap_or(self.rounding.panel) }

    // own colour of a part or the palette one
    pub fn tinted(&self, tint: Option<Tint>, slot: Slot) -> Color {
        tint.map_or(self.palette.get(slot), |tint| tint.color(&self.palette))
    }

    pub fn logFill(&self) -> Color { self.palette.get(Slot::TitleBar).faded(self.look.block_opacity) }

    // the sunk box behind an open disclosure
    pub fn insetFill(&self) -> Color {
        let sunk: Color =
            self.palette.get(Slot::Container).lerp(self.palette.get(Slot::TitleBar), self.style.mixes.inset);
        sunk.faded(self.look.block_opacity)
    }

    // text on an accent fill
    pub fn onAccent(&self) -> Color { self.inkOn(self.palette.get(Slot::Accent)) }

    // text on any strong fill
    pub fn inkOn(&self, fill: Color) -> Color {
        let (dark, light): (Color, Color) = self.inks();
        if fill.luminance() > LIGHT_ACCENT {
            dark
        } else {
            light
        }
    }

    // whichever ink stands out more on a fill
    pub fn clearInk(&self, fill: Color) -> Color {
        let (dark, light): (Color, Color) = self.inks();
        if dark.contrast(fill) > light.contrast(fill) {
            dark
        } else {
            light
        }
    }

    // darker then lighter of window and text
    fn inks(&self) -> (Color, Color) {
        let (window, text): (Color, Color) = (self.palette.get(Slot::Window), self.palette.get(Slot::Text));
        if window.luminance() < text.luminance() {
            (window, text)
        } else {
            (text, window)
        }
    }

    // the least alpha that keeps a hint readable on a field
    pub fn hintAlpha(&self) -> f32 {
        let text: Color = self.palette.get(Slot::Text);
        let field: Chrome = self.chrome(Control::Field);
        text.contrastAlpha(field.m_normal.m_fill, READABLE).max(text.contrastAlpha(field.m_active.m_fill, READABLE))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Preset;

    // values printed by the c# source
    const GOLDEN: &str = include_str!("../../../golden/trellis.txt");
    const EPSILON: f32 = 2e-5;

    const CONTROLS: [(&str, Control); 15] = [
        ("kButtonChrome", Control::Button),
        ("kDangerChrome", Control::Danger),
        ("kPopupChrome", Control::Primary),
        ("kTabChrome", Control::Tab),
        ("kActiveTab", Control::ActiveTab),
        ("kSubTab", Control::SubTab),
        ("kActiveSub", Control::ActiveSub),
        ("kDropdownChrome", Control::Dropdown),
        ("kDropdownOpen", Control::DropdownOpen),
        ("kFieldChrome", Control::Field),
        ("kKeybindCapture", Control::Capture),
        ("kCheckOff", Control::CheckOff),
        ("kCheckOn", Control::CheckOn),
        ("kThumbChrome", Control::Thumb),
        ("kItemChrome", Control::Item),
    ];

    const SLOTS: [(&str, Slot); 26] = [
        ("Window", Slot::Window),
        ("TitleBar", Slot::TitleBar),
        ("Panel", Slot::Panel),
        ("Container", Slot::Container),
        ("Widget", Slot::Widget),
        ("WidgetHover", Slot::WidgetHover),
        ("WidgetPressed", Slot::WidgetPressed),
        ("WindowBorder", Slot::Border),
        ("WidgetBorder", Slot::WidgetBorder),
        ("ContainerBorder", Slot::ContainerBorder),
        ("PopupBorder", Slot::PopupBorder),
        ("Text", Slot::Text),
        ("MutedText", Slot::MutedText),
        ("HeaderTitle", Slot::HeaderTitle),
        ("AccentHover", Slot::AccentHover),
        ("AccentPressed", Slot::AccentPressed),
        ("TabActiveFill", Slot::TabActiveFill),
        ("SliderTrack", Slot::SliderTrack),
        ("SliderThumb", Slot::SliderThumb),
        ("CheckboxOn", Slot::CheckboxOn),
        ("ScrollThumb", Slot::ScrollThumb),
        ("EdgeHighlight", Slot::EdgeHighlight),
        ("Positive", Slot::Positive),
        ("Warning", Slot::Warning),
        ("Danger", Slot::Danger),
        ("HoverText", Slot::HoverText),
    ];

    fn check(name: &str, theme: &Theme) {
        let line: &str = GOLDEN.lines().find(|line| line.starts_with(&format!("theme {name} "))).unwrap();
        let find = |key: &str| {
            let value: &str = line.split(' ').find_map(|pair| pair.strip_prefix(&format!("{key}="))).unwrap();
            value.split(',').map(|part| part.parse().unwrap()).collect::<Vec<f32>>()
        };
        let same = |key: &str, found: Color| {
            let want: Vec<f32> = find(key);
            let channels: [f32; 4] = [found.m_r, found.m_g, found.m_b, found.m_a];
            // a clear colour has no channels worth comparing
            let near: bool = want[3] <= 0.0 && found.m_a <= 0.0
                || channels.iter().zip(&want).all(|(found, want)| (found - want).abs() < EPSILON);
            assert!(near, "{name} {key}: {channels:?} is not {want:?}");
        };
        for (key, slot) in SLOTS {
            same(&format!("slot.{key}"), theme.palette.get(slot));
        }

        for (key, control) in CONTROLS {
            let chrome: Chrome = theme.chrome(control);
            let states: [(&str, Paint); 3] =
                [("normal", chrome.m_normal), ("hover", chrome.m_hover), ("active", chrome.m_active)];
            for (state, paint) in states {
                same(&format!("{key}.m_{state}Fill"), paint.m_fill);
                same(&format!("{key}.m_{state}Border"), paint.m_border);
            }
        }
        same("m_accentFaint", theme.faint());
        same("m_accentGlow", theme.glow());
        same("faintColor", theme.whisper());
        same("acuteColor", theme.divider());
        same("scrollHover", theme.scrollThumb());
        same("scrollGlow", theme.scrollGlow());
        same("onAccent", theme.onAccent());

        assert!((find("hintAlpha")[0] - theme.hintAlpha()).abs() < EPSILON);
    }

    #[test]
    fn everyColourMatchesTheSource() {
        let mut theme: Theme = Preset::Trellis.theme().unwrap();
        check("default", &theme);

        theme.palette.set(Slot::Accent, Color::hex(0xFACADE));

        check("facade", &theme);

        theme.setLook(super::super::Look {
            surface_tint: 0.08,
            surface_contrast: 1.4,
            brightness: 1.2,
            border_strength: 1.3,
            accent_intensity: 0.6,
            text_brightness: 0.9,
            ..super::super::Look::default()
        });
        theme.palette.set(Slot::Accent, Color::hex(0x3CB371));

        check("tuned", &theme);
    }

    #[test]
    fn textOnAnAccentTakesTheOppositeShadeInEveryStyle() {
        let rows: [(Preset, Slot); 4] = [
            (Preset::Trellis, Slot::Text),
            (Preset::Site, Slot::Window),
            (Preset::Paper, Slot::Window),
            (Preset::Skoot, Slot::Text),
        ];
        for (preset, wanted) in rows {
            let theme: Theme = preset.theme().unwrap();
            assert_eq!(theme.onAccent(), theme.palette.get(wanted), "{}", preset.key());
        }
    }

    #[test]
    fn badgesReadInEveryStyle() {
        for preset in Preset::all() {
            let theme: Theme = preset.theme().unwrap();
            let chip = theme.style.chip;
            for slot in [Slot::MutedText, Slot::Accent, Slot::Positive, Slot::Warning, Slot::Danger] {
                let fill: Color = theme.palette.get(slot).scaled(chip.shade);
                let ink: Color = theme.clearInk(fill);
                let dim: Color = fill.withAlpha(chip.pulse_low).over(theme.palette.get(Slot::Window));

                assert!(ink.contrast(fill) >= READABLE, "{preset:?} {slot:?} {}", ink.contrast(fill));
                assert!(slot != Slot::Accent || ink.contrast(dim) >= READABLE, "{preset:?} dim {}", ink.contrast(dim));
            }
        }
    }
}
