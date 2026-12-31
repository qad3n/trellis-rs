use crate::error::GuiError;
use crate::paint::grid;
use crate::theme::Fonts;
pub use edit::{CharFilter, EditResult, Move, TextEdit};
pub use faces::Faces;
pub(crate) use layout::Layout;
pub use markup::Markup;
pub(crate) use markup::Run;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::path::Path;
use trellis_core::Vec2;
use trellis_core::math::Color;
use trellis_core::math::easing::floorTo;
use trellis_render::{DrawList, Font, Form, Icons, Textures};

mod edit;
mod faces;
mod layout;
mod markup;
pub(crate) mod mask;
mod motion;

const ELLIPSIS: &str = "...";

// text past the sharp size snaps to coarse steps so a zooming canvas reuses glyphs instead of filling the atlas
pub(crate) mod sizes {
    pub const SHARP: f32 = 32.0;
    pub const STEP: f32 = 8.0;
    pub const MAX: f32 = 160.0;
    // a width sized to the text can come back a hair short at a fractional zoom
    pub const SLACK: f32 = 0.5;
    // text never shrinks below this to fit
    pub const LEAST: u32 = 9;
    // width step of a room text shrinks into
    pub const ROOM: f32 = 4.0;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Sans,
    Bold,
    Mono,
    // a font added to the set at run time, such as a project's own, by its index there
    Named(u16),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextStyle {
    #[default]
    Body,
    Strong,
    Compact,
    CompactStrong,
    Small,
    SmallStrong,
    Popup,
    Heading,
    Mono,
}

impl TextStyle {
    pub fn face(self) -> Face {
        match self {
            Self::Mono => Face::Mono,
            Self::Strong | Self::CompactStrong | Self::SmallStrong | Self::Heading => Face::Bold,
            Self::Body | Self::Compact | Self::Small | Self::Popup => Face::Sans,
        }
    }

    pub fn size(self, fonts: &Fonts) -> f32 {
        match self {
            Self::Body | Self::Strong => fonts.body,
            Self::Compact | Self::CompactStrong => fonts.compact,
            Self::Small | Self::SmallStrong => fonts.small,
            Self::Popup => fonts.popup,
            Self::Heading => fonts.heading,
            Self::Mono => fonts.mono,
        }
    }
}

// the bundled sans and mono fonts and any added by name, sizes in logical pixels rasterized at the window scale
pub struct FontSet {
    m_sans: Font,
    m_bold: Font,
    m_mono: Font,
    m_named: Vec<(String, Font)>,
    // names whose file failed so it is not read again every frame
    m_failed: Vec<String>,
    m_scale: f32,
    // most device pixels drawn at exact size
    m_sharp: f32,
}

impl FontSet {
    pub fn load(gpu: &mut dyn Textures) -> Result<Self, GuiError> { Self::loadWith(&Faces::system(), gpu) }

    pub fn loadWith(faces: &Faces, gpu: &mut dyn Textures) -> Result<Self, GuiError> {
        Ok(Self {
            m_sans: Font::load(&faces.m_sans, gpu)?,
            m_bold: Font::load(&faces.m_bold, gpu)?,
            m_mono: Font::load(&faces.m_mono, gpu)?,
            m_named: Vec::new(),
            m_failed: Vec::new(),
            m_scale: 1.0,
            m_sharp: sizes::SHARP,
        })
    }

