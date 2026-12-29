use crate::batch::{DrawList, Sprite, TextureId};
use crate::canvas::PixelCanvas;
use crate::error::RenderError;
use crate::gpu::Gpu;
use crate::post::PostPass;
use crate::surface::Surface;
use crate::textures::Textures;
use trellis_core::math::Color;

#[derive(Clone, Copy, Debug)]
pub struct SurfaceSettings {
    pub m_width: u32,
    pub m_height: u32,
    pub m_vsync: bool,
}

// one gpu with one surface, the shape a single window game wants
pub struct Renderer {
    m_gpu: Gpu,
    m_surface: Surface,
}

impl Renderer {
    pub fn forWindow<W: wgpu::DisplayAndWindowHandle + 'static>(
        window: W,
        settings: SurfaceSettings,
    ) -> Result<Self, RenderError> {
        let (gpu, surface): (Gpu, Surface) = Gpu::forWindow(window, settings)?;
        Ok(Self { m_gpu: gpu, m_surface: surface })
    }

    pub fn offscreen(width: u32, height: u32) -> Result<Self, RenderError> {
        let mut gpu: Gpu = Gpu::headless()?;
        let surface: Surface = Surface::offscreen(&mut gpu, width, height);
        Ok(Self { m_gpu: gpu, m_surface: surface })
    }

    pub fn gpuSummary(&self) -> &str { self.m_gpu.summary() }

    pub fn textureCount(&self) -> usize { self.m_gpu.textureCount() }

    pub fn size(&self) -> (u32, u32) { self.m_surface.size() }

    pub fn whiteSprite(&self) -> Sprite { self.m_gpu.whiteSprite() }

    pub fn resize(&mut self, width: u32, height: u32) { self.m_surface.resize(width, height); }

    // an empty chain turns the post pass off
    pub fn setPost(&mut self, passes: &[PostPass<'_>]) -> Result<(), RenderError> { self.m_surface.setPost(passes) }

    pub fn setPostPixel(&mut self, pixel: f32) { self.m_surface.setPostPixel(pixel); }

    pub fn createTexture(&mut self, canvas: &PixelCanvas) -> TextureId { self.m_gpu.createTexture(canvas) }

    pub fn freeTexture(&mut self, id: TextureId) { self.m_gpu.freeTexture(id); }

    pub fn updateTexture(&mut self, id: TextureId, canvas: &PixelCanvas) -> Result<(), RenderError> {
        self.m_gpu.updateTexture(id, canvas)
    }

    pub fn updateRegion(&mut self, id: TextureId, canvas: &PixelCanvas, area: [u32; 4]) -> Result<(), RenderError> {
        self.m_gpu.updateRegion(id, canvas, area)
    }

    pub fn render(&mut self, list: &DrawList, clear: Color) -> Result<(), RenderError> {
        self.m_surface.render(&self.m_gpu, list, clear, || {})
    }

    pub fn capture(&mut self, list: &DrawList, clear: Color) -> Result<PixelCanvas, RenderError> {
        self.m_surface.capture(&self.m_gpu, list, clear)
    }
}

impl Textures for Renderer {
    fn white(&self) -> Sprite { self.m_gpu.white() }

    fn create(&mut self, canvas: &PixelCanvas) -> TextureId { self.m_gpu.create(canvas) }

    fn free(&mut self, id: TextureId) { self.m_gpu.free(id); }

    fn replace(&mut self, id: TextureId, canvas: &PixelCanvas) -> Result<(), RenderError> {
        self.m_gpu.replace(id, canvas)
    }

    fn patch(&mut self, id: TextureId, canvas: &PixelCanvas, area: [u32; 4]) -> Result<(), RenderError> {
        self.m_gpu.patch(id, canvas, area)
    }
}
