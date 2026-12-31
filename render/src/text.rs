use crate::atlas::ShelfPacker;
use crate::batch::{DrawList, Sprite, TextureId};
use crate::canvas::PixelCanvas;
use crate::error::RenderError;
use crate::face::{Drawn, Face};
use crate::fallback;
use crate::live::DirtyArea;
use crate::textures::Textures;
use std::ops::RangeInclusive;
use std::sync::Arc;
use trellis_core::math::{Color, Rect};
use trellis_core::{FxHashMap, Vec2};

const GLYPH_ATLAS_SIZE: u32 = 1024;
const WHITE_CHANNEL: u8 = 255;
// sideways lean of slanted text per pixel of height
const SLANT: f32 = 0.2;
// private characters an icon font may fill
const ICONS: RangeInclusive<char> = '\u{E000}'..='\u{F8FF}';

// how a glyph is cut from its outline
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Form {
    #[default]
    Upright,
    Slanted,
    // grown by a pixel on each side to lie under the upright one
    Edge,
}

// pictures of the host drawn as characters of any text
#[derive(Clone)]
pub struct Icons(Arc<Face>);

impl Icons {
    pub fn load(bytes: &[u8]) -> Result<Self, RenderError> { Ok(Self(Arc::new(Face::load(bytes)?))) }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    m_character: char,
    m_size: u32,
    m_form: Form,
}

#[derive(Clone, Copy)]
struct Glyph {
    m_sprite: Option<Sprite>,
    m_offset: Vec2,
    m_advance: f32,
}

pub struct Font {
    m_face: Face,
    m_icons: Option<Icons>,
    m_texture: TextureId,
    m_canvas: PixelCanvas,
    m_packer: ShelfPacker,
    m_glyphs: FxHashMap<GlyphKey, Glyph>,
    m_spans: Vec<(usize, usize)>,
    m_dirty: DirtyArea,
}

impl Font {
    pub fn load<T: Textures + ?Sized>(bytes: &[u8], gpu: &mut T) -> Result<Self, RenderError> {
        let face: Face = Face::load(bytes)?;
        let canvas: PixelCanvas = PixelCanvas::new(GLYPH_ATLAS_SIZE, GLYPH_ATLAS_SIZE);
        let texture: TextureId = gpu.create(&canvas);
        Ok(Self {
            m_face: face,
            m_icons: None,
            m_texture: texture,
            m_canvas: canvas,
            m_packer: ShelfPacker::new(GLYPH_ATLAS_SIZE, GLYPH_ATLAS_SIZE),
            m_glyphs: FxHashMap::default(),
            m_spans: Vec::new(),
            m_dirty: DirtyArea::default(),
        })
    }

    // icons win over private characters of the font itself
    pub fn setIcons(&mut self, icons: Icons) {
        self.m_icons = Some(icons);

        self.m_glyphs.retain(|key, _| !ICONS.contains(&key.m_character));
    }

    // unrounded like every line metric
    pub fn lineHeight(&self, size: u32) -> f32 { self.m_face.line(size).1 }

    pub fn ascent(&self, size: u32) -> f32 { self.m_face.line(size).0 }

    // whole pixels a capital letter covers
    pub fn capital(&self, size: u32) -> f32 { self.m_face.capital(size).round() }

    // whole pixel baseline of a line whose box starts at a top
    fn baseline(&self, top: f32, size: u32) -> f32 { (top + self.ascent(size)).round() }

    fn glyph(&mut self, character: char, size: u32, form: Form) -> Glyph {
        let key: GlyphKey = GlyphKey { m_character: character, m_size: size, m_form: form };
        if let Some(glyph) = self.m_glyphs.get(&key) {
            return *glyph;
        }

        let upright: Drawn = self.upright(character, size).unwrap_or_default();
        let drawn: Drawn = match form {
            Form::Upright => upright,
            Form::Slanted => lean(&upright),
            Form::Edge => grow(&upright),
        };
        let sprite: Option<Sprite> = if drawn.m_width == 0 || drawn.m_height == 0 {
            None
        } else {
            self.packGlyph(drawn.m_width, drawn.m_height, &drawn.m_coverage)
        };
        let glyph: Glyph = Glyph { m_sprite: sprite, m_offset: drawn.m_offset, m_advance: drawn.m_advance };
        self.m_glyphs.insert(key, glyph);
        glyph
    }

