use crate::batch::{Sprite, TextureId};
use crate::canvas::PixelCanvas;
use crate::error::RenderError;

// where fonts and pictures keep pixels
pub trait Textures {
    fn white(&self) -> Sprite;

    fn create(&mut self, canvas: &PixelCanvas) -> TextureId;

    // nothing may draw with freed id
    fn free(&mut self, id: TextureId);

    fn replace(&mut self, id: TextureId, canvas: &PixelCanvas) -> Result<(), RenderError>;

    // area is x y width height inside canvas
    fn patch(&mut self, id: TextureId, canvas: &PixelCanvas, area: [u32; 4]) -> Result<(), RenderError>;
}
