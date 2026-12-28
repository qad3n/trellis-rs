use crate::host::{KeyInput, Modifiers, PointerButton, RawInput};
use trellis_core::Vec2;
use winit::keyboard::{Key as WindowKey, NamedKey};

// pointer thresholds in logical pixels and seconds
mod limits {
    pub const DRAG_DISTANCE: f32 = 4.0;
    pub const DOUBLE_DISTANCE: f32 = 6.0;
    pub const DOUBLE_SECONDS: f64 = 0.4;
}

const BUTTONS: [PointerButton; 3] = [PointerButton::Primary, PointerButton::Secondary, PointerButton::Middle];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Tab,
    Enter,
    Escape,
    Space,
    Backspace,
    Delete,
    Insert,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
    Function(u8),
    Char(char),
}

const NAMED: [(NamedKey, Key); 27] = [
    (NamedKey::Tab, Key::Tab),
    (NamedKey::Enter, Key::Enter),
    (NamedKey::Escape, Key::Escape),
    (NamedKey::Space, Key::Space),
    (NamedKey::Backspace, Key::Backspace),
    (NamedKey::Delete, Key::Delete),
    (NamedKey::Insert, Key::Insert),
    (NamedKey::ArrowLeft, Key::Left),
    (NamedKey::ArrowRight, Key::Right),
    (NamedKey::ArrowUp, Key::Up),
    (NamedKey::ArrowDown, Key::Down),
    (NamedKey::Home, Key::Home),
    (NamedKey::End, Key::End),
    (NamedKey::PageUp, Key::PageUp),
    (NamedKey::PageDown, Key::PageDown),
    (NamedKey::F1, Key::Function(1)),
    (NamedKey::F2, Key::Function(2)),
    (NamedKey::F3, Key::Function(3)),
    (NamedKey::F4, Key::Function(4)),
    (NamedKey::F5, Key::Function(5)),
    (NamedKey::F6, Key::Function(6)),
    (NamedKey::F7, Key::Function(7)),
    (NamedKey::F8, Key::Function(8)),
    (NamedKey::F9, Key::Function(9)),
    (NamedKey::F10, Key::Function(10)),
    (NamedKey::F11, Key::Function(11)),
    (NamedKey::F12, Key::Function(12)),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub m_key: Key,
    pub m_mods: Modifiers,
}

impl Shortcut {
    pub const fn new(key: Key, mods: Modifiers) -> Self { Self { m_key: key, m_mods: mods } }

    pub const fn plain(key: Key) -> Self { Self::new(key, Modifiers::NONE) }

    pub const fn command(key: Key) -> Self { Self::new(key, Modifiers::COMMAND) }

    pub fn matches(&self, press: &KeyPress) -> bool { press.m_key == self.m_key && press.m_mods == self.m_mods }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyPress {
    pub m_key: Key,
    pub m_mods: Modifiers,
    pub m_repeat: bool,
}

// one pointer button across frames, positions in logical pixels
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Button {
    pub m_down: bool,
    pub m_pressed: bool,
    pub m_released: bool,
    pub m_double: bool,
    pub m_origin: Option<Vec2>,
    pub m_dragging: bool,
    pub m_dragStarted: bool,
    pub m_dragEnded: bool,
    m_lastPress: Option<(f64, Vec2)>,
}

impl Button {
    const IDLE: Self = Self {
        m_down: false,
        m_pressed: false,
        m_released: false,
        m_double: false,
        m_origin: None,
        m_dragging: false,
        m_dragStarted: false,
        m_dragEnded: false,
        m_lastPress: None,
    };

    fn step(&mut self) {
        self.m_pressed = false;
        self.m_released = false;
        self.m_double = false;
        self.m_dragStarted = false;
        self.m_dragEnded = false;
    }

    fn apply(&mut self, pressed: bool, at: Option<Vec2>, now: f64) {
        if !pressed {
            self.m_down = false;
            self.m_released = true;
            self.m_dragEnded = self.m_dragging;
            self.m_dragging = false;
            return;
        }

        let double: bool = match (self.m_lastPress, at) {
            (Some((time, position)), Some(at)) => {
                now - time <= limits::DOUBLE_SECONDS && position.distance(at) <= limits::DOUBLE_DISTANCE
            }

            _ => false,
        };
        self.m_down = true;
        self.m_pressed = true;
        self.m_double = double;
        self.m_origin = at;
        self.m_dragging = false;

        // a third click starts a new pair instead of counting as another double
        self.m_lastPress = if double {
            None
        } else {
            at.map(|position| (now, position))
        };
    }

