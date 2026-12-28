use std::ops::Range;

// byte offsets with the trailing space
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Line {
    m_start: usize,
    m_end: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Layout {
    m_lines: Vec<Line>,
}

impl Layout {
    pub(crate) fn new(text: &str, width: f32, mut measure: impl FnMut(&str) -> f32) -> Self {
        Self::ranged(text, width, |range| measure(&text[range]))
    }

    // measures by byte range for text in several looks
    pub(crate) fn ranged(text: &str, width: f32, mut measure: impl FnMut(Range<usize>) -> f32) -> Self {
        let mut lines: Vec<Line> = Vec::new();
        let mut start: usize = 0;
        loop {
            let (line, next, hard): (Line, usize, bool) = cut(text, start, width, &mut measure);
            lines.push(line);

            start = next;

            if start >= text.len() && !hard {
                return Self { m_lines: lines };
            }
        }
    }

    pub(crate) fn len(&self) -> usize { self.m_lines.len() }

    pub(crate) fn ranges(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        self.m_lines.iter().map(|line| line.m_start..line.m_end)
    }

    // a soft wrap index sits on the later line
    pub(crate) fn row(&self, index: usize) -> usize {
        self.m_lines.iter().rposition(|line| line.m_start <= index).unwrap_or(0)
    }

    // the part of a line a caret reaches
    pub(crate) fn reach(&self, text: &str, row: usize) -> Range<usize> {
        let row: usize = row.min(self.m_lines.len() - 1);
        let Line { m_start: start, m_end: end } = self.m_lines[row];
        let wrapped: bool = self.m_lines.get(row + 1).is_some_and(|next| next.m_start == end);
        let trailing: bool = wrapped && text[start..end].ends_with(' ');
        start..if trailing { end - 1 } else { end }
    }
}

// the line, the next start, ended by a break
fn cut(text: &str, start: usize, width: f32, measure: &mut impl FnMut(Range<usize>) -> f32) -> (Line, usize, bool) {
    let mut space: Option<usize> = None;
    for (offset, character) in text[start..].char_indices() {
        let index: usize = start + offset;
        let next: usize = index + character.len_utf8();
        if character == '\n' {
            return (Line { m_start: start, m_end: index }, next, true);
        }

        if character == ' ' {
            space = Some(next);
            continue;
        }

        let fits: bool = index == start || measure(start..next) <= width;
        if !fits {
            let end: usize = space.unwrap_or(index);
            return (Line { m_start: start, m_end: end }, end, false);
        }
    }
    (Line { m_start: start, m_end: text.len() }, text.len(), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADVANCE: f32 = 10.0;

    fn layout(text: &str, columns: usize) -> Layout {
        Layout::new(text, columns as f32 * ADVANCE, |run| run.chars().count() as f32 * ADVANCE)
    }

    fn shown<'t>(text: &'t str, layout: &Layout) -> Vec<&'t str> { layout.ranges().map(|range| &text[range]).collect() }

    #[test]
    fn linesBreakAtSpacesThenInsideLongWords() {
        let text: &str = "one two three";
        assert_eq!(shown(text, &layout(text, 7)), vec!["one two ", "three"]);
        assert_eq!(shown("abcdefg", &layout("abcdefg", 3)), vec!["abc", "def", "g"]);
        assert_eq!(shown("", &layout("", 3)), vec![""]);
    }

    #[test]
    fn hardBreaksKeepEmptyLines() {
        let text: &str = "ab\n\ncd\n";
        let layout: Layout = layout(text, 9);
        assert_eq!(shown(text, &layout), vec!["ab", "", "cd", ""]);
        assert_eq!((layout.row(2), layout.row(3), layout.row(text.len())), (0, 1, 3));
    }

    #[test]
    fn theCaretStopsBeforeAWrappedSpace() {
        let text: &str = "one two three";
        let layout: Layout = layout(text, 7);
        assert_eq!(layout.reach(text, 0), 0..7);
        assert_eq!(layout.reach(text, 9), 8..13);
        assert_eq!(layout.row(8), 1);
    }
}