    fn upright(&mut self, character: char, size: u32) -> Option<Drawn> {
        let icon: Option<Drawn> = self
            .m_icons
            .as_ref()
            .filter(|_| ICONS.contains(&character))
            .and_then(|icons| icons.0.plain(character, size));
        if icon.is_some() {
            return icon;
        }

        let known: bool = character.is_control() || self.m_face.has(character);
        let borrowed: Option<Drawn> = if known {
            None
        } else {
            fallback::draw(character, size as f32)
        };
        borrowed.or_else(|| self.m_face.hinted(character, size))
    }

    fn packGlyph(&mut self, width: u32, height: u32, coverage: &[u8]) -> Option<Sprite> {
        let position: (u32, u32) = match self.m_packer.allocate(width, height) {
            Some(position) => position,

            None => {
                tracing::warn!("glyph atlas full, clearing cache");

                self.m_glyphs.clear();

                self.m_canvas = PixelCanvas::new(GLYPH_ATLAS_SIZE, GLYPH_ATLAS_SIZE);
                self.m_packer = ShelfPacker::new(GLYPH_ATLAS_SIZE, GLYPH_ATLAS_SIZE);

                self.m_dirty.add(0, 0, GLYPH_ATLAS_SIZE, GLYPH_ATLAS_SIZE);

                self.m_packer.allocate(width, height)?
            }
        };
        for row in 0..height {
            for column in 0..width {
                let alpha: u8 = coverage[(row * width + column) as usize];
                self.m_canvas.setRaw(
                    (position.0 + column) as i32,
                    (position.1 + row) as i32,
                    [WHITE_CHANNEL, WHITE_CHANNEL, WHITE_CHANNEL, alpha],
                );
            }
        }

        self.m_dirty.add(position.0, position.1, width, height);

        let atlasSize: f32 = GLYPH_ATLAS_SIZE as f32;
        Some(Sprite {
            m_texture: self.m_texture,
            m_uv: Rect::new(
                position.0 as f32 / atlasSize,
                position.1 as f32 / atlasSize,
                width as f32 / atlasSize,
                height as f32 / atlasSize,
            ),
            m_size: Vec2::new(width as f32, height as f32),
        })
    }

    fn lineWidth(&mut self, line: &str, size: u32) -> f32 {
        line.chars().map(|character| self.glyph(character, size, Form::Upright).m_advance).sum()
    }

    // the size in whole pixels
    pub fn measure(&mut self, text: &str, size: u32) -> Vec2 { self.extent(text, size).ceil() }

    // the size with the exact height of its lines
    pub fn extent(&mut self, text: &str, size: u32) -> Vec2 {
        let mut width: f32 = 0.0;
        let mut lines: u32 = 0;
        for line in text.split('\n') {
            width = width.max(self.lineWidth(line, size));
            lines += 1;
        }
        Vec2::new(width, lines as f32 * self.lineHeight(size))
    }

    pub fn draw(&mut self, list: &mut DrawList, text: &str, position: Vec2, size: u32, color: Color) {
        self.drawForm(list, text, position, size, color, Form::Upright);
    }

    // the same in a form with the widths of upright text
    pub fn drawForm(&mut self, list: &mut DrawList, text: &str, position: Vec2, size: u32, color: Color, form: Form) {
        let lineHeight: f32 = self.lineHeight(size);
        for (index, line) in text.split('\n').enumerate() {
            let top: f32 = position.y + index as f32 * lineHeight;
            let pen: Vec2 = Vec2::new(position.x.round(), self.baseline(top, size));
            self.drawLine(list, line, pen, size, color, form);
        }
    }

