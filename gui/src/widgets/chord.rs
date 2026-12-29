use crate::host::PointerButton;
use crate::input::{Bind, Key};
use std::fmt::{self, Display, Formatter};
use std::hash::{DefaultHasher, Hash, Hasher};

// the most keys one chord holds
const MOST: usize = 4;
const UNBOUND: &str = "None";
const JOIN: &str = " + ";
// first number of the buttons after the named ones
const FIRST_MOUSE: u16 = 2;

const NAMES: [(Key, &str); 15] = [
    (Key::Tab, "Tab"),
    (Key::Enter, "Enter"),
    (Key::Escape, "Escape"),
    (Key::Space, "Space"),
    (Key::Backspace, "Backspace"),
    (Key::Delete, "Delete"),
    (Key::Insert, "Insert"),
    (Key::Left, "Left"),
    (Key::Right, "Right"),
    (Key::Up, "Up"),
    (Key::Down, "Down"),
    (Key::Home, "Home"),
    (Key::End, "End"),
    (Key::PageUp, "Page Up"),
    (Key::PageDown, "Page Down"),
];

impl Display for Bind {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(Key::Function(number)) => write!(out, "F{number}"),
            Self::Key(Key::Char(letter)) => write!(out, "{}", letter.to_uppercase()),
            Self::Key(Key::Keypad(sign)) => write!(out, "Keypad {sign}"),
            Self::Key(Key::Code(code)) => write!(out, "Key {code}"),
            Self::Key(key) => {
                let name: &str = NAMES.iter().find(|(known, _)| known == key).map_or("", |(_, name)| name);
                out.write_str(name)
            }

            Self::Shift => out.write_str("Shift"),
            Self::Ctrl => out.write_str("Ctrl"),
            Self::Alt => out.write_str("Alt"),
            Self::Logo => out.write_str("Super"),
            Self::Button(button) => write!(out, "Mouse{}", mouse(*button)),
        }
    }
}

fn mouse(button: PointerButton) -> u16 {
    match button {
        PointerButton::Primary => 0,
        PointerButton::Secondary => 1,
        PointerButton::Middle => FIRST_MOUSE,
        PointerButton::Back => FIRST_MOUSE + 1,
        PointerButton::Forward => FIRST_MOUSE + 2,
        PointerButton::Other(code) => code,
    }
}

// up to four keys or mouse buttons held together, equal in any order
#[derive(Clone, Copy, Debug, Default)]
pub struct KeyChord {
    m_binds: [Option<Bind>; MOST],
}

impl KeyChord {
    // repeats and anything past the fourth are left out
    pub fn new(binds: &[Bind]) -> Self {
        let mut chord: Self = Self::default();
        for bind in binds {
            chord.hold(*bind);
        }
        chord
    }

    pub fn binds(&self) -> impl Iterator<Item = Bind> + '_ { self.m_binds.iter().flatten().copied() }

    pub fn count(&self) -> usize { self.binds().count() }

    pub fn bound(&self) -> bool { self.m_binds[0].is_some() }

    pub fn contains(&self, bind: Bind) -> bool { self.binds().any(|held| held == bind) }

    // true when every key of the other is in this one
    pub fn covers(&self, other: &Self) -> bool { other.binds().all(|bind| self.contains(bind)) }

    pub(crate) fn hold(&mut self, bind: Bind) {
        if self.contains(bind) {
            return;
        }

        if let Some(free) = self.m_binds.iter_mut().find(|held| held.is_none()) {
            *free = Some(bind);
        }
    }
}

impl PartialEq for KeyChord {
    fn eq(&self, other: &Self) -> bool { self.count() == other.count() && self.covers(other) }
}

impl Eq for KeyChord {}

impl Hash for KeyChord {
    fn hash<H: Hasher>(&self, state: &mut H) {
        let mixed: u64 = self.binds().fold(0, |mixed, bind| {
            let mut hasher: DefaultHasher = DefaultHasher::new();
            bind.hash(&mut hasher);
            mixed ^ hasher.finish()
        });
        state.write_u64(mixed);
    }
}

impl Display for KeyChord {
    fn fmt(&self, out: &mut Formatter<'_>) -> fmt::Result {
        if !self.bound() {
            return out.write_str(UNBOUND);
        }

        for (index, bind) in self.binds().enumerate() {
            if index > 0 {
                out.write_str(JOIN)?;
            }
            write!(out, "{bind}")?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    const LETTER: Bind = Bind::Key(Key::Char('i'));

    #[test]
    fn chordsReadInTheOrderTheyWereHeld() {
        assert_eq!(KeyChord::default().to_string(), "None");
        assert_eq!(KeyChord::new(&[Bind::Ctrl, LETTER]).to_string(), "Ctrl + I");
        assert_eq!(KeyChord::new(&[Bind::Button(PointerButton::Back)]).to_string(), "Mouse3");
        assert_eq!(KeyChord::new(&[Bind::Key(Key::Function(5))]).to_string(), "F5");
    }

    #[test]
    fn repeatsAndKeysPastTheFourthAreLeftOut() {
        let many: KeyChord = KeyChord::new(&[Bind::Ctrl, Bind::Ctrl, Bind::Shift, Bind::Alt, Bind::Logo, LETTER]);
        assert_eq!(many.count(), MOST);

        assert!(!many.contains(LETTER));
    }

    #[test]
    fn orderDoesNotMatterToEqualityOrHash() {
        let (one, two): (KeyChord, KeyChord) =
            (KeyChord::new(&[Bind::Ctrl, LETTER]), KeyChord::new(&[LETTER, Bind::Ctrl]));
        assert_eq!(one, two);
        assert_eq!(HashSet::from([one, two]).len(), 1);

        assert_ne!(one, KeyChord::new(&[LETTER]));
    }

    #[test]
    fn aChordCoversTheOnesInsideIt() {
        let whole: KeyChord = KeyChord::new(&[Bind::Ctrl, LETTER]);
        assert!(whole.covers(&KeyChord::new(&[LETTER])));
        assert!(!KeyChord::new(&[LETTER]).covers(&whole));
        assert!(!KeyChord::default().bound());
    }
}
