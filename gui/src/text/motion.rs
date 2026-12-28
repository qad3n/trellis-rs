use super::Move;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Class {
    Space,
    Word,
    Mark,
}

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

fn classOf(character: char) -> Class {
    if character.is_whitespace() {
        Class::Space
    } else if character.is_alphanumeric() || character == '_' {
        Class::Word
    } else {
        Class::Mark
    }
}

pub(crate) fn wordLeft(text: &str, index: usize) -> usize {
    let mut chars = text[..index].char_indices().rev().skip_while(|(_, character)| classOf(*character) == Class::Space);
    let Some((mut start, first)) = chars.next() else {
        return 0;
    };

    let class: Class = classOf(first);
    for (at, character) in chars {
        if classOf(character) != class {
            break;
        }
        start = at;
    }
    start
}

pub(crate) fn wordRight(text: &str, index: usize) -> usize {
    let mut chars =
        text[index..].char_indices().skip_while(|(_, character)| classOf(*character) == Class::Space).peekable();
    let Some(&(_, first)) = chars.peek() else {
        return text.len();
    };

    let class: Class = classOf(first);
    let end: Option<usize> = chars.find(|(_, character)| classOf(*character) != class).map(|(at, _)| at);
    end.map_or(text.len(), |at| index + at)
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