    // position is the pen on the baseline
    fn drawLine(&mut self, list: &mut DrawList, line: &str, position: Vec2, size: u32, color: Color, form: Form) {
        let mut penX: f32 = position.x;
        for character in line.chars() {
            let glyph: Glyph = self.glyph(character, size, form);
            if let Some(sprite) = glyph.m_sprite {
                let dest: Rect = Rect::fromPosSize(
                    Vec2::new((penX + glyph.m_offset.x).round(), position.y + glyph.m_offset.y),
                    sprite.m_size,
                );
                list.sprite(&sprite, dest, color);
            }
            penX += glyph.m_advance;
        }
    }

    fn wrapSpans(&mut self, text: &str, size: u32, maxWidth: f32, spans: &mut Vec<(usize, usize)>) {
        spans.clear();

        let base: usize = text.as_ptr() as usize;
        let mut paragraphStart: usize = 0;
        for paragraph in text.split('\n') {
            // each word only measures itself and the gap before it, never the whole line again
            let mut line: Option<(usize, usize, f32)> = None;
            for word in paragraph.split_whitespace() {
                let start: usize = word.as_ptr() as usize - base;
                let end: usize = start + word.len();
                let Some((lineStart, lineEnd, width)) = line else {
                    line = Some(self.startLine(text, (start, end), size, maxWidth, spans));
                    continue;
                };

                let wider: f32 = width + self.lineWidth(&text[lineEnd..end], size);
                if wider <= maxWidth {
                    line = Some((lineStart, end, wider));
                    continue;
                }

                spans.push((lineStart, lineEnd));

                line = Some(self.startLine(text, (start, end), size, maxWidth, spans));
            }
            spans.push(line.map_or((paragraphStart, paragraphStart), |(start, end, _)| (start, end)));

            paragraphStart += paragraph.len() + 1;
        }
    }

    // opens a line with a word, a word wider than the line breaks between characters onto lines of its own
    fn startLine(
        &mut self,
        text: &str,
        word: (usize, usize),
        size: u32,
        maxWidth: f32,
        spans: &mut Vec<(usize, usize)>,
    ) -> (usize, usize, f32) {
        let (mut start, end): (usize, usize) = word;
        let mut width: f32 = 0.0;
        for (offset, character) in text[word.0..end].char_indices() {
            let index: usize = word.0 + offset;
            let advance: f32 = self.glyph(character, size, Form::Upright).m_advance;
            if width + advance > maxWidth && index > start {
                spans.push((start, index));

                start = index;
                width = advance;
                continue;
            }

            width += advance;
        }
        (start, end, width)
    }

    pub fn measureWrapped(&mut self, text: &str, size: u32, maxWidth: f32) -> Vec2 {
        self.extentWrapped(text, size, maxWidth).ceil()
    }

    pub fn extentWrapped(&mut self, text: &str, size: u32, maxWidth: f32) -> Vec2 {
        let mut spans: Vec<(usize, usize)> = std::mem::take(&mut self.m_spans);
        self.wrapSpans(text, size, maxWidth, &mut spans);

        let width: f32 = spans.iter().map(|(start, end)| self.lineWidth(&text[*start..*end], size)).fold(0.0, f32::max);
        let height: f32 = spans.len() as f32 * self.lineHeight(size);

        self.m_spans = spans;
        Vec2::new(width, height)
    }

    pub fn drawWrapped(
        &mut self,
        list: &mut DrawList,
        text: &str,
        position: Vec2,
        size: u32,
        maxWidth: f32,
        color: Color,
    ) -> f32 {
        let mut spans: Vec<(usize, usize)> = std::mem::take(&mut self.m_spans);
        self.wrapSpans(text, size, maxWidth, &mut spans);

        let lineHeight: f32 = self.lineHeight(size);
        for (index, (start, end)) in spans.iter().enumerate() {
            let top: f32 = position.y + index as f32 * lineHeight;
            let pen: Vec2 = Vec2::new(position.x.round(), self.baseline(top, size));
            self.drawLine(list, &text[*start..*end], pen, size, color, Form::Upright);
        }

        let height: f32 = (spans.len() as f32 * lineHeight).ceil();

        self.m_spans = spans;
        height
    }