    fn track(&mut self, pointer: Option<Vec2>) {
        let (Some(origin), Some(pointer)) = (self.m_origin, pointer) else {
            return;
        };

        let moved: bool = self.m_down && !self.m_dragging && origin.distance(pointer) > limits::DRAG_DISTANCE;
        if moved {
            self.m_dragging = true;
            self.m_dragStarted = true;
        }
    }
}

// what the framework reads each frame, built from the host's raw input in logical pixels
#[derive(Clone, Debug, Default)]
pub struct Input {
    m_pointer: Option<Vec2>,
    m_delta: Vec2,
    m_buttons: [Button; 3],
    m_wheel: Vec2,
    m_keys: Vec<KeyPress>,
    m_mods: Modifiers,
    m_text: String,
    m_preedit: Option<String>,
    m_focused: bool,
}

impl Input {
    pub fn new() -> Self { Self::default() }

    // scale is device pixels per logical pixel, the window's factor times the interface zoom
    pub fn update(&mut self, raw: &RawInput, scale: f32, now: f64) {
        let pointer: Option<Vec2> = raw.m_pointer.map(|position| position / scale);
        self.m_delta = match (self.m_pointer, pointer) {
            (Some(from), Some(to)) => to - from,
            _ => Vec2::ZERO,
        };
        self.m_pointer = pointer;
        self.m_wheel = raw.m_wheel / scale;
        self.m_mods = raw.m_modifiers;
        self.m_focused = raw.m_focused;

        for button in &mut self.m_buttons {
            button.step();
        }

        for event in &raw.m_buttons {
            let Some(index) = BUTTONS.iter().position(|button| *button == event.m_button) else {
                continue;
            };

            let at: Option<Vec2> = event.m_position.map(|position| position / scale).or(pointer);
            self.m_buttons[index].apply(event.m_pressed, at, now);
        }

        for button in &mut self.m_buttons {
            button.track(pointer);
        }

        self.m_keys.clear();

        let mods: Modifiers = self.m_mods;
        self.m_keys.extend(raw.m_keys.iter().filter_map(|key| press(key, mods)));

        self.m_text.clear();
        if !self.m_mods.command() {
            self.m_text.extend(raw.m_text.chars().filter(|character| !character.is_control()));
        }
        self.m_text.push_str(&raw.m_commit);

        self.m_preedit = raw.m_preedit.clone();
    }

    pub fn pointer(&self) -> Option<Vec2> { self.m_pointer }

    pub fn delta(&self) -> Vec2 { self.m_delta }

    pub fn wheel(&self) -> Vec2 { self.m_wheel }

    // the wheel movement, cleared so an outer scroll area does not move as well
    pub fn takeWheel(&mut self) -> Vec2 { std::mem::take(&mut self.m_wheel) }

    pub fn mods(&self) -> Modifiers { self.m_mods }

    pub fn text(&self) -> &str { &self.m_text }

    pub fn preedit(&self) -> Option<&str> { self.m_preedit.as_deref() }

    pub fn focused(&self) -> bool { self.m_focused }

    pub fn keys(&self) -> &[KeyPress] { &self.m_keys }

    pub fn button(&self, button: PointerButton) -> &Button {
        match BUTTONS.iter().position(|known| *known == button) {
            Some(index) => &self.m_buttons[index],
            None => &Button::IDLE,
        }
    }

    pub fn pressed(&self, key: Key) -> bool { self.m_keys.iter().any(|press| press.m_key == key) }

    pub fn shortcut(&self, shortcut: Shortcut) -> bool { self.m_keys.iter().any(|press| shortcut.matches(press)) }

    // like shortcut but removes the press so nothing else on the frame acts on it
    pub fn take(&mut self, shortcut: Shortcut) -> bool {
        let Some(index) = self.m_keys.iter().position(|press| shortcut.matches(press)) else {
            return false;
        };

        self.m_keys.remove(index);
        true
    }

