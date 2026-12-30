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
    let broken: Option<usize> = text[start..].find('\n').map(|offset| start + offset);
    let end: usize = broken.unwrap_or(text.len());
    let whole: (Line, usize, bool) =
        (Line { m_start: start, m_end: end }, broken.map_or(end, |at| at + 1), broken.is_some());
    // unlimited width wraps nothing
    if width == f32::INFINITY {
        return whole;
    }

    let mut from: usize = start;
    for word in text[start..end].split_inclusive(' ') {
        let next: usize = from + word.len();
        let bare: usize = from + word.trim_end_matches(' ').len();
        if bare == from || measure(start..bare) <= width {
            from = next;
            continue;
        }

        // first word of line break inside
        let stop: usize = if from > start {
            from
        } else {
            inside(text, start..bare, width, measure)
        };
        if stop < bare {
            return (Line { m_start: start, m_end: stop }, stop, false);
        }
        from = next;
    }
    whole
}

// end of the characters of one word that fit, one at least
fn inside(text: &str, word: Range<usize>, width: f32, measure: &mut impl FnMut(Range<usize>) -> f32) -> usize {
    let mut ends = text[word.clone()].char_indices().map(|(offset, letter)| word.start + offset + letter.len_utf8());
    let mut end: usize = ends.next().unwrap_or(word.end);
    for next in ends {
        if measure(word.start..next) > width {
            break;
        }
        end = next;
    }
    end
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
    fn unlimitedWidthBreaksOnlyAtHardBreaksAndMeasuresNothing() {
        let text: &str = "one two\nthree four\n";
        let layout: Layout = Layout::new(text, f32::INFINITY, |_| unreachable!("no width to compare with"));
        assert_eq!(shown(text, &layout), vec!["one two", "three four", ""]);
    }

    #[test]
    fn theCaretStopsBeforeAWrappedSpace() {
        let text: &str = "one two three";
        let layout: Layout = layout(text, 7);
        assert_eq!(layout.reach(text, 0), 0..7);
        assert_eq!(layout.reach(text, 9), 8..13);
        assert_eq!(layout.row(8), 1);
    }

    // breaks as measuring every prefix does
    fn slow(text: &str, columns: usize) -> Vec<Range<usize>> {
        let mut lines: Vec<Range<usize>> = Vec::new();
        let (mut start, mut space): (usize, Option<usize>) = (0, None);
        let mut index: usize = 0;
        while index < text.len() {
            let letter: char = text[index..].chars().next().expect("index sits on a character");
            let next: usize = index + letter.len_utf8();
            if letter == '\n' {
                lines.push(start..index);

                (start, space, index) = (next, None, next);
                continue;
            }

            if letter == ' ' {
                space = Some(next);
            } else if index != start && text[start..next].chars().count() > columns {
                let end: usize = space.unwrap_or(index);
                lines.push(start..end);

                (start, space, index) = (end, None, end);
                continue;
            }
            index = next;
        }
        if start < text.len() || text.is_empty() || text.ends_with('\n') {
            lines.push(start..text.len());
        }
        lines
    }

    #[test]
    fn wordsBreakWhereEveryPrefixWould() {
        let texts: [&str; 8] = [
            "one two  three   four",
            "  leading spaces stay",
            "extraordinarily long words split",
            "a\nb\n\nc ",
            "",
            "h\u{e9}llo w\u{f6}rld \u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}\u{e9}",
            "ends with a break\n",
            "     ",
        ];
        for text in texts {
            for columns in 0..24 {
                let ranges: Vec<Range<usize>> = layout(text, columns).ranges().collect();
                assert_eq!(ranges, slow(text, columns), "{text:?} at {columns}");
            }
        }
    }

    #[test]
    fn aLongLineIsMeasuredOncePerWord() {
        let text: String = "word ".repeat(200);
        let mut calls: usize = 0;
        Layout::new(&text, f32::MAX, |_| {
            calls += 1;
            0.0
        });
        assert_eq!(calls, 200);
    }
}
