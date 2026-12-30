use std::cell::RefCell;
use trellis_gui::host::{KeyInput, Modifiers, PointerButton};
use trellis_gui::{Bind, Key, KeyChord, KeyMode};
use winit::keyboard::{Key as WindowKey, KeyCode, NamedKey, NativeKey, NativeKeyCode, PhysicalKey};

// key numbers of the host, which follow the ascii table for signs
mod code {
    pub const FIRST_SIGN: i32 = 33;
    pub const LAST_SIGN: i32 = 126;
    pub const ZERO: i32 = 48;
    pub const NINE: i32 = 57;
    pub const MOUSE: i32 = 323;
    pub const LAST_MOUSE: i32 = 329;
}

pub(crate) const CHORD: usize = 4;

struct NamedRow {
    m_code: i32,
    m_named: NamedKey,
    m_key: Key,
}

const fn row(code: i32, named: NamedKey, key: Key) -> NamedRow { NamedRow { m_code: code, m_named: named, m_key: key } }

const NAMED: [NamedRow; 27] = [
    row(9, NamedKey::Tab, Key::Tab),
    row(13, NamedKey::Enter, Key::Enter),
    row(27, NamedKey::Escape, Key::Escape),
    row(32, NamedKey::Space, Key::Space),
    row(8, NamedKey::Backspace, Key::Backspace),
    row(127, NamedKey::Delete, Key::Delete),
    row(277, NamedKey::Insert, Key::Insert),
    row(276, NamedKey::ArrowLeft, Key::Left),
    row(275, NamedKey::ArrowRight, Key::Right),
    row(273, NamedKey::ArrowUp, Key::Up),
    row(274, NamedKey::ArrowDown, Key::Down),
    row(278, NamedKey::Home, Key::Home),
    row(279, NamedKey::End, Key::End),
    row(280, NamedKey::PageUp, Key::PageUp),
    row(281, NamedKey::PageDown, Key::PageDown),
    row(282, NamedKey::F1, Key::Function(1)),
    row(283, NamedKey::F2, Key::Function(2)),
    row(284, NamedKey::F3, Key::Function(3)),
    row(285, NamedKey::F4, Key::Function(4)),
    row(286, NamedKey::F5, Key::Function(5)),
    row(287, NamedKey::F6, Key::Function(6)),
    row(288, NamedKey::F7, Key::Function(7)),
    row(289, NamedKey::F8, Key::Function(8)),
    row(290, NamedKey::F9, Key::Function(9)),
    row(291, NamedKey::F10, Key::Function(10)),
    row(292, NamedKey::F11, Key::Function(11)),
    row(293, NamedKey::F12, Key::Function(12)),
];

// enter on the keypad acts as enter
const KEYPAD_ENTER: i32 = 271;

const KEYPAD: [(KeyCode, char, i32); 16] = [
    (KeyCode::Numpad0, '0', 256),
    (KeyCode::Numpad1, '1', 257),
    (KeyCode::Numpad2, '2', 258),
    (KeyCode::Numpad3, '3', 259),
    (KeyCode::Numpad4, '4', 260),
    (KeyCode::Numpad5, '5', 261),
    (KeyCode::Numpad6, '6', 262),
    (KeyCode::Numpad7, '7', 263),
    (KeyCode::Numpad8, '8', 264),
    (KeyCode::Numpad9, '9', 265),
    (KeyCode::NumpadDecimal, '.', 266),
    (KeyCode::NumpadDivide, '/', 267),
    (KeyCode::NumpadMultiply, '*', 268),
    (KeyCode::NumpadSubtract, '-', 269),
    (KeyCode::NumpadAdd, '+', 270),
    (KeyCode::NumpadEqual, '=', 272),
];

