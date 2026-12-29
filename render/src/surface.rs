use crate::batch::{BlendMode, DrawCommand, DrawList, Primitive, Vertex};
use crate::canvas::PixelCanvas;
use crate::error::RenderError;
use crate::gpu::{BYTES_PER_PIXEL, Gpu, Pipelines};
use crate::post::{PostChain, PostPass};
use crate::renderer::SurfaceSettings;
use crate::shape::ShapeVertex;
use bytemuck::{Pod, Zeroable};
use std::sync::mpsc;
use trellis_core::math::{Color, Rect};
use wgpu::util::DeviceExt;

const OFFSCREEN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const MAX_FRAME_LATENCY: u32 = 2;

mod capacity {
    pub const VERTICES: u64 = 4096;
    pub const INDICES: u64 = 6144;
    pub const SHAPE_VERTICES: u64 = 256;
    pub const SHAPE_INDICES: u64 = 384;
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    screen_size: [f32; 2],
    padding: [f32; 2],
}

enum Target {
    Window { surface: wgpu::Surface<'static>, config: wgpu::SurfaceConfiguration },
    Offscreen { texture: wgpu::Texture, width: u32, height: u32 },
}

struct GeometryBuffer {
    m_buffer: wgpu::Buffer,
    m_capacity: u64,
    m_usage: wgpu::BufferUsages,
    m_label: &'static str,
}

impl GeometryBuffer {
    fn new(device: &wgpu::Device, capacity: u64, usage: wgpu::BufferUsages, label: &'static str) -> Self {
        let usage: wgpu::BufferUsages = usage | wgpu::BufferUsages::COPY_DST;
        let buffer: wgpu::Buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size: capacity,
            usage,
            mapped_at_creation: false,
        });
        Self { m_buffer: buffer, m_capacity: capacity, m_usage: usage, m_label: label }
    }

    fn write(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, bytes: &[u8]) {
        let needed: u64 = bytes.len() as u64;
        if needed > self.m_capacity {
            let capacity: u64 = needed.next_power_of_two();
            *self = Self::new(device, capacity, self.m_usage, self.m_label);
        }
        if needed > 0 {
            queue.write_buffer(&self.m_buffer, 0, bytes);
        }
    }
}

// one place frames land, a window or an offscreen texture, drawing with a shared gpu
pub struct Surface {
    m_device: wgpu::Device,
    m_queue: wgpu::Queue,
    m_target: Target,
    m_viewFormat: wgpu::TextureFormat,
    m_pipelines: Pipelines,
    m_globalsBuffer: wgpu::Buffer,
    m_globalsBind: wgpu::BindGroup,
    m_vertices: GeometryBuffer,
    m_indices: GeometryBuffer,
    m_shapeVertices: GeometryBuffer,
    m_shapeIndices: GeometryBuffer,
    m_post: Option<PostChain>,
}

