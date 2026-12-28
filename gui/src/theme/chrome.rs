use super::{Shade, Slot, Theme, shade};
use trellis_core::math::Color;

mod alpha {
    pub const FAINT: f32 = 0.04;
    pub const TAB_HOVER: f32 = 0.06;
    pub const DIM: f32 = 0.08;
    pub const ACUTE: f32 = 0.15;
    pub const HOVER: f32 = 0.3;
    pub const GLOW: f32 = 0.5;
}

mod mix {
    pub const PRESS: f32 = 0.7;
    pub const FOCUS: f32 = 0.3;
    // lifts the active tab from a 14 to a 20 percent accent
    pub const TAB_LIFT: f32 = (0.2 - 0.14) / (1.0 - 0.14);
    pub const CAPTURE: [f32; 3] = [0.35, 0.45, 0.6];
    pub const INSET: f32 = 0.5;
}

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
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Paint {
    pub m_fill: Color,
    pub m_border: Color,
}

impl Paint {
    const fn new(fill: Color, border: Color) -> Self { Self { m_fill: fill, m_border: border } }

    pub fn lerp(self, other: Self, share: f32) -> Self {
        Self::new(self.m_fill.lerpVisible(other.m_fill, share), self.m_border.lerpVisible(other.m_border, share))
    }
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
    pub fn chrome(&self, control: Control) -> Chrome {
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
                    m_active: Paint::new(red.scaled(mix::PRESS), red),
                }
            }

            Control::Primary => Chrome {
                m_normal: Paint::new(accent, dim),
                m_hover: Paint::new(hover, accent),
                m_active: Paint::new(dim, dim),
            },

            Control::Tab => flat(Color::CLEAR, self.accentAt(alpha::TAB_HOVER), lifted),

            Control::ActiveTab => {
                let fill: Color = get(Slot::TabActiveFill);
                flat(fill, fill.lerp(accent, mix::TAB_LIFT), self.accentAt(alpha::DIM))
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
                m_active: Paint::new(lifted, get(Slot::WidgetBorder).lerp(accent, mix::FOCUS)),
            },

            Control::Capture => {
                let [normal, lit, held]: [Paint; 3] =
                    mix::CAPTURE.map(|share| Paint::new(lifted.lerp(accent, share), hover));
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
                let lit: Paint = Paint::new(self.accentAt(alpha::HOVER), dim);
                Chrome { m_normal: plain(Color::CLEAR), m_hover: lit, m_active: lit }
            }
        }
    }

    fn accentAt(&self, alpha: f32) -> Color { self.palette.get(Slot::Accent).faded(self.look.accentAlpha(alpha)) }

    // the wash behind section headers and picked rows
    pub fn faint(&self) -> Color { self.accentAt(alpha::DIM) }

    // the edge of a block that hops to a new place
    pub(crate) fn hopGlow(&self) -> Color { self.accentAt(alpha::GLOW) }

    pub fn whisper(&self) -> Color { self.accentAt(alpha::FAINT) }

    // dividers and tactical header rules
    pub fn divider(&self) -> Color { self.accentAt(alpha::ACUTE) }

    // the rule under a title band
    pub fn glow(&self) -> Color { self.accentAt(alpha::GLOW) }

    pub fn scrollThumb(&self) -> Color { self.palette.get(Slot::ScrollThumb).faded(alpha::HOVER) }

    pub fn scrollGlow(&self) -> Color { self.palette.get(Slot::ScrollThumb).faded(alpha::GLOW) }

    pub fn panelFill(&self) -> Color { self.palette.get(Slot::Panel).faded(self.look.panel_opacity) }

    pub fn blockFill(&self) -> Color { self.palette.get(Slot::Container).faded(self.look.block_opacity) }

    pub fn sidebarFill(&self) -> Color { self.palette.get(Slot::TitleBar).faded(self.look.panel_opacity) }

    pub fn logFill(&self) -> Color { self.palette.get(Slot::TitleBar).faded(self.look.block_opacity) }

    // the sunk box behind an open disclosure
    pub fn insetFill(&self) -> Color {
        let sunk: Color = self.palette.get(Slot::Container).lerp(self.palette.get(Slot::TitleBar), mix::INSET);
        sunk.faded(self.look.block_opacity)
    }

    // text on an accent fill
    pub fn onAccent(&self) -> Color {
        let light: bool = self.palette.get(Slot::Accent).luminance() > LIGHT_ACCENT;
        self.palette.get(if light { Slot::Window } else { Slot::Text })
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
        let mut theme: Theme = Theme::default();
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
}
