use super::Move;

pub(crate) fn floor(text: &str, index: usize) -> usize {
    let mut index: usize = index.min(text.len());
    while !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

pub(crate) fn previous(text: &str, index: usize) -> usize {
    text[..index].char_indices().next_back().map_or(0, |(at, _)| at)
}

pub(crate) fn next(text: &str, index: usize) -> usize {
    text[index..].chars().next().map_or(index, |character| index + character.len_utf8())
}

// over the spaces before the caret then the word
pub(crate) fn wordLeft(text: &str, index: usize) -> usize {
    let word: &str = text[..index].trim_end();
    word.char_indices().rfind(|(_, character)| character.is_whitespace()).map_or(0, |(at, space)| at + space.len_utf8())
}

// over the rest of the word then the spaces after it
pub(crate) fn wordRight(text: &str, index: usize) -> usize {
    let rest: &str = text[index..].trim_start_matches(|character: char| !character.is_whitespace());
    text.len() - rest.trim_start().len()
}

pub(crate) fn lineStart(text: &str, index: usize) -> usize { text[..index].rfind('\n').map_or(0, |at| at + 1) }

pub(crate) fn lineEnd(text: &str, index: usize) -> usize {
    text[index..].find('\n').map_or(text.len(), |at| index + at)
}

// same character column on the line above or below, clamped to that line
pub(crate) fn vertical(text: &str, index: usize, down: bool) -> usize {
    let start: usize = lineStart(text, index);
    let column: usize = text[start..index].chars().count();
    let lineBegin: usize = if down {
        let end: usize = lineEnd(text, index);
        if end == text.len() {
            return text.len();
        }
        end + 1
    } else {
        if start == 0 {
            return 0;
        }
        lineStart(text, start - 1)
    };
    let line: &str = &text[lineBegin..lineEnd(text, lineBegin)];
    lineBegin + line.char_indices().nth(column).map_or(line.len(), |(at, _)| at)
}

impl Move {
    // over the unwrapped text
    pub(crate) fn target(self, text: &str, index: usize) -> usize { target(text, index, self) }
}

pub(crate) fn target(text: &str, index: usize, motion: Move) -> usize {
    match motion {
        Move::Left => previous(text, index),
        Move::Right => next(text, index),
        Move::WordLeft => wordLeft(text, index),
        Move::WordRight => wordRight(text, index),
        Move::Home => lineStart(text, index),
        Move::End => lineEnd(text, index),
        Move::Up => vertical(text, index, false),
        Move::Down => vertical(text, index, true),
        Move::Start => 0,
        Move::Finish => text.len(),
    }
}
