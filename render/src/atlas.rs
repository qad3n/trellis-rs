use crate::batch::{Sprite, TextureId};
use crate::canvas::PixelCanvas;
use crate::error::RenderError;
use crate::live::DirtyArea;
use crate::textures::Textures;
use trellis_core::math::Rect;
use trellis_core::{FxHashMap, Vec2};

const PADDING: u32 = 1;

#[derive(Clone, Debug)]
pub struct ShelfPacker {
    m_width: u32,
    m_height: u32,
    m_cursorX: u32,
    m_cursorY: u32,
    m_shelfHeight: u32,
}

impl ShelfPacker {
    pub(crate) fn new(width: u32, height: u32) -> Self {
        Self { m_width: width, m_height: height, m_cursorX: PADDING, m_cursorY: PADDING, m_shelfHeight: 0 }
    }

    pub(crate) fn allocate(&mut self, width: u32, height: u32) -> Option<(u32, u32)> {
        if width + PADDING * 2 > self.m_width {
            return None;
        }

        if self.m_cursorX + width + PADDING > self.m_width {
            self.m_cursorX = PADDING;
            self.m_cursorY += self.m_shelfHeight + PADDING;
            self.m_shelfHeight = 0;
        }
        if self.m_cursorY + height + PADDING > self.m_height {
            return None;
        }

        let position: (u32, u32) = (self.m_cursorX, self.m_cursorY);

        self.m_cursorX += width + PADDING;
        self.m_shelfHeight = self.m_shelfHeight.max(height);
        Some(position)
    }

    fn usedHeight(&self) -> u32 { self.m_cursorY + self.m_shelfHeight + PADDING }
}

pub struct AtlasBuilder {
    m_texture: TextureId,
    m_packer: ShelfPacker,
    m_image: PixelCanvas,
    // placements by pixel hash so frames repeated across clips and sets share one rect
    m_placed: FxHashMap<u64, Vec<(u32, u32)>>,
    m_shared: usize,
    m_dirty: DirtyArea,
}

impl AtlasBuilder {
    pub fn new(texture: TextureId, width: u32, height: u32) -> Self {
        Self {
            m_texture: texture,
            m_packer: ShelfPacker::new(width, height),
            m_image: PixelCanvas::new(width, height),
            m_placed: FxHashMap::default(),
            m_shared: 0,
            m_dirty: DirtyArea::default(),
        }
    }

    pub fn add(&mut self, canvas: &PixelCanvas) -> Result<Sprite, RenderError> {
        let hash: u64 = pixelHash(canvas);
        let known: Option<(u32, u32)> =
            self.m_placed.get(&hash).and_then(|spots| spots.iter().copied().find(|&(x, y)| self.holds(canvas, x, y)));
        let (x, y): (u32, u32) = match known {
            Some(spot) => {
                self.m_shared += 1;
                spot
            }

            None => self.place(canvas, hash)?,
        };
        let atlasWidth: f32 = self.m_image.width() as f32;
        let atlasHeight: f32 = self.m_image.height() as f32;
        Ok(Sprite {
            m_texture: self.m_texture,
            m_uv: Rect::new(
                x as f32 / atlasWidth,
                y as f32 / atlasHeight,
                canvas.width() as f32 / atlasWidth,
                canvas.height() as f32 / atlasHeight,
            ),
            m_size: Vec2::new(canvas.width() as f32, canvas.height() as f32),
        })
    }

    pub fn pixel(&self, sprite: &Sprite, x: i32, y: i32) -> [u8; 4] {
        let left: f32 = sprite.m_uv.x * self.m_image.width() as f32;
        let top: f32 = sprite.m_uv.y * self.m_image.height() as f32;
        self.m_image.get(left.round() as i32 + x, top.round() as i32 + y)
    }

    pub fn image(&self) -> &PixelCanvas { &self.m_image }

    pub fn usedHeight(&self) -> u32 { self.m_packer.usedHeight() }

