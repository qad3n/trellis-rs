use crate::atlas::ShelfPacker;
use crate::batch::{DrawList, Sprite, TextureId};
use crate::canvas::PixelCanvas;
use crate::error::RenderError;
use crate::fallback::{self, Drawn};
use crate::live::DirtyArea;
use crate::textures::Textures;
use trellis_core::math::{Color, Rect};
use trellis_core::{FxHashMap, Vec2};

const GLYPH_ATLAS_SIZE: u32 = 1024;
const WHITE_CHANNEL: u8 = 255;
// sideways lean of slanted text per pixel of height
const SLANT: f32 = 0.2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct GlyphKey {
    m_character: char,
    m_size: u32,
    m_slanted: bool,
}

// the unrounded width of text measured so far and its last character for kerning the next one
#[derive(Clone, Copy, Default)]
struct Pen {
    m_width: f32,
    m_last: Option<char>,
}

#[derive(Clone, Copy)]
struct Glyph {
    m_sprite: Option<Sprite>,
    m_offset: Vec2,
    m_advance: f32,
}

pub struct Font {
    m_font: fontdue::Font,
    m_texture: TextureId,
    m_canvas: PixelCanvas,
    m_packer: ShelfPacker,
    m_glyphs: FxHashMap<GlyphKey, Glyph>,
    m_spans: Vec<(usize, usize)>,
    m_dirty: DirtyArea,
}

impl Font {
    pub fn load<T: Textures + ?Sized>(bytes: &[u8], gpu: &mut T) -> Result<Self, RenderError> {
        let font: fontdue::Font = fontdue::Font::from_bytes(bytes, fontdue::FontSettings::default())
            .map_err(|error| RenderError::Font(error.to_string()))?;
        let canvas: PixelCanvas = PixelCanvas::new(GLYPH_ATLAS_SIZE, GLYPH_ATLAS_SIZE);
        let texture: TextureId = gpu.create(&canvas);
        Ok(Self {
            m_font: font,
            m_texture: texture,
            m_canvas: canvas,
            m_packer: ShelfPacker::new(GLYPH_ATLAS_SIZE, GLYPH_ATLAS_SIZE),
            m_glyphs: FxHashMap::default(),
            m_spans: Vec::new(),
            m_dirty: DirtyArea::default(),
        })
    }

    // unrounded like every line metric
    pub fn lineHeight(&self, size: u32) -> f32 {
        self.m_font.horizontal_line_metrics(size as f32).map_or(size as f32, |metrics| metrics.new_line_size)
    }

    pub fn ascent(&self, size: u32) -> f32 {
        self.m_font.horizontal_line_metrics(size as f32).map_or(size as f32, |metrics| metrics.ascent)
    }

    // whole pixel baseline of a line whose box starts at a top
    fn baseline(&self, top: f32, size: u32) -> f32 { (top + self.ascent(size)).round() }

    fn glyph(&mut self, character: char, size: u32, slanted: bool) -> Glyph {
        let key: GlyphKey = GlyphKey { m_character: character, m_size: size, m_slanted: slanted };
        if let Some(glyph) = self.m_glyphs.get(&key) {
            return *glyph;
        }

        let known: bool = character.is_control() || self.m_font.lookup_glyph_index(character) != 0;
        let borrowed: Option<Drawn> = if known {
            None
        } else {
            fallback::draw(character, size as f32)
        };
        let upright: Drawn = borrowed.unwrap_or_else(|| self.rasterize(character, size));
        let drawn: Drawn = if slanted { lean(&upright) } else { upright };
        let sprite: Option<Sprite> = if drawn.m_width == 0 || drawn.m_height == 0 {
            None
        } else {
            self.packGlyph(drawn.m_width, drawn.m_height, &drawn.m_coverage)
        };
        let glyph: Glyph = Glyph { m_sprite: sprite, m_offset: drawn.m_offset, m_advance: drawn.m_advance };
        self.m_glyphs.insert(key, glyph);
        glyph
    }

