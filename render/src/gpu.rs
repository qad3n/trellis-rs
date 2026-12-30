use crate::batch::{Sprite, TextureId, Vertex};
use crate::canvas::PixelCanvas;
use crate::error::RenderError;
use crate::renderer::SurfaceSettings;
use crate::shape::ShapeVertex;
use crate::surface::Surface;
use crate::textures::Textures;
use trellis_core::Vec2;
use trellis_core::math::Rect;

const SPRITE_SHADER: &str = include_str!("shader.wgsl");
const SHAPE_SHADER: &str = include_str!("shape.wgsl");
const SPRITE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
pub(crate) const BYTES_PER_PIXEL: u32 = 4;
const WHITE_PIXEL: [u8; 4] = [255, 255, 255, 255];

const ADDITIVE_BLENDING: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
};

pub(crate) fn uniformEntry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

pub(crate) fn textureEntry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

pub(crate) fn samplerEntry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
        count: None,
    }
}

// one flat image without mips
pub(crate) fn planeTexture(
    device: &wgpu::Device,
    label: &str,
    (width, height): (u32, u32),
    format: wgpu::TextureFormat,
    usage: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

// draws into one view with no depth
pub(crate) fn colorPass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load, store: wgpu::StoreOp::Store },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

struct GpuTexture {
    m_texture: wgpu::Texture,
    m_bindGroup: wgpu::BindGroup,
    m_width: u32,
    m_height: u32,
}

// every pipeline one target format needs and wgpu handles clone cheaply
#[derive(Clone)]
pub(crate) struct Pipelines {
    pub(crate) m_format: wgpu::TextureFormat,
    pub(crate) m_alpha: wgpu::RenderPipeline,
    pub(crate) m_additive: wgpu::RenderPipeline,
    pub(crate) m_silhouette: wgpu::RenderPipeline,
    pub(crate) m_shape: wgpu::RenderPipeline,
}

// the device and everything windows share so several surfaces draw the same textures
pub struct Gpu {
    m_instance: wgpu::Instance,
    m_adapter: wgpu::Adapter,
    m_device: wgpu::Device,
    m_queue: wgpu::Queue,
    m_spriteShader: wgpu::ShaderModule,
    m_shapeShader: wgpu::ShaderModule,
    m_globalsLayout: wgpu::BindGroupLayout,
    m_textureLayout: wgpu::BindGroupLayout,
    m_spriteLayout: wgpu::PipelineLayout,
    m_shapeLayout: wgpu::PipelineLayout,
    m_pipelines: Vec<Pipelines>,
    m_sampler: wgpu::Sampler,
    m_textures: Vec<GpuTexture>,
    // ids whose picture was let go, the next new texture takes one before the list grows
    m_freed: Vec<TextureId>,
    m_summary: String,
}

