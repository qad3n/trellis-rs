use super::mask;
use super::motion::{floor, target};
use crate::host::{Clipboard, Modifiers};
use crate::input::{Input, Key, KeyPress};
use std::ops::Range;

const UNDO_DEPTH: usize = 100;

// the index a move from an index lands on
pub(crate) type Resolve<'r> = dyn FnMut(&str, usize, Move) -> usize + 'r;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CharFilter {
    #[default]
    Any,
    Integer,
    Decimal,
    Hex,
}

impl CharFilter {
    pub fn allows(self, character: char) -> bool {
        match self {
            Self::Any => true,
            Self::Integer => character.is_ascii_digit() || matches!(character, '-' | '+'),
            Self::Decimal => character.is_ascii_digit() || matches!(character, '-' | '+' | '.' | 'e' | 'E'),
            Self::Hex => character.is_ascii_hexdigit(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Left,
    Right,
    WordLeft,
    WordRight,
    Home,
    End,
    Up,
    Down,
    Start,
    Finish,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditResult {
    pub m_changed: bool,
    pub m_submitted: bool,
    pub m_cancelled: bool,
}

// consecutive edits of one kind merge into one undo step
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Kind {
    #[default]
    Other,
    Typing,
    Erasing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Move(Move, bool),
    Erase(bool, bool),
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    Newline,
    Submit,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Snapshot {
    m_text: String,
    m_cursor: usize,
    m_anchor: usize,
}

// caret, selection and undo of one text field, indices are byte offsets on char boundaries
#[derive(Clone, Debug, Default)]
pub struct TextEdit {
    m_cursor: usize,
    m_anchor: usize,
    m_undo: Vec<Snapshot>,
    m_redo: Vec<Snapshot>,
    m_last: Kind,
    m_preedit: Option<String>,
    m_multiline: bool,
    m_limit: Option<usize>,
    m_filter: CharFilter,
    m_secret: bool,
}

impl TextEdit {
    pub fn new() -> Self { Self::default() }

    pub fn cursor(&self) -> usize { self.m_cursor }

    pub fn anchor(&self) -> usize { self.m_anchor }

    pub fn preedit(&self) -> Option<&str> { self.m_preedit.as_deref() }

    pub fn multiline(&self) -> bool { self.m_multiline }

    pub fn setMultiline(&mut self, multiline: bool) { self.m_multiline = multiline; }

    pub fn setLimit(&mut self, limit: Option<usize>) { self.m_limit = limit; }

    pub fn setFilter(&mut self, filter: CharFilter) { self.m_filter = filter; }

    // turns off copy and undo history
    pub fn setSecret(&mut self, secret: bool) {
        self.m_secret = secret;

        if secret {
            self.m_undo.clear();

            self.m_redo.clear();
        }
    }

    pub fn setPreedit(&mut self, preedit: Option<String>) {
        let secret: bool = self.m_secret;
        self.m_preedit =
            preedit.filter(|text| !text.is_empty()).map(|text| if secret { mask::hide(&text) } else { text });
    }

    pub fn selection(&self) -> Option<Range<usize>> {
        let range: Range<usize> = self.m_cursor.min(self.m_anchor)..self.m_cursor.max(self.m_anchor);
        if range.is_empty() { None } else { Some(range) }
    }

    pub fn selected<'t>(&self, text: &'t str) -> &'t str {
        match self.selection() {
            Some(range) => text.get(range).unwrap_or_default(),
            None => "",
        }
    }

    // keeps the caret valid after the bound text changed from outside
    pub fn clamp(&mut self, text: &str) {
        self.m_cursor = floor(text, self.m_cursor);
        self.m_anchor = floor(text, self.m_anchor);
    }

    pub fn place(&mut self, index: usize, select: bool) {
        self.m_cursor = index;

        if !select {
            self.m_anchor = index;
        }
        self.m_last = Kind::Other;
    }

    pub fn selectAll(&mut self, text: &str) {
        self.m_anchor = 0;
        self.m_cursor = text.len();
    }

    pub fn moveTo(&mut self, text: &str, motion: Move, select: bool) { self.step(text, motion, select, &mut target); }

    pub fn insert(&mut self, text: &mut String, input: &str) -> bool { self.write(text, input, Kind::Typing) }

    pub fn paste(&mut self, text: &mut String, input: &str) -> bool { self.write(text, input, Kind::Other) }

    // removes the selection, or one character or word before or after the caret
    pub fn erase(&mut self, text: &mut String, forward: bool, word: bool) -> bool {
        self.clamp(text);
        let range: Range<usize> = match self.selection() {
            Some(range) => range,

            None => {
                let motion: Move = match (forward, word) {
                    (false, false) => Move::Left,
                    (true, false) => Move::Right,
                    (false, true) => Move::WordLeft,
                    (true, true) => Move::WordRight,
                };
                let other: usize = self.reach(text, motion, &mut target);
                self.m_cursor.min(other)..self.m_cursor.max(other)
            }
        };
        if range.is_empty() {
            return false;
        }

        self.remember(text, Kind::Erasing);

        text.replace_range(range.clone(), "");

        self.place(range.start, false);

        self.m_last = Kind::Erasing;
        true
    }

    pub fn copy(&self, text: &str) -> Option<String> {
        let selected: &str = self.selected(text);
        if self.m_secret || selected.is_empty() {
            None
        } else {
            Some(selected.to_string())
        }
    }

    pub fn cut(&mut self, text: &mut String) -> Option<String> {
        let copied: String = self.copy(text)?;

        self.erase(text, false, false);

        self.m_last = Kind::Other;
        Some(copied)
    }

    pub fn undo(&mut self, text: &mut String) -> bool {
        let Some(snapshot) = self.m_undo.pop() else {
            return false;
        };

        let current: Snapshot = self.snapshot(text);
        self.m_redo.push(current);

        self.restore(text, snapshot);
        true
    }

    pub fn redo(&mut self, text: &mut String) -> bool {
        let Some(snapshot) = self.m_redo.pop() else {
            return false;
        };

        let current: Snapshot = self.snapshot(text);
        self.m_undo.push(current);

        self.restore(text, snapshot);
        true
    }

    // runs this frame's keys, typed text and ime state against the field and takes the keys it used
    pub fn handle(&mut self, text: &mut String, input: &mut Input, clipboard: &mut Clipboard) -> EditResult {
        self.handleWith(text, input, clipboard, &mut target)
    }

    pub(crate) fn handleWith(
        &mut self,
        text: &mut String,
        input: &mut Input,
        clipboard: &mut Clipboard,
        resolve: &mut Resolve<'_>,
    ) -> EditResult {
        let mut result: EditResult = EditResult::default();
        let presses: Vec<KeyPress> = input.keys().to_vec();
        let multiline: bool = self.m_multiline;
        input.retainKeys(|press| action(press, multiline).is_none());

        for press in &presses {
            let Some(action) = action(press, multiline) else {
                continue;
            };

            match action {
                Action::Move(motion, select) => self.step(text, motion, select, resolve),
                Action::Erase(forward, word) => result.m_changed |= self.erase(text, forward, word),
                Action::SelectAll => self.selectAll(text),
                Action::Copy => copyTo(self.copy(text), clipboard),

                Action::Cut => {
                    let cut: Option<String> = self.cut(text);
                    result.m_changed |= cut.is_some();

                    copyTo(cut, clipboard);
                }

                Action::Paste => {
                    let pasted: String = clipboard.read();
                    result.m_changed |= self.paste(text, &pasted);
                }

                Action::Undo => result.m_changed |= self.undo(text),
                Action::Redo => result.m_changed |= self.redo(text),
                Action::Newline => result.m_changed |= self.insert(text, "\n"),
                Action::Submit => result.m_submitted = true,
                Action::Cancel => result.m_cancelled = true,
            }
        }

        let typed: String = input.takeText();
        if !typed.is_empty() {
            result.m_changed |= self.insert(text, &typed);
        }
        self.setPreedit(input.preedit().map(str::to_string));
        result
    }

    fn step(&mut self, text: &str, motion: Move, select: bool, resolve: &mut Resolve<'_>) {
        self.clamp(text);
        let collapse: Option<usize> = match (self.selection(), motion, select) {
            (Some(range), Move::Left | Move::WordLeft, false) => Some(range.start),
            (Some(range), Move::Right | Move::WordRight, false) => Some(range.end),
            _ => None,
        };
        let index: usize = collapse.unwrap_or_else(|| self.reach(text, motion, resolve));
        self.place(index, select);
    }

    fn reach(&self, text: &str, motion: Move, resolve: &mut Resolve<'_>) -> usize {
        let motion: Move = match motion {
            Move::WordLeft if self.m_secret => Move::Start,
            Move::WordRight if self.m_secret => Move::Finish,
            other => other,
        };
        resolve(text, self.m_cursor, motion)
    }

    fn write(&mut self, text: &mut String, input: &str, kind: Kind) -> bool {
        self.clamp(text);

        let range: Range<usize> = self.selection().unwrap_or(self.m_cursor..self.m_cursor);
        let kept: usize = text.chars().count() - text[range.clone()].chars().count();
        let room: usize = self.m_limit.map_or(usize::MAX, |limit| limit.saturating_sub(kept));
        let accepted: String = self.accepted(input).take(room).collect();
        if accepted.is_empty() && range.is_empty() {
            return false;
        }

        self.remember(text, kind);

        text.replace_range(range.clone(), &accepted);

        self.place(range.start + accepted.len(), false);

        self.m_last = kind;
        true
    }

    fn accepted<'i>(&self, input: &'i str) -> impl Iterator<Item = char> + 'i {
        let (multiline, filter): (bool, CharFilter) = (self.m_multiline, self.m_filter);
        input.chars().filter(move |character| {
            let line: bool = multiline && *character == '\n';
            line || !character.is_control() && filter.allows(*character)
        })
    }

    fn remember(&mut self, text: &str, kind: Kind) {
        if self.m_secret {
            return;
        }

        self.m_redo.clear();

        let merges: bool = kind != Kind::Other && kind == self.m_last && self.selection().is_none();
        if merges {
            return;
        }

        let snapshot: Snapshot = self.snapshot(text);
        self.m_undo.push(snapshot);
        if self.m_undo.len() > UNDO_DEPTH {
            self.m_undo.remove(0);
        }
    }

    fn snapshot(&self, text: &str) -> Snapshot {
        Snapshot { m_text: text.to_string(), m_cursor: self.m_cursor, m_anchor: self.m_anchor }
    }

    fn restore(&mut self, text: &mut String, snapshot: Snapshot) {
        *text = snapshot.m_text;
        self.m_cursor = snapshot.m_cursor;
        self.m_anchor = snapshot.m_anchor;
        self.m_last = Kind::Other;

        self.clamp(text);
    }
}

fn copyTo(copied: Option<String>, clipboard: &mut Clipboard) {
    if let Some(copied) = copied {
        clipboard.write(&copied);
    }
}

fn action(press: &KeyPress, multiline: bool) -> Option<Action> {
    let mods: Modifiers = press.m_mods;
    let select: bool = mods.m_shift;
    let word: bool = mods.command() || mods.m_alt;
    let command: bool = mods.command();
    let action: Action = match press.m_key {
        Key::Left => Action::Move(if word { Move::WordLeft } else { Move::Left }, select),
        Key::Right => Action::Move(if word { Move::WordRight } else { Move::Right }, select),
        Key::Home => Action::Move(if command { Move::Start } else { Move::Home }, select),
        Key::End => Action::Move(if command { Move::Finish } else { Move::End }, select),
        Key::Up => Action::Move(Move::Up, select),
        Key::Down => Action::Move(Move::Down, select),
        Key::Backspace => Action::Erase(false, word),
        Key::Delete => Action::Erase(true, word),
        Key::Enter if multiline && !command => Action::Newline,
        Key::Enter => Action::Submit,
        Key::Escape => Action::Cancel,
        Key::Char('a') if command => Action::SelectAll,
        Key::Char('c') if command => Action::Copy,
        Key::Char('x') if command => Action::Cut,
        Key::Char('v') if command => Action::Paste,
        Key::Char('z') if command && select => Action::Redo,
        Key::Char('z') if command => Action::Undo,
        Key::Char('y') if command => Action::Redo,
        _ => return None,
    };
    Some(action)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::motion::{vertical, wordLeft, wordRight};

    fn field(text: &str) -> (TextEdit, String) {
        let mut edit: TextEdit = TextEdit::new();
        edit.place(text.len(), false);
        (edit, text.to_string())
    }

    #[test]
    fn typingReplacesTheSelection() {
        let (mut edit, mut text): (TextEdit, String) = field("hello world");
        edit.moveTo(&text, Move::WordLeft, true);

        assert_eq!(edit.selected(&text), "world");

        assert!(edit.insert(&mut text, "there"));

        assert_eq!(text, "hello there");
        assert_eq!(edit.cursor(), text.len());
    }

    #[test]
    fn wordMovesOnlyStopAtSpaces() {
        let text: &str = "let  value = a.b";
        assert_eq!(wordLeft(text, text.len()), 13);
        assert_eq!(wordLeft(text, 13), 11);
        assert_eq!(wordLeft(text, 10), 5);
        assert_eq!(wordRight(text, 0), 5);
        assert_eq!(wordRight(text, 3), 5);
        assert_eq!(wordRight(text, 13), text.len());
    }

    #[test]
    fn eraseWordAndCharacterWorkOnUnicode() {
        let (mut edit, mut text): (TextEdit, String) = field("café olé");
        assert!(edit.erase(&mut text, false, false));

        assert_eq!(text, "café ol");

        assert!(edit.erase(&mut text, false, true));

        assert_eq!(text, "café ");

        edit.moveTo(&text, Move::Start, false);

        assert!(edit.erase(&mut text, true, true));

        assert_eq!(text, "");
    }

    #[test]
    fn typingMergesIntoOneUndoStepAndRedoComesBack() {
        let (mut edit, mut text): (TextEdit, String) = field("");
        for character in ["a", "b", "c"] {
            edit.insert(&mut text, character);
        }
        edit.erase(&mut text, false, false);

        assert_eq!(text, "ab");

        assert!(edit.undo(&mut text));

        assert_eq!(text, "abc");

        assert!(edit.undo(&mut text));

        assert_eq!(text, "");

        assert!(!edit.undo(&mut text));
        assert!(edit.redo(&mut text));

        assert_eq!(text, "abc");
    }

    #[test]
    fn limitAndFilterTrimWhatGoesIn() {
        let (mut edit, mut text): (TextEdit, String) = field("12");
        edit.setFilter(CharFilter::Integer);
        edit.setLimit(Some(4));

        assert!(edit.paste(&mut text, "3x45"));

        assert_eq!(text, "1234");

        assert!(!edit.insert(&mut text, "6"));
    }

    #[test]
    fn singleLineDropsPastedBreaksAndTabs() {
        let (mut edit, mut text): (TextEdit, String) = field("");
        edit.paste(&mut text, "one\r\n\ttwo");

        assert_eq!(text, "onetwo");

        edit.setMultiline(true);
        edit.paste(&mut text, "\nthree");

        assert_eq!(text, "onetwo\nthree");
    }

    #[test]
    fn cutLeavesTheRestAndReturnsTheSelection() {
        let (mut edit, mut text): (TextEdit, String) = field("keep drop");
        edit.moveTo(&text, Move::WordLeft, true);

        assert_eq!(edit.cut(&mut text).as_deref(), Some("drop"));
        assert_eq!(text, "keep ");
        assert_eq!(edit.copy(&text), None);
    }

    #[test]
    fn aSecretEditsButNeverHandsItsTextOut() {
        let (mut edit, mut text): (TextEdit, String) = field("old ");
        edit.insert(&mut text, "x");
        edit.setSecret(true);
        edit.paste(&mut text, "key pass");
        edit.erase(&mut text, false, false);

        assert_eq!(text, "old xkey pas");

        assert!(!edit.undo(&mut text));

        edit.setPreedit(Some("ka".to_string()));

        assert_eq!(edit.preedit(), Some(mask::hide("ka").as_str()));

        edit.moveTo(&text, Move::WordLeft, true);

        assert_eq!(edit.cursor(), 0);
        assert_eq!((edit.copy(&text), edit.cut(&mut text)), (None, None));
        assert_eq!(text, "old xkey pas");

        assert!(edit.erase(&mut text, false, false));

        assert_eq!(text, "");
    }

    #[test]
    fn upAndDownKeepTheColumn() {
        let text: &str = "abcd\nxy\nlonger";
        assert_eq!(vertical(text, 3, true), 7);
        assert_eq!(vertical(text, 7, true), 10);
        assert_eq!(vertical(text, 10, false), 7);
        assert_eq!(vertical(text, 1, false), 0);
        assert_eq!(vertical(text, 10, true), text.len());
    }

    #[test]
    fn aWordMoveCollapsesTheSelectionFirst() {
        let (mut edit, text): (TextEdit, String) = field("one two");
        edit.moveTo(&text, Move::WordLeft, true);
        edit.moveTo(&text, Move::WordRight, false);

        assert_eq!((edit.cursor(), edit.selection()), (7, None));
    }

    #[test]
    fn homeAndEndStayOnTheLine() {
        let (mut edit, text): (TextEdit, String) = field("one\ntwo");
        edit.moveTo(&text, Move::Home, false);

        assert_eq!(edit.cursor(), 4);

        edit.moveTo(&text, Move::Left, false);
        edit.moveTo(&text, Move::Home, true);

        assert_eq!((edit.cursor(), edit.selected(&text)), (0, "one"));
    }

    #[test]
    fn shortcutsMapToActions() {
        let press = |key: Key, mods: Modifiers| KeyPress { m_key: key, m_mods: mods, m_repeat: false };
        let redo: KeyPress = press(Key::Char('z'), Modifiers::COMMAND.with(Modifiers::SHIFT));
        assert_eq!(action(&redo, false), Some(Action::Redo));
        assert_eq!(action(&press(Key::Enter, Modifiers::NONE), true), Some(Action::Newline));
        assert_eq!(action(&press(Key::Enter, Modifiers::NONE), false), Some(Action::Submit));
        assert_eq!(action(&press(Key::Up, Modifiers::NONE), false), Some(Action::Move(Move::Up, false)));
        assert_eq!(action(&press(Key::Tab, Modifiers::NONE), true), None);
    }
}