    pub fn shared(&self) -> usize { self.m_shared }

    pub fn finish(self) -> PixelCanvas { self.m_image }

    // a shelf filled while the game runs sends only what was packed since the last flush
    pub fn flush<T: Textures + ?Sized>(&mut self, gpu: &mut T) -> Result<(), RenderError> {
        let Some(area) = self.m_dirty.take() else {
            return Ok(());
        };

        gpu.patch(self.m_texture, &self.m_image, area)
    }

    fn place(&mut self, canvas: &PixelCanvas, hash: u64) -> Result<(u32, u32), RenderError> {
        let spot: (u32, u32) = self
            .m_packer
            .allocate(canvas.width(), canvas.height())
            .ok_or_else(|| RenderError::Atlas(format!("no room for {}x{} sprite", canvas.width(), canvas.height())))?;
        self.m_image.blit(canvas, spot.0 as i32, spot.1 as i32);

        self.m_dirty.add(spot.0, spot.1, canvas.width(), canvas.height());

        self.m_placed.entry(hash).or_default().push(spot);
        Ok(spot)
    }

    // a hash match is only a hint so the placed pixels are compared before a rect is shared
    fn holds(&self, canvas: &PixelCanvas, x: u32, y: u32) -> bool {
        let (width, height): (u32, u32) = (canvas.width(), canvas.height());
        self.m_image.fits(x, y, width, height)
            && (0..height).all(|row| self.m_image.span(x, y + row, width) == canvas.span(0, row, width))
    }
}

// fx style word mixing is enough here because a bucket match is always confirmed by holds
fn pixelHash(canvas: &PixelCanvas) -> u64 {
    const MIX: u64 = 0x517CC1B727220A95;
    const ROTATE: u32 = 5;
    let step = |hash: u64, word: u64| (hash.rotate_left(ROTATE) ^ word).wrapping_mul(MIX);
    let (words, rest): (&[[u8; 8]], &[u8]) = canvas.asBytes().as_chunks::<8>();
    let mut hash: u64 = step(u64::from(canvas.width()), u64::from(canvas.height()));
    for word in words {
        hash = step(hash, u64::from_le_bytes(*word));
    }
    let mut tail: [u8; 8] = [0; 8];
    tail[..rest.len()].copy_from_slice(rest);
    step(hash, u64::from_le_bytes(tail))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identicalCanvasesShareOneRect() {
        const SHEET: u32 = 32;
        const DOT: u32 = 4;
        const RED: [u8; 4] = [200, 10, 10, 255];
        let mut atlas: AtlasBuilder = AtlasBuilder::new(TextureId(0), SHEET, SHEET);
        let mut dot: PixelCanvas = PixelCanvas::new(DOT, DOT);
        dot.setRaw(1, 1, RED);

        let mut other: PixelCanvas = PixelCanvas::new(DOT, DOT);
        other.setRaw(2, 2, RED);

        let first: Sprite = atlas.add(&dot).expect("room for the first dot");
        let again: Sprite = atlas.add(&dot).expect("room for the repeat");
        let moved: Sprite = atlas.add(&other).expect("room for the moved dot");

        assert_eq!(first.m_uv, again.m_uv);

        assert_ne!(first.m_uv, moved.m_uv);

        assert_eq!(atlas.shared(), 1);
    }

    #[test]
    fn packerWrapsToNextShelf() {
        let mut packer: ShelfPacker = ShelfPacker::new(20, 20);
        assert_eq!(packer.allocate(8, 4), Some((1, 1)));
        assert_eq!(packer.allocate(8, 6), Some((10, 1)));
        assert_eq!(packer.allocate(8, 4), Some((1, 8)));
    }

    #[test]
    fn packerReportsFull() {
        let mut packer: ShelfPacker = ShelfPacker::new(10, 10);
        assert!(packer.allocate(8, 8).is_some());
        assert!(packer.allocate(8, 8).is_none());
    }
}