    // adds a ttf or otf under a name, a name already added keeps its first face
    pub fn add(&mut self, name: &str, bytes: &[u8], gpu: &mut dyn Textures) -> Result<Face, GuiError> {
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
    pub fn file(&mut self, path: &Path, gpu: &mut dyn Textures) -> Option<Face> {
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

    // icons every face draws for the private characters they fill
    pub fn setIcons(&mut self, icons: &Icons) {
        let named = self.m_named.iter_mut().map(|(_, font)| font);
        for font in [&mut self.m_sans, &mut self.m_bold, &mut self.m_mono].into_iter().chain(named) {
            font.setIcons(icons.clone());
        }
    }

    pub fn scale(&self) -> f32 { self.m_scale }

    // frame scale, a zoom inside frame keeps sharp limit
    pub(crate) fn begin(&mut self, scale: f32) {
        self.m_scale = scale;
        self.m_sharp = sizes::SHARP * scale.max(1.0);
    }

    pub(crate) fn setScale(&mut self, scale: f32) { self.m_scale = scale; }

    // a named face that was never added draws with the sans font
    fn font(&mut self, face: Face) -> &mut Font {
        match face {
            Face::Sans => &mut self.m_sans,
            Face::Bold => &mut self.m_bold,
            Face::Mono => &mut self.m_mono,
            Face::Named(index) => match self.m_named.get_mut(usize::from(index)) {
                Some((_, font)) => font,
                None => &mut self.m_sans,
            },
        }
    }

    fn pixels(&self, size: f32) -> u32 { snap(size * self.m_scale, self.m_sharp) as u32 }

    pub fn lineHeight(&mut self, face: Face, size: f32) -> f32 {
        let pixels: u32 = self.pixels(size);
        self.font(face).lineHeight(pixels) / self.m_scale
    }

    // line height and ascent
    pub(crate) fn line(&mut self, face: Face, size: f32) -> (f32, f32) {
        let (pixels, scale): (u32, f32) = (self.pixels(size), self.m_scale);
        let font: &mut Font = self.font(face);
        (font.lineHeight(pixels) / scale, font.ascent(pixels) / scale)
    }

    // top of line with capitals centred on window height
    pub(crate) fn level(&mut self, face: Face, size: f32, middle: f32) -> f32 {
        let (pixels, scale): (u32, f32) = (self.pixels(size), self.m_scale);
        let font: &mut Font = self.font(face);
        let baseline: f32 = grid::roundHalfUp(middle * scale + font.capital(pixels) * 0.5);
        (baseline - font.ascent(pixels)) / scale
    }

    pub fn measure(&mut self, face: Face, size: f32, text: &str) -> Vec2 {
        let pixels: u32 = self.pixels(size);
        self.font(face).measure(text, pixels) / self.m_scale
    }

    // the same with the exact height of its lines
    pub(crate) fn extent(&mut self, face: Face, size: f32, text: &str) -> Vec2 {
        let pixels: u32 = self.pixels(size);
        self.font(face).extent(text, pixels) / self.m_scale
    }

    fn extentWrapped(&mut self, face: Face, size: f32, text: &str, width: f32) -> Vec2 {
        let (pixels, scale): (u32, f32) = (self.pixels(size), self.m_scale);
        self.font(face).extentWrapped(text, pixels, width * scale) / scale
    }

    // text broken at spaces into lines no wider than the room
    pub(crate) fn broken(&mut self, face: Face, size: f32, text: &str, room: f32) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for paragraph in text.lines() {
            let mut line: String = String::new();
            for word in paragraph.split_whitespace() {
                let longer: String = if line.is_empty() {
                    word.to_string()
                } else {
                    format!("{line} {word}")
                };
                if line.is_empty() || self.measure(face, size, &longer).x <= room {
                    line = longer;
                    continue;
                }

                lines.push(std::mem::replace(&mut line, word.to_string()));
            }
            lines.push(line);
        }
        lines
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

    // the text at the largest size that fits a room, wrapped then cut once even the smallest is too big
    pub fn fitted(&mut self, face: Face, size: f32, text: &str, room: Vec2) -> Fitted {
        let whole = |size: f32, measured: Vec2| Fitted {
            m_text: text.to_string(),
            m_size: size,
            m_wrap: None,
            m_measured: measured,
        };
        let natural: Vec2 = self.extent(face, size, text);
        if fits(natural, room) {
            return whole(size, natural);
        }

        // the shrunk text fits a coarser room
        let tight: Vec2 = Vec2::new(floorTo(room.x, sizes::ROOM), room.y.floor());
        let within = |measured: Vec2| measured.x <= tight.x && measured.y <= tight.y;
        let ratio: f32 = (tight.x.max(1.0) / natural.x.max(1.0)).min(tight.y / natural.y.max(1.0));
        let estimate: u32 = (size * ratio.min(1.0)) as u32;
        for smaller in (sizes::LEAST..=estimate).rev() {
            let measured: Vec2 = self.extent(face, smaller as f32, text);
            if within(measured) {
                return whole(smaller as f32, measured);
            }
        }

        let least: f32 = sizes::LEAST as f32;
        if within(self.extentWrapped(face, least, text, tight.x)) {
            let wrapped: Vec2 = self.extentWrapped(face, least, text, room.x);
            return Fitted { m_wrap: Some(room.x), ..whole(least, wrapped) };
        }

        let cut: String = self.ellipsize(face, least, text, tight.x).into_owned();
        let measured: Vec2 = self.extent(face, least, &cut);
        Fitted { m_text: cut, ..whole(least, measured) }
    }

    // x of the caret before the byte index in one line
    pub fn caret(&mut self, face: Face, size: f32, line: &str, index: usize) -> f32 {
        let end: usize = motion::floor(line, index);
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

    #[expect(clippy::too_many_arguments, reason = "one argument per field of the painter text shape")]
    pub(crate) fn drawForm(
        &mut self,
        list: &mut DrawList,
        face: Face,
        size: f32,
        text: &str,
        position: Vec2,
        color: Color,
        form: Form,
    ) {
        let pixels: u32 = self.pixels(size);
        self.font(face).drawForm(list, text, position, pixels, color, form);
    }

    pub(crate) fn flush(&mut self, gpu: &mut dyn Textures) -> Result<(), GuiError> {
        self.m_sans.flush(gpu)?;

        self.m_bold.flush(gpu)?;

        self.m_mono.flush(gpu)?;

        for (_, font) in &mut self.m_named {
            font.flush(gpu)?;
        }
        Ok(())
    }
}

// one line of text as a room lets it show
#[derive(Clone, Debug, PartialEq)]
pub struct Fitted {
    pub m_text: String,
    pub m_size: f32,
    pub m_wrap: Option<f32>,
    pub m_measured: Vec2,
}

fn fits(size: Vec2, room: Vec2) -> bool { size.x <= room.x + sizes::SLACK && size.y <= room.y + sizes::SLACK }

// whole pixels up to the sharp size, then coarse steps up to the largest size the atlas takes
fn snap(pixels: f32, sharp: f32) -> f32 {
    let exact: f32 = pixels.round().max(1.0);
    if exact <= sharp {
        return exact.min(sizes::MAX);
    }

    ((exact / sizes::STEP).round() * sizes::STEP).min(sizes::MAX)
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
        assert_eq!(snap(13.4, sizes::SHARP), 13.0);
        assert_eq!(snap(45.0, sizes::SHARP), 48.0);
        assert_eq!(snap(900.0, sizes::SHARP), sizes::MAX);
    }

    #[test]
    fn aDenseScreenKeepsInterfaceSizesApart() {
        const DENSE: f32 = 2.5;
        let pixels = |size: f32| snap(size * DENSE, sizes::SHARP * DENSE);
        assert_eq!([15.0, 16.0, 17.0].map(pixels), [38.0, 40.0, 43.0]);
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
    fn floorNeverSplitsACharacter() {
        assert_eq!(motion::floor("é", 1), 0);
        assert_eq!(motion::floor("ab", 9), 2);
    }
}
