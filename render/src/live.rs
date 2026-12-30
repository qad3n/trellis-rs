use crate::batch::TextureId;
use crate::canvas::PixelCanvas;
use crate::error::RenderError;
use crate::textures::Textures;

// the smallest box around every change since the last upload kept as left top right bottom
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DirtyArea {
    m_box: Option<[u32; 4]>,
}

impl DirtyArea {
    pub(crate) fn add(&mut self, x: u32, y: u32, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }

        let (right, bottom): (u32, u32) = (x + width, y + height);
        self.m_box = Some(match self.m_box {
            Some([left, top, oldRight, oldBottom]) => {
                [left.min(x), top.min(y), oldRight.max(right), oldBottom.max(bottom)]
            }

            None => [x, y, right, bottom],
        });
    }

    // sends the area and the box starts empty again
    pub(crate) fn flush<T: Textures + ?Sized>(
        &mut self,
        gpu: &mut T,
        texture: TextureId,
        canvas: &PixelCanvas,
    ) -> Result<(), RenderError> {
        let Some(area) = self.take() else {
            return Ok(());
        };

        gpu.patch(texture, canvas, area)
    }

    // the area as x y width height
    fn take(&mut self) -> Option<[u32; 4]> {
        self.m_box.take().map(|[left, top, right, bottom]| [left, top, right - left, bottom - top])
    }
}

// a texture drawn on the cpu while the game runs that sends only the changed area on flush
pub struct LiveTexture {
    m_texture: TextureId,
    m_canvas: PixelCanvas,
    m_dirty: DirtyArea,
}

impl LiveTexture {
    pub fn new<T: Textures + ?Sized>(gpu: &mut T, canvas: PixelCanvas) -> Self {
        let texture: TextureId = gpu.create(&canvas);
        Self { m_texture: texture, m_canvas: canvas, m_dirty: DirtyArea::default() }
    }

    pub fn texture(&self) -> TextureId { self.m_texture }

    pub fn canvas(&self) -> &PixelCanvas { &self.m_canvas }

    // the caller names the area it is about to draw so the next flush sends it
    pub fn edit(&mut self, x: u32, y: u32, width: u32, height: u32) -> &mut PixelCanvas {
        let (left, top): (u32, u32) = (x.min(self.m_canvas.width()), y.min(self.m_canvas.height()));
        let right: u32 = (x + width).min(self.m_canvas.width());
        let bottom: u32 = (y + height).min(self.m_canvas.height());
        self.m_dirty.add(left, top, right - left, bottom - top);
        &mut self.m_canvas
    }

    pub fn replace(&mut self, canvas: PixelCanvas) -> Result<(), RenderError> {
        if (canvas.width(), canvas.height()) != (self.m_canvas.width(), self.m_canvas.height()) {
            return Err(RenderError::Texture(format!(
                "live texture is {}x{} and cannot take a {}x{} canvas",
                self.m_canvas.width(),
                self.m_canvas.height(),
                canvas.width(),
                canvas.height()
            )));
        }

        self.m_dirty.add(0, 0, canvas.width(), canvas.height());

        self.m_canvas = canvas;
        Ok(())
    }

    pub fn flush<T: Textures + ?Sized>(&mut self, gpu: &mut T) -> Result<(), RenderError> {
        self.m_dirty.flush(gpu, self.m_texture, &self.m_canvas)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_area_grows_to_cover_every_change() {
        let mut area: DirtyArea = DirtyArea::default();
        assert!(area.take().is_none());

        area.add(4, 6, 2, 2);
        area.add(1, 8, 1, 4);

        assert_eq!(area.take(), Some([1, 6, 5, 6]));

        assert!(area.take().is_none());
    }

    #[test]
    fn dirty_area_skips_empty_changes() {
        let mut area: DirtyArea = DirtyArea::default();
        area.add(3, 3, 0, 5);

        assert!(area.take().is_none());
    }
}
