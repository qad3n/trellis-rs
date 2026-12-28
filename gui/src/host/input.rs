use trellis_core::Vec2;
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::keyboard::{Key, ModifiersState, PhysicalKey};

// one wheel notch in logical pixels
const LINE_PIXELS: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PointerButton {
    Primary,
    Secondary,
    Middle,
    Back,
    Forward,
    Other(u16),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ButtonInput {
    pub m_button: PointerButton,
    pub m_pressed: bool,
    pub m_position: Option<Vec2>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyInput {
    pub m_key: Key,
    pub m_code: PhysicalKey,
    pub m_pressed: bool,
    pub m_repeat: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Modifiers {
    pub m_shift: bool,
    pub m_ctrl: bool,
    pub m_alt: bool,
    pub m_logo: bool,
}

impl Modifiers {
    pub const NONE: Self = Self { m_shift: false, m_ctrl: false, m_alt: false, m_logo: false };
    pub const SHIFT: Self = Self { m_shift: true, ..Self::NONE };
    pub const CTRL: Self = Self { m_ctrl: true, ..Self::NONE };
    pub const ALT: Self = Self { m_alt: true, ..Self::NONE };
    // the platform command key so shortcuts read the same on every system
    pub const COMMAND: Self = if cfg!(target_os = "macos") {
        Self { m_logo: true, ..Self::NONE }
    } else {
        Self::CTRL
    };

    pub const fn with(self, other: Self) -> Self {
        Self {
            m_shift: self.m_shift || other.m_shift,
            m_ctrl: self.m_ctrl || other.m_ctrl,
            m_alt: self.m_alt || other.m_alt,
            m_logo: self.m_logo || other.m_logo,
        }
    }

    // ctrl or logo is held so typed characters are shortcuts and not text
    pub const fn command(self) -> bool { self.m_ctrl || self.m_logo }
}

// what one window heard since its last frame with positions in physical pixels
#[derive(Clone, Debug)]
pub struct RawInput {
    pub m_pointer: Option<Vec2>,
    pub m_held: Vec<PointerButton>,
    pub m_buttons: Vec<ButtonInput>,
    pub m_wheel: Vec2,
    pub m_keys: Vec<KeyInput>,
    pub m_modifiers: Modifiers,
    pub m_text: String,
    pub m_commit: String,
    pub m_preedit: Option<String>,
    pub m_focused: bool,
    pub m_scale: f32,
}

impl RawInput {
    pub fn new(scale: f32) -> Self {
        Self {
            m_pointer: None,
            m_held: Vec::new(),
            m_buttons: Vec::new(),
            m_wheel: Vec2::ZERO,
            m_keys: Vec::new(),
            m_modifiers: Modifiers::default(),
            m_text: String::new(),
            m_commit: String::new(),
            m_preedit: None,
            m_focused: true,
            m_scale: scale,
        }
    }

    // takes one window event and says whether it was input worth a redraw
    pub fn apply(&mut self, event: &WindowEvent) -> bool {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                self.m_pointer = Some(Vec2::new(position.x as f32, position.y as f32));
            }

            WindowEvent::CursorLeft { .. } => self.m_pointer = None,

            WindowEvent::MouseInput { state, button, .. } => {
                self.button(pointerButton(*button), *state == ElementState::Pressed);
            }

            WindowEvent::MouseWheel { delta, .. } => {
                let pixels: Vec2 = match delta {
                    MouseScrollDelta::LineDelta(x, y) => Vec2::new(*x, *y) * LINE_PIXELS * self.m_scale,
                    MouseScrollDelta::PixelDelta(position) => Vec2::new(position.x as f32, position.y as f32),
                };
                self.m_wheel += pixels;
            }

            WindowEvent::KeyboardInput { event, .. } => {
                let pressed: bool = event.state == ElementState::Pressed;
                if pressed && let Some(text) = &event.text {
                    self.m_text.push_str(text);
                }
                self.m_keys.push(KeyInput {
                    m_key: event.logical_key.clone(),
                    m_code: event.physical_key,
                    m_pressed: pressed,
                    m_repeat: event.repeat,
                });
            }

            WindowEvent::ModifiersChanged(modifiers) => self.m_modifiers = modifierFlags(modifiers.state()),
            WindowEvent::Ime(ime) => self.ime(ime),
            WindowEvent::Focused(focused) => self.focus(*focused),
            _ => return false,
        }
        true
    }

    pub fn button(&mut self, button: PointerButton, pressed: bool) {
        self.m_held.retain(|held| *held != button);
        if pressed {
            self.m_held.push(button);
        }
        self.m_buttons.push(ButtonInput { m_button: button, m_pressed: pressed, m_position: self.m_pointer });
    }

    // a lost focus never sees the releases so everything held lets go here
    pub fn focus(&mut self, focused: bool) {
        self.m_focused = focused;

        if focused {
            return;
        }

        for button in std::mem::take(&mut self.m_held) {
            self.m_buttons.push(ButtonInput { m_button: button, m_pressed: false, m_position: self.m_pointer });
        }
        self.m_modifiers = Modifiers::default();
        self.m_preedit = None;
    }

    // clears what only lasts one frame and keeps held state
    pub fn endFrame(&mut self) {
        self.m_buttons.clear();

        self.m_wheel = Vec2::ZERO;

        self.m_keys.clear();

        self.m_text.clear();

        self.m_commit.clear();
    }

    fn ime(&mut self, ime: &Ime) {
        match ime {
            Ime::Preedit(text, _) if text.is_empty() => self.m_preedit = None,
            Ime::Preedit(text, _) => self.m_preedit = Some(text.clone()),

            Ime::Commit(text) => {
                self.m_commit.push_str(text);

                self.m_preedit = None;
            }

            Ime::Enabled | Ime::Disabled => self.m_preedit = None,
        }
    }
}

fn pointerButton(button: MouseButton) -> PointerButton {
    match button {
        MouseButton::Left => PointerButton::Primary,
        MouseButton::Right => PointerButton::Secondary,
        MouseButton::Middle => PointerButton::Middle,
        MouseButton::Back => PointerButton::Back,
        MouseButton::Forward => PointerButton::Forward,
        MouseButton::Other(code) => PointerButton::Other(code),
    }
}

fn modifierFlags(state: ModifiersState) -> Modifiers {
    Modifiers {
        m_shift: state.shift_key(),
        m_ctrl: state.control_key(),
        m_alt: state.alt_key(),
        m_logo: state.super_key(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heldButtonsOutliveTheFrameButPressesDoNot() {
        let mut input: RawInput = RawInput::new(1.0);
        input.button(PointerButton::Primary, true);

        input.m_text.push('a');

        input.m_wheel = Vec2::ONE;

        input.endFrame();

        assert_eq!(input.m_held, vec![PointerButton::Primary]);

        assert!(input.m_buttons.is_empty() && input.m_text.is_empty());

        assert_eq!(input.m_wheel, Vec2::ZERO);
    }

    #[test]
    fn losingFocusReleasesHeldButtons() {
        let mut input: RawInput = RawInput::new(1.0);
        input.button(PointerButton::Secondary, true);

        input.m_modifiers.m_shift = true;

        input.focus(false);

        assert!(input.m_held.is_empty() && !input.m_focused);

        assert_eq!(input.m_buttons.last().map(|press| press.m_pressed), Some(false));
        assert_eq!(input.m_modifiers, Modifiers::default());
    }

    #[test]
    fn pressingTwiceKeepsOneHeldEntry() {
        let mut input: RawInput = RawInput::new(1.0);
        input.button(PointerButton::Primary, true);
        input.button(PointerButton::Primary, true);

        assert_eq!(input.m_held.len(), 1);

        input.button(PointerButton::Primary, false);

        assert!(input.m_held.is_empty());
    }

    #[test]
    fn imeCommitClearsThePreedit() {
        let mut input: RawInput = RawInput::new(1.0);
        input.ime(&Ime::Preedit("ka".to_string(), None));

        assert_eq!(input.m_preedit.as_deref(), Some("ka"));

        input.ime(&Ime::Commit("か".to_string()));

        assert_eq!((input.m_commit.as_str(), input.m_preedit.is_none()), ("か", true));
    }
}
