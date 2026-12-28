use crate::error::GuiError;
use crate::host::Modifiers;
use trellis_core::Vec2;
use winit::keyboard::{Key, NamedKey, SmolStr};

mod mark {
    pub const STEP: char = ':';
    pub const NTH: char = '#';
    pub const POINT: char = ',';
    pub const CHORD: char = '+';
    pub const TO: char = '>';
}

// a widget named in a step, the nth match when several share the label
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub m_label: String,
    pub m_nth: usize,
}

// a key with the modifiers held while it is pressed
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Chord {
    pub m_key: Key,
    pub m_mods: Modifiers,
}

// one scripted input, points and distances in logical pixels
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Click(Target),
    RightClick(Target),
    At(Vec2),
    Key(Chord),
    Type(String),
    Drag(Vec2, Vec2),
    Wheel(f32),
    Wait(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verb {
    Click,
    RightClick,
    At,
    Key,
    Type,
    Drag,
    Wheel,
    Wait,
}

struct VerbRow {
    m_verb: Verb,
    m_token: &'static str,
}

const VERBS: [VerbRow; 8] = [
    VerbRow { m_verb: Verb::Click, m_token: "click" },
    VerbRow { m_verb: Verb::RightClick, m_token: "rclick" },
    VerbRow { m_verb: Verb::At, m_token: "at" },
    VerbRow { m_verb: Verb::Key, m_token: "key" },
    VerbRow { m_verb: Verb::Type, m_token: "type" },
    VerbRow { m_verb: Verb::Drag, m_token: "drag" },
    VerbRow { m_verb: Verb::Wheel, m_token: "wheel" },
    VerbRow { m_verb: Verb::Wait, m_token: "wait" },
];

struct HeldRow {
    m_token: &'static str,
    m_mods: Modifiers,
}

// the keys a chord may hold, written before the key as in ctrl+shift+z
const HELD: [HeldRow; 4] = [
    HeldRow { m_token: "ctrl", m_mods: Modifiers::COMMAND },
    HeldRow { m_token: "shift", m_mods: Modifiers::SHIFT },
    HeldRow { m_token: "alt", m_mods: Modifiers::ALT },
    HeldRow { m_token: "logo", m_mods: Modifiers { m_logo: true, ..Modifiers::NONE } },
];

struct NamedRow {
    m_token: &'static str,
    m_key: NamedKey,
}

const NAMED: [NamedRow; 29] = [
    NamedRow { m_token: "enter", m_key: NamedKey::Enter },
    NamedRow { m_token: "escape", m_key: NamedKey::Escape },
    NamedRow { m_token: "esc", m_key: NamedKey::Escape },
    NamedRow { m_token: "tab", m_key: NamedKey::Tab },
    NamedRow { m_token: "space", m_key: NamedKey::Space },
    NamedRow { m_token: "backspace", m_key: NamedKey::Backspace },
    NamedRow { m_token: "delete", m_key: NamedKey::Delete },
    NamedRow { m_token: "insert", m_key: NamedKey::Insert },
    NamedRow { m_token: "left", m_key: NamedKey::ArrowLeft },
    NamedRow { m_token: "right", m_key: NamedKey::ArrowRight },
    NamedRow { m_token: "up", m_key: NamedKey::ArrowUp },
    NamedRow { m_token: "down", m_key: NamedKey::ArrowDown },
    NamedRow { m_token: "home", m_key: NamedKey::Home },
    NamedRow { m_token: "end", m_key: NamedKey::End },
    NamedRow { m_token: "pageup", m_key: NamedKey::PageUp },
    NamedRow { m_token: "pagedown", m_key: NamedKey::PageDown },
    NamedRow { m_token: "f1", m_key: NamedKey::F1 },
    NamedRow { m_token: "f2", m_key: NamedKey::F2 },
    NamedRow { m_token: "f3", m_key: NamedKey::F3 },
    NamedRow { m_token: "f4", m_key: NamedKey::F4 },
    NamedRow { m_token: "f5", m_key: NamedKey::F5 },
    NamedRow { m_token: "f6", m_key: NamedKey::F6 },
    NamedRow { m_token: "f7", m_key: NamedKey::F7 },
    NamedRow { m_token: "f8", m_key: NamedKey::F8 },
    NamedRow { m_token: "f9", m_key: NamedKey::F9 },
    NamedRow { m_token: "f10", m_key: NamedKey::F10 },
    NamedRow { m_token: "f11", m_key: NamedKey::F11 },
    NamedRow { m_token: "f12", m_key: NamedKey::F12 },
    NamedRow { m_token: "del", m_key: NamedKey::Delete },
];

// the steps of a headless run in order
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Script {
    pub m_steps: Vec<Step>,
}

impl Script {
    // one step a word as in click:Save key:ctrl+z drag:10,10>80,40
    pub fn parse<S: AsRef<str>>(words: impl IntoIterator<Item = S>) -> Result<Self, GuiError> {
        let mut steps: Vec<Step> = Vec::new();
        for word in words {
            steps.push(step(word.as_ref())?);
        }
        Ok(Self { m_steps: steps })
    }
}

fn fail(text: String) -> GuiError { GuiError::Script(text) }

fn step(word: &str) -> Result<Step, GuiError> {
    let (token, rest): (&str, &str) =
        word.split_once(mark::STEP).ok_or_else(|| fail(format!("a step is verb:value, got {word}")))?;
    let verb: Verb = VERBS
        .iter()
        .find(|row| row.m_token == token)
        .map(|row| row.m_verb)
        .ok_or_else(|| fail(format!("unknown step {token}")))?;
    let parsed: Step = match verb {
        Verb::Click => Step::Click(target(rest)?),
        Verb::RightClick => Step::RightClick(target(rest)?),
        Verb::At => Step::At(point(rest, "at")?),
        Verb::Key => Step::Key(chord(rest)?),
        Verb::Type => Step::Type(rest.to_string()),
        Verb::Drag => {
            let (from, to): (&str, &str) =
                rest.split_once(mark::TO).ok_or_else(|| fail("drag takes x,y>x,y".to_string()))?;
            Step::Drag(point(from, "drag")?, point(to, "drag")?)
        }
        Verb::Wheel => Step::Wheel(number(rest, "wheel")?),
        Verb::Wait => Step::Wait(number(rest, "wait")?),
    };
    Ok(parsed)
}

fn number<T: std::str::FromStr>(text: &str, what: &str) -> Result<T, GuiError> {
    text.trim().parse().map_err(|_| fail(format!("{what} must be a number, got {text}")))
}

fn point(text: &str, what: &str) -> Result<Vec2, GuiError> {
    let (x, y): (&str, &str) =
        text.split_once(mark::POINT).ok_or_else(|| fail(format!("{what} takes x,y, got {text}")))?;
    Ok(Vec2::new(number(x, what)?, number(y, what)?))
}

// a label with an optional #n picking the nth match
fn target(text: &str) -> Result<Target, GuiError> {
    if text.is_empty() {
        return Err(fail("a click needs a label".to_string()));
    }

    let split: Option<(&str, usize)> = text
        .rsplit_once(mark::NTH)
        .and_then(|(label, nth)| nth.parse::<usize>().ok().map(|nth| (label, nth)))
        .filter(|(label, _)| !label.is_empty());
    let (label, nth): (&str, usize) = split.unwrap_or((text, 0));
    Ok(Target { m_label: label.to_string(), m_nth: nth })
}

fn chord(text: &str) -> Result<Chord, GuiError> {
    let mut parts: Vec<&str> = text.split(mark::CHORD).collect();
    let last: &str = parts.pop().filter(|last| !last.is_empty()).ok_or_else(|| fail("key needs a key".to_string()))?;
    let mut mods: Modifiers = Modifiers::NONE;
    for part in parts {
        let lower: String = part.to_lowercase();
        let held: &HeldRow =
            HELD.iter().find(|row| row.m_token == lower).ok_or_else(|| fail(format!("unknown modifier {part}")))?;
        mods = mods.with(held.m_mods);
    }
    Ok(Chord { m_key: key(last)?, m_mods: mods })
}

fn key(name: &str) -> Result<Key, GuiError> {
    let lower: String = name.to_lowercase();
    if let Some(row) = NAMED.iter().find(|row| row.m_token == lower) {
        return Ok(Key::Named(row.m_key));
    }

    let mut chars: std::str::Chars<'_> = lower.chars();
    match (chars.next(), chars.next()) {
        (Some(single), None) => Ok(Key::Character(SmolStr::new(single.to_string()))),
        _ => Err(fail(format!("unknown key {name}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyVerbParses() {
        let script: Script = Script::parse([
            "click:Save#1",
            "rclick:Row 3",
            "at:10,20",
            "key:ctrl+shift+z",
            "type:hello there",
            "drag:1,2>30.5,40",
            "wheel:-120",
            "wait:5",
        ])
        .unwrap();
        let expected: Vec<Step> = vec![
            Step::Click(Target { m_label: "Save".to_string(), m_nth: 1 }),
            Step::RightClick(Target { m_label: "Row 3".to_string(), m_nth: 0 }),
            Step::At(Vec2::new(10.0, 20.0)),
            Step::Key(Chord {
                m_key: Key::Character(SmolStr::new("z")),
                m_mods: Modifiers::COMMAND.with(Modifiers::SHIFT),
            }),
            Step::Type("hello there".to_string()),
            Step::Drag(Vec2::new(1.0, 2.0), Vec2::new(30.5, 40.0)),
            Step::Wheel(-120.0),
            Step::Wait(5),
        ];
        assert_eq!(script.m_steps, expected);
    }

    #[test]
    fn hashWithoutNumberStaysInTheLabel() {
        let parsed: Step = step("click:Item #A").unwrap();
        assert_eq!(parsed, Step::Click(Target { m_label: "Item #A".to_string(), m_nth: 0 }));
        assert_eq!(step("click:#2").unwrap(), Step::Click(Target { m_label: "#2".to_string(), m_nth: 0 }));
    }

    #[test]
    fn namedKeysAndBadStepsAreCaught() {
        assert_eq!(
            step("key:F5").unwrap(),
            Step::Key(Chord { m_key: Key::Named(NamedKey::F5), m_mods: Modifiers::NONE })
        );
        assert!(step("key:ctrl+").is_err());
        assert!(step("key:hyper+a").is_err());
        assert!(step("key:nothing").is_err());
        assert!(step("jump:1").is_err());
        assert!(step("click").is_err());
        assert!(step("drag:1,2").is_err());
        assert!(step("wait:soon").is_err());
    }
}