impl Surface {
    pub fn forWindow<W: wgpu::DisplayAndWindowHandle + 'static>(
        gpu: &mut Gpu,
        window: W,
        settings: SurfaceSettings,
    ) -> Result<Self, RenderError> {
        let target: wgpu::Surface<'static> =
            gpu.instance().create_surface(window).map_err(|error| RenderError::Surface(error.to_string()))?;
        Self::attach(gpu, target, settings)
    }

    pub fn offscreen(gpu: &mut Gpu, width: u32, height: u32) -> Self {
        let texture: wgpu::Texture = createOffscreenTexture(gpu.device(), width, height);
        Self::build(gpu, Target::Offscreen { texture, width, height }, OFFSCREEN_FORMAT)
    }

    pub(crate) fn attach(
        gpu: &mut Gpu,
        surface: wgpu::Surface<'static>,
        settings: SurfaceSettings,
    ) -> Result<Self, RenderError> {
        let width: u32 = settings.m_width.max(1);
        let height: u32 = settings.m_height.max(1);
        let mut config: wgpu::SurfaceConfiguration = surface
            .get_default_config(gpu.adapter(), width, height)
            .ok_or_else(|| RenderError::Surface("surface not supported by adapter".to_string()))?;
        // every pipeline draws through this plain view so sprites, shapes and glyphs all blend srgb values alike
        let viewFormat: wgpu::TextureFormat = config.format.remove_srgb_suffix();
        if viewFormat != config.format {
            config.view_formats.push(viewFormat);
        }
        config.present_mode = if settings.m_vsync {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        };
        config.desired_maximum_frame_latency = MAX_FRAME_LATENCY;

        surface.configure(gpu.device(), &config);

        tracing::info!(adapter = %gpu.summary(), format = ?config.format, "renderer ready");
        Ok(Self::build(gpu, Target::Window { surface, config }, viewFormat))
    }

    fn build(gpu: &mut Gpu, target: Target, viewFormat: wgpu::TextureFormat) -> Self {
        let pipelines: Pipelines = gpu.pipelines(viewFormat);
        let device: &wgpu::Device = gpu.device();
        let globalsBuffer: wgpu::Buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("globals"),
            contents: bytemuck::bytes_of(&Globals { screen_size: [1.0, 1.0], padding: [0.0, 0.0] }),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let globalsBind: wgpu::BindGroup = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals bind group"),
            layout: gpu.globalsLayout(),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globalsBuffer.as_entire_binding() }],
        });
        let vertexSize: u64 = std::mem::size_of::<Vertex>() as u64;
        let shapeSize: u64 = std::mem::size_of::<ShapeVertex>() as u64;
        let indexSize: u64 = std::mem::size_of::<u32>() as u64;
        let vertex: wgpu::BufferUsages = wgpu::BufferUsages::VERTEX;
        let index: wgpu::BufferUsages = wgpu::BufferUsages::INDEX;
        Self {
            m_device: device.clone(),
            m_queue: gpu.queue().clone(),
            m_target: target,
            m_viewFormat: viewFormat,
            m_pipelines: pipelines,
            m_globalsBuffer: globalsBuffer,
            m_globalsBind: globalsBind,
            m_vertices: GeometryBuffer::new(device, capacity::VERTICES * vertexSize, vertex, "vertices"),
            m_indices: GeometryBuffer::new(device, capacity::INDICES * indexSize, index, "indices"),
            m_shapeVertices: GeometryBuffer::new(
                device,
                capacity::SHAPE_VERTICES * shapeSize,
                vertex,
                "shape vertices",
            ),
            m_shapeIndices: GeometryBuffer::new(device, capacity::SHAPE_INDICES * indexSize, index, "shape indices"),
            m_post: None,
        }
    }

    pub fn size(&self) -> (u32, u32) {
        match &self.m_target {
            Target::Window { config, .. } => (config.width, config.height),
            Target::Offscreen { width, height, .. } => (*width, *height),
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        let width: u32 = width.max(1);
        let height: u32 = height.max(1);
        match &mut self.m_target {
            Target::Window { surface, config } => {
                config.width = width;
                config.height = height;

                surface.configure(&self.m_device, config);
            }

            Target::Offscreen { texture, width: currentWidth, height: currentHeight } => {
                *texture = createOffscreenTexture(&self.m_device, width, height);
                *currentWidth = width;
                *currentHeight = height;
            }
        }
        if let Some(post) = &mut self.m_post {
            post.resize(&self.m_device, width, height);
        }
    }

    // an empty chain turns the post pass off
    pub fn setPost(&mut self, passes: &[PostPass<'_>]) -> Result<(), RenderError> {
        if passes.is_empty() {
            self.m_post = None;
            return Ok(());
        }

        let (width, height): (u32, u32) = self.size();
        self.m_post = Some(PostChain::new(&self.m_device, self.m_viewFormat, passes, width, height)?);
        Ok(())
    }

    pub fn setPostPixel(&mut self, pixel: f32) {
        if let Some(post) = &mut self.m_post {
            post.setPixel(pixel);
        }
    }

    // ready runs right before the frame goes to the window, never when there is no frame to show
    pub fn render(
        &mut self,
        gpu: &Gpu,
        list: &DrawList,
        clear: Color,
        ready: impl FnOnce(),
    ) -> Result<(), RenderError> {
        let (frame, suboptimal): (wgpu::SurfaceTexture, bool) = match &self.m_target {
            Target::Window { surface, config } => match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame) => (frame, false),
                wgpu::CurrentSurfaceTexture::Suboptimal(frame) => (frame, true),
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => return Ok(()),

                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                    tracing::warn!("surface outdated, reconfiguring");

                    surface.configure(&self.m_device, config);
                    return Ok(());
                }

                wgpu::CurrentSurfaceTexture::Validation => {
                    return Err(RenderError::Surface("validation error acquiring frame".to_string()));
                }
            },

            Target::Offscreen { texture, .. } => {
                let view: wgpu::TextureView = texture.create_view(&wgpu::TextureViewDescriptor::default());
                self.submit(gpu, list, &view, clear);
                return Ok(());
            }
        };
        let view: wgpu::TextureView = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor { format: Some(self.m_viewFormat), ..Default::default() });
        self.submit(gpu, list, &view, clear);

        drop(view);

        ready();

        self.m_queue.present(frame);

        if suboptimal && let Target::Window { surface, config } = &self.m_target {
            surface.configure(&self.m_device, config);
        }
        Ok(())
    }

    pub fn capture(&mut self, gpu: &Gpu, list: &DrawList, clear: Color) -> Result<PixelCanvas, RenderError> {
        let (texture, width, height): (wgpu::Texture, u32, u32) = match &self.m_target {
            Target::Offscreen { texture, width, height } => (texture.clone(), *width, *height),

            Target::Window { .. } => {
                return Err(RenderError::Capture("capture needs an offscreen renderer".to_string()));
            }
        };
        let view: wgpu::TextureView = texture.create_view(&wgpu::TextureViewDescriptor::default());
        self.submit(gpu, list, &view, clear);
        readTexture(&self.m_device, &self.m_queue, &texture, width, height)
    }

    fn submit(&mut self, gpu: &Gpu, list: &DrawList, view: &wgpu::TextureView, clear: Color) {
        let (width, height): (u32, u32) = self.size();
        let globals: Globals = Globals { screen_size: [width as f32, height as f32], padding: [0.0, 0.0] };
        self.m_queue.write_buffer(&self.m_globalsBuffer, 0, bytemuck::bytes_of(&globals));

        self.m_vertices.write(&self.m_device, &self.m_queue, bytemuck::cast_slice(list.vertices()));

        self.m_indices.write(&self.m_device, &self.m_queue, bytemuck::cast_slice(list.indices()));

        self.m_shapeVertices.write(&self.m_device, &self.m_queue, bytemuck::cast_slice(list.shapeVertices()));

        self.m_shapeIndices.write(&self.m_device, &self.m_queue, bytemuck::cast_slice(list.shapeIndices()));
        let mut encoder: wgpu::CommandEncoder =
            self.m_device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("frame encoder") });
        let (scene, overlay): (&[DrawCommand], &[DrawCommand]) = list.splitCommands();
        let clearLoad: wgpu::LoadOp<wgpu::Color> = wgpu::LoadOp::Clear(wgpu::Color {
            r: f64::from(clear.m_r),
            g: f64::from(clear.m_g),
            b: f64::from(clear.m_b),
            a: f64::from(clear.m_a),
        });
        match self.m_post.take() {
            Some(mut post) => {
                self.drawPass(gpu, &mut encoder, list, scene, post.sceneView(), clearLoad);

                post.run(&self.m_queue, &mut encoder, view);

                self.drawPass(gpu, &mut encoder, list, overlay, view, wgpu::LoadOp::Load);

                self.m_post = Some(post);
            }

            None => self.drawPass(gpu, &mut encoder, list, list.commands(), view, clearLoad),
        }
        self.m_queue.submit(std::iter::once(encoder.finish()));
    }

    fn drawPass(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        list: &DrawList,
        commands: &[DrawCommand],
        view: &wgpu::TextureView,
        load: wgpu::LoadOp<wgpu::Color>,
    ) {
        let (width, height): (u32, u32) = self.size();
        let mut pass: wgpu::RenderPass<'_> = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("sprite pass"),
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
        });
        if list.indices().is_empty() && list.shapeIndices().is_empty() {
            return;
        }

        pass.set_bind_group(0, &self.m_globalsBind, &[]);

        let mut bound: Option<(Primitive, BlendMode)> = None;
        for command in commands {
            if command.m_indexCount == 0 {
                continue;
            }

            let texture: Option<&wgpu::BindGroup> = match command.m_primitive {
                Primitive::Sprite => {
                    let Some(bindGroup) = gpu.bindGroup(command.m_texture) else {
                        tracing::error!(texture = command.m_texture.0, "draw command references unknown texture");
                        continue;
                    };

                    Some(bindGroup)
                }

                Primitive::Shape => None,
            };
            let scissor: [u32; 4] = match command.m_clip {
                Some(clip) => match scissorRect(clip, width, height) {
                    Some(rect) => rect,
                    None => continue,
                },
                None => [0, 0, width, height],
            };
            let [x, y, scissorWidth, scissorHeight]: [u32; 4] = scissor;
            pass.set_scissor_rect(x, y, scissorWidth, scissorHeight);

            let state: (Primitive, BlendMode) = (command.m_primitive, command.m_blend);
            if bound != Some(state) {
                self.bind(&mut pass, state, bound.map(|(primitive, _)| primitive));

                bound = Some(state);
            }
            if let Some(bindGroup) = texture {
                pass.set_bind_group(1, bindGroup, &[]);
            }
            pass.draw_indexed(command.m_indexStart..command.m_indexStart + command.m_indexCount, 0, 0..1);
        }
    }

    // sets the pipeline for a state and swaps geometry buffers only when the primitive changes
    fn bind(&self, pass: &mut wgpu::RenderPass<'_>, state: (Primitive, BlendMode), previous: Option<Primitive>) {
        let (primitive, blend): (Primitive, BlendMode) = state;
        let pipeline: &wgpu::RenderPipeline = match (primitive, blend) {
            (Primitive::Shape, _) => &self.m_pipelines.m_shape,
            (Primitive::Sprite, BlendMode::Alpha) => &self.m_pipelines.m_alpha,
            (Primitive::Sprite, BlendMode::Additive) => &self.m_pipelines.m_additive,
            (Primitive::Sprite, BlendMode::Silhouette) => &self.m_pipelines.m_silhouette,
        };
        pass.set_pipeline(pipeline);

        if previous == Some(primitive) {
            return;
        }

        let (vertices, indices): (&GeometryBuffer, &GeometryBuffer) = match primitive {
            Primitive::Sprite => (&self.m_vertices, &self.m_indices),
            Primitive::Shape => (&self.m_shapeVertices, &self.m_shapeIndices),
        };
        pass.set_vertex_buffer(0, vertices.m_buffer.slice(..));
        pass.set_index_buffer(indices.m_buffer.slice(..), wgpu::IndexFormat::Uint32);
    }
}

