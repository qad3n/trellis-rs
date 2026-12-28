use crate::error::GuiError;
use crate::theme::Fonts;
pub use edit::{CharFilter, EditResult, Move, TextEdit};
use std::borrow::Cow;
use std::path::Path;
use trellis_core::Vec2;
use trellis_core::math::Color;
use trellis_render::{DrawList, Font, Gpu};

mod edit;
pub(crate) mod mask;
mod motion;

const SANS: &[u8] = include_bytes!("../../fonts/Inter.ttf");
const MONO: &[u8] = include_bytes!("../../fonts/LiberationMono.ttf");
const ELLIPSIS: &str = "\u{2026}";

// text past the sharp size snaps to coarse steps so a zooming canvas reuses glyphs instead of filling the atlas
mod sizes {
    pub const SHARP: f32 = 32.0;
    pub const STEP: f32 = 8.0;
    pub const MAX: f32 = 160.0;
    // a width sized to the text can come back a hair short at a fractional zoom
    pub const SLACK: f32 = 0.5;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Sans,
    Mono,
    // a font added to the set at run time, such as a project's own, by its index there
    Named(u16),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextStyle {
    #[default]
    Body,
    Small,
    Heading,
    Mono,
}

impl TextStyle {
    pub fn face(self) -> Face {
        match self {
            Self::Mono => Face::Mono,
            Self::Body | Self::Small | Self::Heading => Face::Sans,
        }
    }

    pub fn size(self, fonts: &Fonts) -> f32 {
        match self {
            Self::Body => fonts.body,
            Self::Small => fonts.small,
            Self::Heading => fonts.heading,
            Self::Mono => fonts.mono,
        }
    }
}

// the bundled sans and mono fonts and any added by name, sizes in logical pixels rasterized at the window scale
pub struct FontSet {
    m_sans: Font,
    m_mono: Font,
    m_named: Vec<(String, Font)>,
    // names whose file failed so it is not read again every frame
    m_failed: Vec<String>,
    m_scale: f32,
}

impl FontSet {
    pub fn load(gpu: &mut Gpu) -> Result<Self, GuiError> {
        Ok(Self {
            m_sans: Font::load(SANS, gpu)?,
            m_mono: Font::load(MONO, gpu)?,
            m_named: Vec::new(),
            m_failed: Vec::new(),
            m_scale: 1.0,
        })
    }

    // adds a ttf or otf under a name, a name already added keeps its first face
    pub fn add(&mut self, name: &str, bytes: &[u8], gpu: &mut Gpu) -> Result<Face, GuiError> {
        if let Some(face) = self.named(name) {
            return Ok(face);
        }

        let index: u16 = u16::try_from(self.m_named.len())
            .map_err(|_| GuiError::App(format!("font {name} does not fit, too many named faces")))?;
        self.m_named.push((name.to_string(), Font::load(bytes, gpu)?));
        Ok(Face::Named(index))
    }

    pub fn named(&self, name: &str) -> Option<Face> {
        let index: usize = self.m_named.iter().position(|(known, _)| known == name)?;
        u16::try_from(index).ok().map(Face::Named)
    }

    // the font file as a face named by its path, read once and logged once when it fails
    pub fn file(&mut self, path: &Path, gpu: &mut Gpu) -> Option<Face> {
        let name: String = path.display().to_string();
        if let Some(face) = self.named(&name) {
            return Some(face);
        }

        if self.m_failed.contains(&name) {
            return None;
        }

        let added: Result<Face, GuiError> = std::fs::read(path)
            .map_err(|source| GuiError::Io { path: path.to_path_buf(), source })
            .and_then(|bytes| self.add(&name, &bytes, gpu));
        match added {
            Ok(face) => Some(face),
            Err(error) => {
                tracing::warn!(%error, font = %name, "font failed to load");

                self.m_failed.push(name);
                None
            }
        }
    }

    pub fn scale(&self) -> f32 { self.m_scale }

    pub(crate) fn setScale(&mut self, scale: f32) { self.m_scale = scale; }

    // a named face that was never added draws with the sans font
    fn font(&mut self, face: Face) -> &mut Font {
        match face {
            Face::Sans => &mut self.m_sans,
            Face::Mono => &mut self.m_mono,
            Face::Named(index) => match self.m_named.get_mut(usize::from(index)) {
                Some((_, font)) => font,
                None => &mut self.m_sans,
            },
        }
    }

    fn pixels(&self, size: f32) -> u32 { snap(size * self.m_scale) as u32 }

    pub fn lineHeight(&mut self, face: Face, size: f32) -> f32 {
        let pixels: u32 = self.pixels(size);
        self.font(face).lineHeight(pixels) / self.m_scale
    }