impl Gpu {
    pub fn forWindow<W: wgpu::DisplayAndWindowHandle + 'static>(
        window: W,
        settings: SurfaceSettings,
    ) -> Result<(Self, Surface), RenderError> {
        let instance: wgpu::Instance = newInstance();
        let target: wgpu::Surface<'static> =
            instance.create_surface(window).map_err(|error| RenderError::Surface(error.to_string()))?;
        let adapter: wgpu::Adapter = requestAdapter(&instance, Some(&target), wgpu::PowerPreference::default())?;
        let mut gpu: Self = Self::build(instance, adapter)?;
        let surface: Surface = Surface::attach(&mut gpu, target, settings)?;
        Ok((gpu, surface))
    }

    pub fn headless() -> Result<Self, RenderError> {
        let instance: wgpu::Instance = newInstance();
        // offscreen runs take the integrated gpu when there is one so a game on the discrete gpu keeps it
        let adapter: wgpu::Adapter = requestAdapter(&instance, None, wgpu::PowerPreference::LowPower)?;
        Self::build(instance, adapter)
    }

    fn build(instance: wgpu::Instance, adapter: wgpu::Adapter) -> Result<Self, RenderError> {
        let (device, queue): (wgpu::Device, wgpu::Queue) = requestDevice(&adapter)?;
        device.on_uncaptured_error(std::sync::Arc::new(|error: wgpu::Error| {
            tracing::error!(%error, "gpu validation error");
        }));
        let spriteShader: wgpu::ShaderModule = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("sprite shader"),
            source: wgpu::ShaderSource::Wgsl(SPRITE_SHADER.into()),
        });
        let shapeShader: wgpu::ShaderModule = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shape shader"),
            source: wgpu::ShaderSource::Wgsl(SHAPE_SHADER.into()),
        });
        let globalsLayout: wgpu::BindGroupLayout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals layout"),
            entries: &[uniformEntry(0, wgpu::ShaderStages::VERTEX)],
        });
        let textureLayout: wgpu::BindGroupLayout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture layout"),
            entries: &[textureEntry(0), samplerEntry(1)],
        });
        let spriteLayout: wgpu::PipelineLayout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprite pipeline layout"),
            bind_group_layouts: &[Some(&globalsLayout), Some(&textureLayout)],
            immediate_size: 0,
        });
        let shapeLayout: wgpu::PipelineLayout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shape pipeline layout"),
            bind_group_layouts: &[Some(&globalsLayout)],
            immediate_size: 0,
        });
        let sampler: wgpu::Sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("pixel sampler"),
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let summary: String = adapterInfo(&adapter);
        tracing::info!(adapter = %summary, "gpu ready");

        let mut gpu: Self = Self {
            m_instance: instance,
            m_adapter: adapter,
            m_device: device,
            m_queue: queue,
            m_spriteShader: spriteShader,
            m_shapeShader: shapeShader,
            m_globalsLayout: globalsLayout,
            m_textureLayout: textureLayout,
            m_spriteLayout: spriteLayout,
            m_shapeLayout: shapeLayout,
            m_pipelines: Vec::new(),
            m_sampler: sampler,
            m_textures: Vec::new(),
            m_freed: Vec::new(),
            m_summary: summary,
        };
        let white: PixelCanvas = PixelCanvas::fromRgba(1, 1, &WHITE_PIXEL)?;
        gpu.createTexture(&white);
        Ok(gpu)
    }

    pub fn summary(&self) -> &str { &self.m_summary }

    pub fn textureCount(&self) -> usize { self.m_textures.len() }

    pub fn whiteSprite(&self) -> Sprite {
        Sprite { m_texture: TextureId(0), m_uv: Rect::new(0.0, 0.0, 1.0, 1.0), m_size: Vec2::ONE }
    }

    pub fn createTexture(&mut self, canvas: &PixelCanvas) -> TextureId {
        let gpuTexture: GpuTexture = self.upload(canvas);
        if let Some(id) = self.m_freed.pop() {
            self.m_textures[id.0 as usize] = gpuTexture;
            return id;
        }

        self.m_textures.push(gpuTexture);
        TextureId((self.m_textures.len() - 1) as u32)
    }

    // lets go of a texture's memory, nothing may draw with the id until a new texture is given it
    pub fn freeTexture(&mut self, id: TextureId) {
        let held: bool = (id.0 as usize) < self.m_textures.len() && !self.m_freed.contains(&id);
        if !held {
            return;
        }

        self.m_textures[id.0 as usize] = self.upload(&PixelCanvas::new(1, 1));

        self.m_freed.push(id);
    }

    pub fn updateTexture(&mut self, id: TextureId, canvas: &PixelCanvas) -> Result<(), RenderError> {
        let existing: &GpuTexture = self.texture(id)?;
        if existing.m_width == canvas.width() && existing.m_height == canvas.height() {
            self.writePixels(&existing.m_texture, canvas, [0, 0, canvas.width(), canvas.height()]);
        } else {
            let replacement: GpuTexture = self.upload(canvas);
            self.m_textures[id.0 as usize] = replacement;
        }
        Ok(())
    }

    // sends one changed area of a canvas the texture already mirrors at the same size
    pub fn updateRegion(&mut self, id: TextureId, canvas: &PixelCanvas, area: [u32; 4]) -> Result<(), RenderError> {
        let existing: &GpuTexture = self.texture(id)?;
        if existing.m_width != canvas.width() || existing.m_height != canvas.height() {
            return Err(RenderError::Texture(format!(
                "texture {} is {}x{} but the canvas is {}x{}",
                id.0,
                existing.m_width,
                existing.m_height,
                canvas.width(),
                canvas.height()
            )));
        }

        self.writePixels(&existing.m_texture, canvas, area);
        Ok(())
    }

    pub(crate) fn instance(&self) -> &wgpu::Instance { &self.m_instance }

    pub(crate) fn adapter(&self) -> &wgpu::Adapter { &self.m_adapter }

    pub(crate) fn device(&self) -> &wgpu::Device { &self.m_device }

    pub(crate) fn queue(&self) -> &wgpu::Queue { &self.m_queue }

    pub(crate) fn globalsLayout(&self) -> &wgpu::BindGroupLayout { &self.m_globalsLayout }

    pub(crate) fn bindGroup(&self, id: TextureId) -> Option<&wgpu::BindGroup> {
        self.m_textures.get(id.0 as usize).map(|texture| &texture.m_bindGroup)
    }

    // the pipelines for a target format, built the first time a surface of that format asks
    pub(crate) fn pipelines(&mut self, format: wgpu::TextureFormat) -> Pipelines {
        if let Some(found) = self.m_pipelines.iter().find(|pipelines| pipelines.m_format == format) {
            return found.clone();
        }

        let device: &wgpu::Device = &self.m_device;
        let sprite = |blend: wgpu::BlendState, fragment: &str| {
            buildPipeline(
                device,
                &self.m_spriteLayout,
                &self.m_spriteShader,
                &spriteVertexLayout(),
                format,
                blend,
                fragment,
            )
        };
        let built: Pipelines = Pipelines {
            m_format: format,
            m_alpha: sprite(wgpu::BlendState::ALPHA_BLENDING, "fs_main"),
            m_additive: sprite(ADDITIVE_BLENDING, "fs_main"),
            m_silhouette: sprite(wgpu::BlendState::ALPHA_BLENDING, "fs_fill"),
            m_shape: buildPipeline(
                device,
                &self.m_shapeLayout,
                &self.m_shapeShader,
                &shapeVertexLayout(),
                format,
                wgpu::BlendState::ALPHA_BLENDING,
                "fs_main",
            ),
        };
        self.m_pipelines.push(built.clone());
        built
    }

    fn texture(&self, id: TextureId) -> Result<&GpuTexture, RenderError> {
        self.m_textures.get(id.0 as usize).ok_or_else(|| RenderError::Texture(format!("unknown texture id {}", id.0)))
    }

    fn upload(&self, canvas: &PixelCanvas) -> GpuTexture {
        let texture: wgpu::Texture = planeTexture(
            &self.m_device,
            "sprite texture",
            (canvas.width(), canvas.height()),
            SPRITE_FORMAT,
            wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        );
        self.writePixels(&texture, canvas, [0, 0, canvas.width(), canvas.height()]);

        let view: wgpu::TextureView = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let bindGroup: wgpu::BindGroup = self.m_device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sprite texture bind group"),
            layout: &self.m_textureLayout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.m_sampler) },
            ],
        });
        GpuTexture { m_texture: texture, m_bindGroup: bindGroup, m_width: canvas.width(), m_height: canvas.height() }
    }

    // area is x y width height inside the canvas and rows are read straight out of the whole canvas
    fn writePixels(&self, texture: &wgpu::Texture, canvas: &PixelCanvas, area: [u32; 4]) {
        let [x, y, width, height]: [u32; 4] = area;
        let stride: u32 = canvas.width() * BYTES_PER_PIXEL;
        self.m_queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d { x, y, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            canvas.asBytes(),
            wgpu::TexelCopyBufferLayout {
                offset: u64::from(y * stride + x * BYTES_PER_PIXEL),
                bytes_per_row: Some(stride),
                rows_per_image: Some(height),
            },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
    }
}