const DIGITS: [KeyCode; 10] = [
    KeyCode::Digit0,
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

struct HeldRow {
    m_code: i32,
    m_named: NamedKey,
    m_bind: Bind,
    m_flag: Modifiers,
}

const LOGO: Modifiers = Modifiers { m_logo: true, ..Modifiers::NONE };

const fn held(code: i32, named: NamedKey, bind: Bind, flag: Modifiers) -> HeldRow {
    HeldRow { m_code: code, m_named: named, m_bind: bind, m_flag: flag }
}

// first row of a modifier is its usual side
const HELD: [HeldRow; 11] = [
    held(304, NamedKey::Shift, Bind::Shift, Modifiers::SHIFT),
    held(303, NamedKey::Shift, Bind::Shift, Modifiers::SHIFT),
    held(306, NamedKey::Control, Bind::Ctrl, Modifiers::CTRL),
    held(305, NamedKey::Control, Bind::Ctrl, Modifiers::CTRL),
    held(308, NamedKey::Alt, Bind::Alt, Modifiers::ALT),
    held(307, NamedKey::Alt, Bind::Alt, Modifiers::ALT),
    held(313, NamedKey::AltGraph, Bind::Alt, Modifiers::ALT),
    held(311, NamedKey::Super, Bind::Logo, LOGO),
    held(312, NamedKey::Super, Bind::Logo, LOGO),
    held(310, NamedKey::Super, Bind::Logo, LOGO),
    held(309, NamedKey::Super, Bind::Logo, LOGO),
];

const BUTTONS: [PointerButton; 5] = [
    PointerButton::Primary,
    PointerButton::Secondary,
    PointerButton::Middle,
    PointerButton::Back,
    PointerButton::Forward,
];

pub(crate) fn button(index: i32) -> Option<PointerButton> {
    let index: usize = usize::try_from(index).ok()?;
    Some(BUTTONS.get(index).copied().unwrap_or(PointerButton::Other(index as u16)))
}

fn sign(code: i32) -> Option<char> {
    let signs: std::ops::RangeInclusive<i32> = code::FIRST_SIGN..=code::LAST_SIGN;
    signs.contains(&code).then(|| char::from(code as u8))
}

pub(crate) fn input(code: i32, pressed: bool, repeat: bool) -> KeyInput {
    let (key, place): (WindowKey, PhysicalKey) = pair(code);
    KeyInput { m_key: key, m_code: place, m_pressed: pressed, m_repeat: repeat }
}

fn pair(code: i32) -> (WindowKey, PhysicalKey) {
    let nowhere: PhysicalKey = PhysicalKey::Unidentified(NativeKeyCode::Unidentified);
    if let Some(row) = NAMED.iter().find(|row| row.m_code == code) {
        return (WindowKey::Named(row.m_named), nowhere);
    }

    if let Some(row) = HELD.iter().find(|row| row.m_code == code) {
        return (WindowKey::Named(row.m_named), nowhere);
    }

    if code == KEYPAD_ENTER {
        return (WindowKey::Named(NamedKey::Enter), nowhere);
    }

    if let Some((place, letter, _)) = KEYPAD.iter().find(|(_, _, known)| *known == code) {
        return (WindowKey::Character(letter.to_string().into()), PhysicalKey::Code(*place));
    }

    let place: PhysicalKey = if (code::ZERO..=code::NINE).contains(&code) {
        PhysicalKey::Code(DIGITS[(code - code::ZERO) as usize])
    } else {
        nowhere
    };
    match sign(code) {
        Some(letter) => (WindowKey::Character(letter.to_string().into()), place),
        None => (WindowKey::Unidentified(NativeKey::Windows(code as u16)), place),
    }
}

// modifiers held, with the side pressed last so a chord names the right key
#[derive(Clone, Debug, Default)]
struct Sides {
    m_down: Vec<i32>,
    m_last: Vec<i32>,
}

impl Sides {
    fn note(&mut self, code: i32, pressed: bool) {
        if !HELD.iter().any(|row| row.m_code == code) {
            return;
        }

        self.m_down.retain(|down| *down != code);

        if pressed {
            self.m_down.push(code);

            self.m_last.retain(|last| *last != code);
            self.m_last.push(code);
        }
    }

    fn clear(&mut self) { self.m_down.clear(); }

    fn flags(&self) -> Modifiers {
        HELD.iter()
            .filter(|row| self.m_down.contains(&row.m_code))
            .fold(Modifiers::NONE, |flags, row| flags.with(row.m_flag))
    }

    fn code(&self, bind: Bind) -> Option<i32> {
        let sides = || HELD.iter().filter(move |row| row.m_bind == bind).map(|row| row.m_code);
        self.m_last.iter().rev().copied().find(|last| sides().any(|side| side == *last)).or_else(|| sides().next())
    }

    fn codes(&self, chord: &KeyChord) -> [i32; CHORD] {
        let mut codes: [i32; CHORD] = [0; CHORD];
        for (slot, code) in codes.iter_mut().zip(chord.binds().filter_map(|bind| self.number(bind))) {
            *slot = code;
        }
        codes
    }

    fn number(&self, bind: Bind) -> Option<i32> {
        match bind {
            Bind::Button(button) => Some(code::MOUSE + mouse(button)),
            Bind::Key(Key::Char(letter)) => i32::try_from(u32::from(letter)).ok(),
            Bind::Key(Key::Code(code)) => Some(i32::from(code)),

            Bind::Key(Key::Keypad(letter)) => {
                KEYPAD.iter().find(|(_, known, _)| *known == letter).map(|(_, _, code)| *code)
            }

            Bind::Key(key) => NAMED.iter().find(|row| row.m_key == key).map(|row| row.m_code),
            Bind::Shift | Bind::Ctrl | Bind::Alt | Bind::Logo => self.code(bind),
        }
    }
}

thread_local! {
    static SIDES: RefCell<Sides> = RefCell::new(Sides::default());
}

pub(crate) fn note(code: i32, pressed: bool) { SIDES.with_borrow_mut(|sides| sides.note(code, pressed)); }

pub(crate) fn clear() { SIDES.with_borrow_mut(Sides::clear); }

pub(crate) fn flags() -> Modifiers { SIDES.with_borrow(Sides::flags) }

// chord as host codes, zero fills the rest
pub(crate) fn sided(chord: &KeyChord) -> [i32; CHORD] { SIDES.with_borrow(|sides| sides.codes(chord)) }

fn mouse(button: PointerButton) -> i32 {
    match button {
        PointerButton::Other(index) => i32::from(index),
        known => BUTTONS.iter().position(|button| *button == known).unwrap_or(0) as i32,
    }
}

fn bind(code: i32) -> Option<Bind> {
    if code <= 0 {
        return None;
    }

    if (code::MOUSE..=code::LAST_MOUSE).contains(&code) {
        return button(code - code::MOUSE).map(Bind::Button);
    }

    if let Some(row) = HELD.iter().find(|row| row.m_code == code) {
        return Some(row.m_bind);
    }

    if code == KEYPAD_ENTER {
        return Some(Bind::Key(Key::Enter));
    }

    let named: Option<Key> = NAMED.iter().find(|row| row.m_code == code).map(|row| row.m_key);
    let keypad: Option<Key> =
        KEYPAD.iter().find(|(_, _, known)| *known == code).map(|(_, letter, _)| Key::Keypad(*letter));
    let key: Key = named.or(keypad).or_else(|| sign(code).map(Key::Char)).unwrap_or(Key::Code(code as u16));
    Some(Bind::Key(key))
}

pub(crate) fn mode(index: i32) -> KeyMode { usize::try_from(index).ok().and_then(KeyMode::at).unwrap_or_default() }

pub(crate) fn chord(codes: &[i32]) -> KeyChord {
    let binds: Vec<Bind> = codes.iter().filter_map(|code| bind(*code)).collect();
    KeyChord::new(&binds)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chordsSurviveTheTripThroughHostCodes() {
        for codes in [[304, 105, 0, 0], [306, 325, 0, 0], [282, 0, 0, 0], [261, 53, 0, 0], [300, 0, 0, 0]] {
            assert_eq!(Sides::default().codes(&chord(&codes)), codes);
        }
        assert!(!chord(&[0, 0, 0, 0]).bound());
    }

    #[test]
    fn theSidePressedLastIsTheOneBound() {
        let mut sides: Sides = Sides::default();
        sides.note(303, true);

        assert!(sides.flags().m_shift);

        sides.note(303, false);

        assert!(!sides.flags().m_shift);

        assert_eq!(sides.codes(&chord(&[304, 0, 0, 0])), [303, 0, 0, 0]);
    }

    #[test]
    fn keypadCodesFollowTheirRow() {
        assert!(KEYPAD.iter().take(15).enumerate().all(|(index, row)| row.2 == KEYPAD[0].2 + index as i32));
    }
}
