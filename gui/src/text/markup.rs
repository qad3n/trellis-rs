use super::ELLIPSIS;
use crate::theme::Tint;
use std::ops::Range;
use trellis_core::math::Color;

const OPEN: char = '<';
const CLOSE: char = '>';
// zero width space keeps a bracket from opening a tag
const GUARD: char = '\u{200B}';

mod names {
    pub const BOLD: &str = "b";
    pub const ITALIC: &str = "i";
    pub const UNDERLINE: &str = "u";
    pub const SIZE: &str = "size";
    pub const COLOR: &str = "color";
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tag {
    Bold,
    Italic,
    Underline,
    Size(f32),
    Color(Tint),
}

impl Tag {
    fn name(self) -> &'static str {
        match self {
            Self::Bold => names::BOLD,
            Self::Italic => names::ITALIC,
            Self::Underline => names::UNDERLINE,
            Self::Size(_) => names::SIZE,
            Self::Color(_) => names::COLOR,
        }
    }

    // unknown names and bad values give none
    fn parse(body: &str) -> Option<Self> {
        if body.starts_with('#') {
            return hue(body).map(Self::Color);
        }

        let (name, value): (&str, &str) = body.split_once('=').unwrap_or((body, ""));
        match name.to_ascii_lowercase().as_str() {
            names::BOLD if value.is_empty() => Some(Self::Bold),
            names::ITALIC if value.is_empty() => Some(Self::Italic),
            names::UNDERLINE if value.is_empty() => Some(Self::Underline),
            names::SIZE => value.parse().ok().filter(|size: &f32| size.is_finite() && *size > 0.0).map(Self::Size),
            names::COLOR => hue(value).map(Self::Color),
            _ => None,
        }
    }
}

// a stretch of visible text in one look
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Run {
    pub(crate) m_range: Range<usize>,
    // where it starts in the text with its tags
    m_source: usize,
    pub(crate) m_bold: bool,
    pub(crate) m_italic: bool,
    pub(crate) m_underline: bool,
    pub(crate) m_size: Option<f32>,
    pub(crate) m_color: Option<Tint>,
}

impl Run {
    fn new(range: Range<usize>, source: usize, open: &[Tag]) -> Self {
        let mut run: Self = Self { m_range: range, m_source: source, ..Self::default() };
        for tag in open {
            match *tag {
                Tag::Bold => run.m_bold = true,
                Tag::Italic => run.m_italic = true,
                Tag::Underline => run.m_underline = true,
                Tag::Size(size) => run.m_size = Some(size),
                Tag::Color(color) => run.m_color = Some(color),
            }
        }
        run
    }
}

// visible text with its b, i, u, size and color runs
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Markup {
    m_text: String,
    m_runs: Vec<Run>,
}

impl Markup {
    // text from outside that must not open tags
    pub fn escape(text: &str) -> String { text.replace(OPEN, &format!("{OPEN}{GUARD}")) }

    // true when the text may hold a tag
    pub(crate) fn marked(text: &str) -> bool { text.contains(OPEN) }

    // text that shows its tags
    pub fn plain(text: &str) -> Self {
        let mut markup: Self = Self::default();
        markup.push(text, 0, &[]);
        markup
    }

    pub fn parse(source: &str) -> Self {
        let mut markup: Self = Self::default();
        let mut open: Vec<Tag> = Vec::new();
        let mut rest: &str = source;
        while let Some(at) = rest.find(OPEN) {
            let start: usize = source.len() - rest.len();
            markup.push(&rest[..at], start, &open);

            rest = &rest[at + OPEN.len_utf8()..];

            let Some((body, after)) = tag(rest) else {
                markup.push("<", start + at, &open);

                rest = rest.strip_prefix(GUARD).unwrap_or(rest);
                continue;
            };

            rest = after;

            if let Some(name) = body.strip_prefix('/') {
                let last: Option<usize> = open.iter().rposition(|tag| tag.name().eq_ignore_ascii_case(name));
                if let Some(last) = last {
                    open.remove(last);
                }
            } else {
                open.extend(Tag::parse(body));
            }
        }
        markup.push(rest, source.len() - rest.len(), &open);
        markup
    }

    pub(crate) fn text(&self) -> &str { &self.m_text }

    // the runs inside a byte range cut to it
    pub(crate) fn runs(&self, range: Range<usize>) -> impl Iterator<Item = Run> + '_ {
        self.m_runs.iter().filter_map(move |run| {
            let part: Range<usize> = run.m_range.start.max(range.start)..run.m_range.end.min(range.end);
            let source: usize = run.m_source + part.start - run.m_range.start;
            (!part.is_empty()).then(|| Run { m_range: part, m_source: source, ..run.clone() })
        })
    }

    // the text up to a byte index with a plain ellipsis after it
    pub(crate) fn cut(&self, end: usize) -> Self {
        let mut markup: Self = Self { m_text: self.m_text[..end].to_string(), m_runs: self.runs(0..end).collect() };
        markup.push(ELLIPSIS, end, &[]);
        markup
    }

    // the visible byte at or after one of the source
    pub(crate) fn shown(&self, source: usize) -> usize {
        self.m_runs
            .iter()
            .find(|run| source < run.m_source + run.m_range.len())
            .map_or(self.m_text.len(), |run| run.m_range.start + source.saturating_sub(run.m_source))
    }

    // the source byte of a visible one
    pub(crate) fn source(&self, shown: usize) -> Option<usize> {
        let run: &Run = self.m_runs.iter().find(|run| run.m_range.contains(&shown))?;
        Some(run.m_source + shown - run.m_range.start)
    }

    fn push(&mut self, text: &str, source: usize, open: &[Tag]) {
        if text.is_empty() {
            return;
        }

        let start: usize = self.m_text.len();

        self.m_text.push_str(text);

        self.m_runs.push(Run::new(start..self.m_text.len(), source, open));
    }
}