fn scissorRect(clip: Rect, width: u32, height: u32) -> Option<[u32; 4]> {
    let left: u32 = clip.x.max(0.0).floor() as u32;
    let top: u32 = clip.y.max(0.0).floor() as u32;
    let right: u32 = (clip.right().ceil().max(0.0) as u32).min(width);
    let bottom: u32 = (clip.bottom().ceil().max(0.0) as u32).min(height);
    if right <= left || bottom <= top {
        return None;
    }

    Some([left, top, right - left, bottom - top])
}

fn createOffscreenTexture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("offscreen target"),
        size: wgpu::Extent3d { width: width.max(1), height: height.max(1), depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: OFFSCREEN_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

fn readTexture(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    width: u32,
    height: u32,
) -> Result<PixelCanvas, RenderError> {
    let unpaddedRow: u32 = width * BYTES_PER_PIXEL;
    let paddedRow: u32 = unpaddedRow.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer: wgpu::Buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("capture readback"),
        size: u64::from(paddedRow) * u64::from(height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder: wgpu::CommandEncoder =
        device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("capture encoder") });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(paddedRow),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
    queue.submit(std::iter::once(encoder.finish()));

    let slice: wgpu::BufferSlice<'_> = buffer.slice(..);
    let (sender, receiver): (mpsc::Sender<Result<(), wgpu::BufferAsyncError>>, mpsc::Receiver<_>) = mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        if sender.send(result).is_err() {
            tracing::error!("capture map receiver dropped");
        }
    });
    device
        .poll(wgpu::PollType::Wait { submission_index: None, timeout: None })
        .map_err(|error| RenderError::Capture(error.to_string()))?;
    receiver
        .recv()
        .map_err(|error| RenderError::Capture(error.to_string()))?
        .map_err(|error| RenderError::Capture(error.to_string()))?;
    let mut pixels: Vec<u8> = Vec::with_capacity((unpaddedRow * height) as usize);
    {
        let mapped: wgpu::BufferView =
            slice.get_mapped_range().map_err(|error| RenderError::Capture(error.to_string()))?;
        for row in mapped.chunks(paddedRow as usize) {
            pixels.extend_from_slice(&row[..unpaddedRow as usize]);
        }
    }
    buffer.unmap();
    PixelCanvas::fromRgba(width, height, &pixels)
}