impl Textures for Gpu {
    fn white(&self) -> Sprite { self.whiteSprite() }

    fn create(&mut self, canvas: &PixelCanvas) -> TextureId { self.createTexture(canvas) }

    fn free(&mut self, id: TextureId) { self.freeTexture(id); }

    fn replace(&mut self, id: TextureId, canvas: &PixelCanvas) -> Result<(), RenderError> {
        self.updateTexture(id, canvas)
    }

    fn patch(&mut self, id: TextureId, canvas: &PixelCanvas, area: [u32; 4]) -> Result<(), RenderError> {
        self.updateRegion(id, canvas, area)
    }
}

fn newInstance() -> wgpu::Instance {
    wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env())
}

fn adapterInfo(adapter: &wgpu::Adapter) -> String {
    let info: wgpu::AdapterInfo = adapter.get_info();
    format!("{} ({:?}), driver {} {}", info.name, info.backend, info.driver, info.driver_info)
}

fn spriteVertexLayout() -> (u64, Vec<wgpu::VertexAttribute>) {
    let attributes: [wgpu::VertexAttribute; 3] =
        wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Unorm8x4];
    (std::mem::size_of::<Vertex>() as u64, attributes.to_vec())
}

fn shapeVertexLayout() -> (u64, Vec<wgpu::VertexAttribute>) {
    let attributes: [wgpu::VertexAttribute; 5] = wgpu::vertex_attr_array![
        0 => Float32x2,
        1 => Float32x2,
        2 => Float32x2,
        3 => Float32x2,
        4 => Unorm8x4
    ];
    (std::mem::size_of::<ShapeVertex>() as u64, attributes.to_vec())
}

fn buildPipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    vertexLayout: &(u64, Vec<wgpu::VertexAttribute>),
    format: wgpu::TextureFormat,
    blend: wgpu::BlendState,
    fragmentEntry: &str,
) -> wgpu::RenderPipeline {
    let (stride, attributes): &(u64, Vec<wgpu::VertexAttribute>) = vertexLayout;
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("sprite pipeline"),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: *stride,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes,
            })],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fragmentEntry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: Some(blend), write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn requestAdapter(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'static>>,
    fallback: wgpu::PowerPreference,
) -> Result<wgpu::Adapter, RenderError> {
    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::from_env().unwrap_or(fallback),
        force_fallback_adapter: false,
        compatible_surface: surface,
        apply_limit_buckets: false,
    }))
    .map_err(|error| RenderError::Adapter(error.to_string()))
}

fn requestDevice(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), RenderError> {
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: Some("device"),
        required_features: wgpu::Features::empty(),
        required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    }))
    .map_err(|error| RenderError::Device(error.to_string()))
}
