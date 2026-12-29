use super::{Coat, Control, Look, Palette, Skin, Slot, Theme, Tint};
use trellis_core::math::Color;

// what a person changed over a finished style
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dress {
    pub m_look: Look,
    pub m_accent: Option<Color>,
    pub m_picks: Vec<(Slot, Color)>,
}

// which states of a control a picked slot paints
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Normal,
    Hover,
    Active,
    Edge,
    Every,
}

const CONTROLS: [Control; 6] =
    [Control::Button, Control::Dropdown, Control::DropdownOpen, Control::Field, Control::SubTab, Control::Track];

const PAINTS: [(Slot, &[Control], State); 9] = [
    (Slot::Widget, &[Control::Button, Control::Dropdown, Control::Field, Control::SubTab], State::Normal),
    (Slot::WidgetHover, &[Control::Button, Control::Dropdown, Control::Field, Control::SubTab], State::Hover),
    (Slot::WidgetPressed, &[Control::Button, Control::Dropdown, Control::Field, Control::SubTab], State::Active),
    (Slot::WidgetBorder, &CONTROLS, State::Edge),
    (Slot::CheckboxOn, &[Control::CheckOn], State::Every),
    (Slot::SliderTrack, &[Control::Track], State::Every),
    (Slot::SliderThumb, &[Control::Thumb, Control::TrackFill], State::Every),
    (Slot::TabActiveFill, &[Control::ActiveSub], State::Every),
    (Slot::AccentHover, &[Control::Primary], State::Hover),
];

impl Tint {
    fn mapped(self, palette: &Palette, change: impl Fn(Color) -> Color) -> Self {
        match self {
            Self::Fixed([_, _, _, alpha]) if alpha > 0 => {
                let [r, g, b, _]: [u8; 4] = change(self.color(palette)).toRgba8();
                Self::Fixed([r, g, b, alpha])
            }
            kept => kept,
        }
    }
}

impl Skin {
    fn coats(&mut self) -> [&mut Coat; 3] { [&mut self.normal, &mut self.hover, &mut self.active] }

    fn relit(mut self, fill: impl Fn(Tint) -> Tint, ink: impl Fn(Tint) -> Tint) -> Self {
        self.edge = self.edge.map(&fill);
        self.line = self.line.map(&fill);
        self.ink = self.ink.map(&ink);
        for coat in self.coats() {
            coat.top = coat.top.map(&fill);
            coat.bottom = coat.bottom.map(&fill);
            coat.edge = coat.edge.map(&fill);
            coat.line = coat.line.map(&fill);
            coat.ink = coat.ink.map(&ink);
        }
        self
    }

    fn painted(mut self, color: Tint, state: State) -> Self {
        if state == State::Edge {
            self.edge = Some(color);
            return self;
        }

        let states: [State; 3] = [State::Normal, State::Hover, State::Active];
        for (own, coat) in states.into_iter().zip(self.coats()) {
            if state == own || state == State::Every {
                (coat.top, coat.bottom) = (Some(color), Some(color));
            }
        }
        self
    }
}

impl Theme {
    // neutral knobs leave the style as it is
    pub fn dressed(mut self, dress: &Dress) -> Self {
        let look: Look = dress.m_look;
        if let Some(accent) = dress.m_accent {
            self.palette.set(Slot::Accent, accent);
        }

        let accent: Color = self.palette.get(Slot::Accent);
        let window: Color = self.palette.get(Slot::Window);

        self.palette.relight(&look);

        self.look = look;

        let palette: Palette = self.palette;
        let lit: Color = palette.get(Slot::Window);
        let fill = |tint: Tint| tint.mapped(&palette, |color| look.contrasted(look.surface(color, accent), lit));
        let ink = |tint: Tint| tint.mapped(&palette, |color| look.text(color, accent));
        if look.recolors() || lit != window {
            for control in Control::all() {
                let skin: Skin = self.controls.get(control).relit(fill, ink);
                self.controls.set(control, skin);
            }
        }

        for (slot, color) in &dress.m_picks {
            self.palette.set(*slot, *color);

            for (_, controls, state) in PAINTS.iter().filter(|(painted, ..)| painted == slot) {
                for control in *controls {
                    let skin: Skin = self.controls.get(*control).painted(Tint::Slot(*slot, u8::MAX), *state);
                    self.controls.set(*control, skin);
                }
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Preset;

    const RED: Color = Color::hex(0xCC2244);

    fn neutral() -> Look { Look { surface_contrast: 1.0, panel_opacity: 1.0, block_opacity: 1.0, ..Look::default() } }

    #[test]
    fn neutralKnobsKeepTheStyle() {
        let theme: Theme = Preset::Skoot.theme().unwrap();
        let dressed: Theme = theme.dressed(&Dress { m_look: neutral(), ..Dress::default() });
        for slot in Slot::all() {
            assert_eq!(dressed.palette.get(slot).toRgba8(), theme.palette.get(slot).toRgba8(), "{slot:?}");
        }
        assert_eq!(dressed.controls, theme.controls);
    }

    #[test]
    fn brightnessReachesSurfacesAndControls() {
        let theme: Theme = Preset::Skoot.theme().unwrap();
        let dressed: Theme =
            theme.dressed(&Dress { m_look: Look { brightness: 1.3, ..neutral() }, ..Dress::default() });
        assert!(dressed.palette.get(Slot::Container).m_r > theme.palette.get(Slot::Container).m_r);
        assert!(
            dressed.chrome(Control::Button).m_normal.m_fill.m_r > theme.chrome(Control::Button).m_normal.m_fill.m_r
        );
        assert_eq!(dressed.palette.get(Slot::Text), theme.palette.get(Slot::Text));
    }

    #[test]
    fn aPickedSlotPaintsItsControls() {
        let theme: Theme = Preset::Skoot.theme().unwrap();
        let dressed: Theme =
            theme.dressed(&Dress { m_look: neutral(), m_accent: Some(RED), m_picks: vec![(Slot::Widget, RED)] });
        assert_eq!(dressed.palette.get(Slot::Accent), RED);
        assert_eq!(dressed.chrome(Control::Button).m_normal.m_fill, RED);

        assert_ne!(dressed.chrome(Control::Button).m_hover.m_fill, RED);
    }
}