    pub fn flush<T: Textures + ?Sized>(&mut self, gpu: &mut T) -> Result<(), RenderError> {
        self.m_dirty.flush(gpu, self.m_texture, &self.m_canvas)
    }
}

// each pixel spreads to the ones beside, above and below it
fn grow(upright: &Drawn) -> Drawn {
    let (width, height): (u32, u32) = (upright.m_width, upright.m_height);
    if width == 0 || height == 0 {
        return upright.clone();
    }

    let wide: u32 = width + 2;
    let mut coverage: Vec<u8> = vec![0; (wide * (height + 2)) as usize];
    for row in 0..height {
        for column in 0..width {
            let ink: u8 = upright.m_coverage[(row * width + column) as usize];
            let middle: u32 = (row + 1) * wide + column + 1;
            for at in [middle, middle - 1, middle + 1, middle - wide, middle + wide] {
                let spot: &mut u8 = &mut coverage[at as usize];
                *spot = ink.max(*spot);
            }
        }
    }

    Drawn {
        m_width: wide,
        m_height: height + 2,
        m_offset: upright.m_offset - Vec2::ONE,
        m_coverage: coverage,
        ..upright.clone()
    }
}

// each row moves sideways by its height over the baseline
fn lean(upright: &Drawn) -> Drawn {
    let (width, height): (u32, u32) = (upright.m_width, upright.m_height);
    if width == 0 || height == 0 {
        return upright.clone();
    }

    let half: f32 = 0.5;
    let shift = |row: u32| -(upright.m_offset.y + row as f32 + half) * SLANT;
    let left: f32 = shift(height - 1).floor();
    let wide: u32 = width + (shift(0) - left).ceil() as u32 + 1;
    let mut coverage: Vec<f32> = vec![0.0; (wide * height) as usize];
    for row in 0..height {
        let moved: f32 = shift(row) - left;
        let (whole, part): (u32, f32) = (moved as u32, moved.fract());
        for column in 0..width {
            let ink: f32 = f32::from(upright.m_coverage[(row * width + column) as usize]);
            let at: usize = (row * wide + column + whole) as usize;
            coverage[at] += ink * (1.0 - part);
            coverage[at + 1] += ink * part;
        }
    }

    Drawn {
        m_width: wide,
        m_offset: upright.m_offset + Vec2::new(left, 0.0),
        m_coverage: coverage.into_iter().map(|ink| ink.round() as u8).collect(),
        ..upright.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slantedGlyphsLeanAroundTheBaseline() {
        // a bar of ten rows over the baseline and five under it
        let bar: Drawn = Drawn {
            m_width: 1,
            m_height: 15,
            m_offset: Vec2::new(0.0, -10.0),
            m_advance: 3.0,
            m_coverage: vec![WHITE_CHANNEL; 15],
        };
        let leaned: Drawn = lean(&bar);
        let center = |row: u32| {
            let inks = (0..leaned.m_width)
                .map(|column| f32::from(leaned.m_coverage[(row * leaned.m_width + column) as usize]) * column as f32);
            leaned.m_offset.x + inks.sum::<f32>() / f32::from(WHITE_CHANNEL)
        };

        assert!((center(0) - 1.9).abs() < 0.02 && (center(14) + 0.9).abs() < 0.02);

        assert_eq!((leaned.m_height, leaned.m_offset.y, leaned.m_advance), (15, -10.0, 3.0));
    }

    #[test]
    fn edgesGrowByOnePixelAndKeepTheAdvance() {
        let dot: Drawn = Drawn {
            m_width: 1,
            m_height: 1,
            m_offset: Vec2::new(2.0, -4.0),
            m_advance: 3.0,
            m_coverage: vec![WHITE_CHANNEL],
        };
        let grown: Drawn = grow(&dot);
        let (ink, none): (u8, u8) = (WHITE_CHANNEL, 0);

        assert_eq!(grown.m_coverage, [none, ink, none, ink, ink, ink, none, ink, none]);
        assert_eq!((grown.m_width, grown.m_height), (3, 3));
        assert_eq!((grown.m_offset, grown.m_advance), (Vec2::new(1.0, -5.0), 3.0));
    }
}