    pub fn retainKeys(&mut self, keep: impl FnMut(&KeyPress) -> bool) { self.m_keys.retain(keep); }

    pub fn takeText(&mut self) -> String { std::mem::take(&mut self.m_text) }
}

fn press(input: &KeyInput, mods: Modifiers) -> Option<KeyPress> {
    if !input.m_pressed {
        return None;
    }

    let key: Key = match &input.m_key {
        WindowKey::Named(named) => NAMED.iter().find(|(known, _)| known == named).map(|(_, key)| *key)?,
        WindowKey::Character(text) => Key::Char(text.chars().next()?.to_lowercase().next()?),
        _ => return None,
    };
    Some(KeyPress { m_key: key, m_mods: mods, m_repeat: input.m_repeat })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::host::ButtonInput;
    use winit::keyboard::{NativeKeyCode, PhysicalKey, SmolStr};

    fn raw() -> RawInput {
        let mut raw: RawInput = RawInput::new(2.0);
        raw.m_pointer = Some(Vec2::new(20.0, 20.0));
        raw
    }

    fn click(raw: &mut RawInput, pressed: bool) {
        raw.m_buttons.push(ButtonInput {
            m_button: PointerButton::Primary,
            m_pressed: pressed,
            m_position: raw.m_pointer,
        });
    }

    fn key(key: WindowKey) -> KeyInput {
        KeyInput {
            m_key: key,
            m_code: PhysicalKey::Unidentified(NativeKeyCode::Unidentified),
            m_pressed: true,
            m_repeat: false,
        }
    }

    #[test]
    fn pointerIsInLogicalPixels() {
        let mut input: Input = Input::new();
        let frame: RawInput = raw();
        input.update(&frame, frame.m_scale, 0.0);

        assert_eq!(input.pointer(), Some(Vec2::new(10.0, 10.0)));
    }

    #[test]
    fn twoQuickPressesMakeADoubleClickButAThirdDoesNot() {
        let mut input: Input = Input::new();
        let mut frame: RawInput = raw();
        for (index, time) in [0.0, 0.2, 0.3].into_iter().enumerate() {
            frame.m_buttons.clear();

            click(&mut frame, true);
            click(&mut frame, false);

            input.update(&frame, frame.m_scale, time);

            let primary: &Button = input.button(PointerButton::Primary);
            assert!(primary.m_pressed && primary.m_released);

            assert_eq!(primary.m_double, index == 1);
        }
    }

    #[test]
    fn dragStartsPastTheThresholdAndEndsOnRelease() {
        let mut input: Input = Input::new();
        let mut frame: RawInput = raw();
        click(&mut frame, true);

        input.update(&frame, frame.m_scale, 0.0);

        assert!(!input.button(PointerButton::Primary).m_dragging);

        frame.m_buttons.clear();

        frame.m_pointer = Some(Vec2::new(40.0, 20.0));

        input.update(&frame, frame.m_scale, 0.1);

        let primary: Button = *input.button(PointerButton::Primary);
        assert!(primary.m_dragging && primary.m_dragStarted);

        assert_eq!(input.delta(), Vec2::new(10.0, 0.0));

        click(&mut frame, false);

        input.update(&frame, frame.m_scale, 0.2);

        let primary: Button = *input.button(PointerButton::Primary);
        assert!(!primary.m_dragging && primary.m_dragEnded && primary.m_released);
    }

    #[test]
    fn keysMapAndShortcutsCanBeTaken() {
        let mut input: Input = Input::new();
        let mut frame: RawInput = raw();
        frame.m_keys.push(key(WindowKey::Character(SmolStr::new("S"))));
        frame.m_keys.push(key(WindowKey::Named(NamedKey::Tab)));

        frame.m_modifiers = Modifiers::COMMAND;

        frame.m_text.push('\u{13}');

        input.update(&frame, frame.m_scale, 0.0);

        assert!(input.text().is_empty());
        assert!(input.pressed(Key::Tab));
        assert!(input.take(Shortcut::command(Key::Char('s'))));
        assert!(!input.shortcut(Shortcut::command(Key::Char('s'))));
    }
}