    pub fn measure(&mut self, face: Face, size: f32, text: &str) -> Vec2 {
        let pixels: u32 = self.pixels(size);
        self.font(face).measure(text, pixels) / self.m_scale
    }

    pub fn measureWrapped(&mut self, face: Face, size: f32, text: &str, width: f32) -> Vec2 {
        let (pixels, scale): (u32, f32) = (self.pixels(size), self.m_scale);
        self.font(face).measureWrapped(text, pixels, width * scale) / scale
    }

    // the text cut to fit the width with an ellipsis at the end when it does not
    pub fn ellipsize<'t>(&mut self, face: Face, size: f32, text: &'t str, width: f32) -> Cow<'t, str> {
        if self.measure(face, size, text).x <= width + sizes::SLACK {
            return Cow::Borrowed(text);
        }

        let room: f32 = width - self.measure(face, size, ELLIPSIS).x;
        let end: usize = fit(text, room, |prefix| self.measure(face, size, prefix).x);
        Cow::Owned(format!("{}{ELLIPSIS}", &text[..end]))
    }

    // x of the caret before the byte index in one line
    pub fn caret(&mut self, face: Face, size: f32, line: &str, index: usize) -> f32 {
        let end: usize = floorBoundary(line, index);
        self.measure(face, size, &line[..end]).x
    }

    // byte index of the caret nearest to x in one line
    pub fn hit(&mut self, face: Face, size: f32, line: &str, x: f32) -> usize {
        nearest(line, x, |prefix| self.measure(face, size, prefix).x)
    }

    // position and wrap width are device pixels from the painter
    #[expect(clippy::too_many_arguments, reason = "one argument per field of the painter text shape")]
    pub(crate) fn draw(
        &mut self,
        list: &mut DrawList,
        face: Face,
        size: f32,
        text: &str,
        position: Vec2,
        color: Color,
        wrap: Option<f32>,
    ) {
        let pixels: u32 = self.pixels(size);
        let font: &mut Font = self.font(face);
        match wrap {
            Some(width) => {
                font.drawWrapped(list, text, position, pixels, width, color);
            }

            None => font.draw(list, text, position, pixels, color),
        }
    }

    pub(crate) fn flush(&mut self, gpu: &mut Gpu) -> Result<(), GuiError> {
        self.m_sans.flush(gpu)?;

        self.m_mono.flush(gpu)?;

        for (_, font) in &mut self.m_named {
            font.flush(gpu)?;
        }
        Ok(())
    }
}

// whole pixels up to the sharp size, then coarse steps up to the largest size the atlas takes
fn snap(pixels: f32) -> f32 {
    let exact: f32 = pixels.round().max(1.0);
    if exact <= sizes::SHARP {
        return exact;
    }

    ((exact / sizes::STEP).round() * sizes::STEP).min(sizes::MAX)
}

fn floorBoundary(text: &str, index: usize) -> usize {
    let mut end: usize = index.min(text.len());
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    end
}

// byte end of the longest prefix whose width fits
fn fit(text: &str, width: f32, mut measure: impl FnMut(&str) -> f32) -> usize {
    let mut end: usize = 0;
    for (index, character) in text.char_indices() {
        let next: usize = index + character.len_utf8();
        if measure(&text[..next]) > width {
            break;
        }
        end = next;
    }
    end
}

fn nearest(line: &str, x: f32, mut measure: impl FnMut(&str) -> f32) -> usize {
    let mut previous: f32 = 0.0;
    for (index, character) in line.char_indices() {
        let next: usize = index + character.len_utf8();
        let right: f32 = measure(&line[..next]);
        if x < (previous + right) * 0.5 {
            return index;
        }
        previous = right;
    }
    line.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADVANCE: f32 = 10.0;

    fn width(text: &str) -> f32 { text.chars().count() as f32 * ADVANCE }

    #[test]
    fn largeSizesSnapToFewSteps() {
        assert_eq!(snap(13.4), 13.0);
        assert_eq!(snap(45.0), 48.0);
        assert_eq!(snap(900.0), sizes::MAX);
    }

    #[test]
    fn fitKeepsWholeCharacters() {
        assert_eq!(fit("hello", 35.0, width), 3);
        assert_eq!(fit("héllo", 25.0, width), "hé".len());
        assert_eq!(fit("hello", 5.0, width), 0);
        assert_eq!(fit("hi", 100.0, width), 2);
    }

    #[test]
    fn nearestSnapsToTheCloserEdge() {
        assert_eq!(nearest("abc", 4.0, width), 0);
        assert_eq!(nearest("abc", 6.0, width), 1);
        assert_eq!(nearest("abc", 99.0, width), 3);
    }

    #[test]
    fn floorBoundaryNeverSplitsACharacter() {
        assert_eq!(floorBoundary("é", 1), 0);
        assert_eq!(floorBoundary("ab", 9), 2);
    }
}