// hex or the name of a palette slot
fn hue(value: &str) -> Option<Tint> {
    let fixed: Option<Tint> = Color::parseHex(value).map(|color| Tint::Fixed(color.toRgba8()));
    fixed.or_else(|| Tint::parse(value))
}

// a tag body and the text after it
fn tag(rest: &str) -> Option<(&str, &str)> {
    let name: &str = rest.strip_prefix('/').unwrap_or(rest);
    if !name.starts_with(|first: char| first.is_ascii_alphabetic() || first == '#') {
        return None;
    }

    rest.split_once(CLOSE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Slot;

    fn looks(source: &str) -> Vec<(String, bool, Option<f32>, Option<Tint>)> {
        let markup: Markup = Markup::parse(source);
        markup
            .runs(0..markup.text().len())
            .map(|run| (markup.text()[run.m_range].to_string(), run.m_bold, run.m_size, run.m_color))
            .collect()
    }

    fn plain(text: &str) -> (String, bool, Option<f32>, Option<Tint>) { (text.to_string(), false, None, None) }

    #[test]
    fn nestedTagsStyleTheirRuns() {
        let red: Option<Tint> = Some(Tint::Fixed([255, 0, 0, 255]));
        let expected: Vec<(String, bool, Option<f32>, Option<Tint>)> = vec![
            ("12".to_string(), true, None, None),
            plain(" "),
            ("red ".to_string(), false, None, red),
            ("small".to_string(), false, Some(10.0), red),
        ];
        assert_eq!(looks("<b>12</b> <color=#ff0000>red <size=10>small</size></color>"), expected);
    }

    #[test]
    fn aSlotNameColoursItsRun() {
        let expected: Option<Tint> = Some(Tint::Slot(Slot::Danger, u8::MAX));
        assert_eq!(looks("<color=danger>a</color>"), vec![("a".to_string(), false, None, expected)]);
        assert_eq!(looks("<color=dangers>a</color>"), vec![plain("a")]);
    }

    #[test]
    fn aCloserLeavesTheOtherOpenTagsAlone() {
        let expected: Vec<(String, bool, Option<f32>, Option<Tint>)> =
            vec![("a".to_string(), true, Some(9.0), None), ("b".to_string(), false, Some(9.0), None)];
        assert_eq!(looks("<b><size=9>a</b>b"), expected);
    }

    #[test]
    fn unknownTagsVanishAndLooseBracketsStay() {
        assert_eq!(Markup::parse("<s>a</s> </b>b").text(), "a b");
        assert_eq!(Markup::parse("1 < 2 <3 <b").text(), "1 < 2 <3 <b");
    }

    #[test]
    fn slantsAndUnderlinesMarkTheirRuns() {
        let markup: Markup = Markup::parse("<i>a<u>b</u></i>c");
        let runs: Vec<(bool, bool)> =
            markup.runs(0..markup.text().len()).map(|run| (run.m_italic, run.m_underline)).collect();
        assert_eq!(runs, vec![(true, false), (true, true), (false, false)]);
    }

    #[test]
    fn escapedTextShowsItsTags() {
        let name: &str = "<b>é</b>";
        assert_eq!(Markup::parse(&Markup::escape(name)).text(), name);
    }

    #[test]
    fn offsetsSkipTheTags() {
        let markup: Markup = Markup::parse("a<b>é</b>< c");
        assert_eq!(markup.text(), "aé< c");

        for (source, shown) in [(0, 0), (4, 1), (10, 3), (11, 4), (12, 5)] {
            assert_eq!((markup.shown(source), markup.source(shown)), (shown, Some(source)));
        }

        // inside a tag and past the end
        assert_eq!((markup.shown(2), markup.shown(7), markup.shown(99)), (1, 3, 6));
        assert_eq!(markup.source(6), None);

        assert_eq!(Markup::plain("<b>a").shown(3), 3);
    }

    #[test]
    fn cutKeepsTheLooksBeforeTheEllipsis() {
        let markup: Markup = Markup::parse("<b>abc</b>def").cut(4);
        let runs: Vec<(Range<usize>, bool)> =
            markup.runs(0..markup.text().len()).map(|run| (run.m_range, run.m_bold)).collect();
        assert_eq!(markup.text(), "abcd...");
        assert_eq!(runs, vec![(0..3, true), (3..4, false), (4..7, false)]);
    }
}