    fn rasterize(&self, character: char, size: u32) -> Drawn {
        let (metrics, coverage): (fontdue::Metrics, Vec<u8>) = self.m_font.rasterize(character, size as f32);
        Drawn {
            m_width: metrics.width as u32,
            m_height: metrics.height as u32,
            m_offset: Vec2::new(metrics.xmin as f32, -(metrics.height as i32 + metrics.ymin) as f32),
            m_advance: metrics.advance_width,
            m_coverage: coverage,
        }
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

    fn kern(&self, previous: Option<char>, character: char, size: u32) -> f32 {
        previous.and_then(|left| self.m_font.horizontal_kern(left, character, size as f32)).unwrap_or(0.0)
    }

    fn lineWidth(&mut self, line: &str, size: u32) -> f32 { self.advance(line, size, Pen::default()).m_width.ceil() }

    // carries a pen across a run of text, so a line measured in pieces sums exactly as when measured whole
    fn advance(&mut self, run: &str, size: u32, pen: Pen) -> Pen {
        let Pen { m_width: mut width, m_last: mut previous } = pen;
        for character in run.chars() {
            width += self.kern(previous, character, size) + self.glyph(character, size, false).m_advance;
            previous = Some(character);
        }
        Pen { m_width: width, m_last: previous }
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
        self.drawLines(list, text, position, size, color, false);
    }

    // the same leaning to the right with the widths of upright text
    pub fn drawSlanted(&mut self, list: &mut DrawList, text: &str, position: Vec2, size: u32, color: Color) {
        self.drawLines(list, text, position, size, color, true);
    }

    fn drawLines(&mut self, list: &mut DrawList, text: &str, position: Vec2, size: u32, color: Color, slanted: bool) {
        let lineHeight: f32 = self.lineHeight(size);
        for (index, line) in text.split('\n').enumerate() {
            let top: f32 = position.y + index as f32 * lineHeight;
            let pen: Vec2 = Vec2::new(position.x.round(), self.baseline(top, size));
            self.drawLine(list, line, pen, size, color, slanted);
        }
    }

    // position is the pen on the baseline
    fn drawLine(&mut self, list: &mut DrawList, line: &str, position: Vec2, size: u32, color: Color, slanted: bool) {
        let mut penX: f32 = position.x;
        let mut previous: Option<char> = None;
        for character in line.chars() {
            penX += self.kern(previous, character, size);

            let glyph: Glyph = self.glyph(character, size, slanted);
            if let Some(sprite) = glyph.m_sprite {
                let dest: Rect = Rect::fromPosSize(
                    Vec2::new((penX + glyph.m_offset.x).round(), position.y + glyph.m_offset.y),
                    sprite.m_size,
                );
                list.sprite(&sprite, dest, color);
            }
            penX += glyph.m_advance;
            previous = Some(character);
        }
    }

    pub fn drawAligned(
        &mut self,
        list: &mut DrawList,
        text: &str,
        bounds: Rect,
        size: u32,
        color: Color,
        align: TextAlign,
    ) {
        let measured: Vec2 = self.extent(text, size);
        let x: f32 = match align {
            TextAlign::Left => bounds.x,
            TextAlign::Center => (bounds.x + (bounds.w - measured.x) * 0.5).round(),
            TextAlign::Right => bounds.right() - measured.x,
        };
        // line boxes carry descent and leading below the baseline so centre the ink instead
        let ink: f32 = measured.y - self.lineHeight(size) + self.ascent(size);
        let y: f32 = bounds.y + (bounds.h - ink) * 0.5;
        self.draw(list, text, Vec2::new(x, y), size, color);
    }

    fn wrapSpans(&mut self, text: &str, size: u32, maxWidth: f32, spans: &mut Vec<(usize, usize)>) {
        spans.clear();

        let base: usize = text.as_ptr() as usize;
        let mut paragraphStart: usize = 0;
        for paragraph in text.split('\n') {
            // each word only measures itself and the gap before it, never the whole line again
            let mut line: Option<(usize, usize, Pen)> = None;
            for word in paragraph.split_whitespace() {
                let start: usize = word.as_ptr() as usize - base;
                let end: usize = start + word.len();
                let Some((lineStart, lineEnd, pen)) = line else {
                    line = Some(self.startLine(text, (start, end), size, maxWidth, spans));
                    continue;
                };

                let wider: Pen = self.advance(&text[lineEnd..end], size, pen);
                if wider.m_width.ceil() <= maxWidth {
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
    ) -> (usize, usize, Pen) {
        let (mut start, end): (usize, usize) = word;
        let mut pen: Pen = Pen::default();
        for (offset, character) in text[word.0..end].char_indices() {
            let index: usize = word.0 + offset;
            let next: Pen = self.advance(&text[index..index + character.len_utf8()], size, pen);
            if next.m_width.ceil() > maxWidth && index > start {
                spans.push((start, index));

                start = index;
                pen = self.advance(&text[index..index + character.len_utf8()], size, Pen::default());
                continue;
            }

            pen = next;
        }
        (start, end, pen)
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
            self.drawLine(list, &text[*start..*end], pen, size, color, false);
        }

        let height: f32 = (spans.len() as f32 * lineHeight).ceil();

        self.m_spans = spans;
        height
    }

    pub fn flush<T: Textures + ?Sized>(&mut self, gpu: &mut T) -> Result<(), RenderError> {
        let Some(area) = self.m_dirty.take() else {
            return Ok(());
        };

        gpu.patch(self.m_texture, &self.m_canvas, area)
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
}
