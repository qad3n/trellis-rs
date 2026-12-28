use crate::error::RenderError;
use crate::gpu::{textureEntry, uniformEntry};
use bytemuck::{Pod, Zeroable};
use trellis_core::POST_PARAM_LIMIT;

const PRELUDE: &str = include_str!("post.wgsl");
const CHAIN_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
const PARAM_ROWS: usize = 4;
const PARAMS_PER_ROW: usize = 4;
const TRIANGLE_VERTICES: u32 = 3;
const TICK_WRAP: u32 = 4096;

const _: () = assert!(PARAM_ROWS * PARAMS_PER_ROW == POST_PARAM_LIMIT);

#[derive(Clone, Copy, Debug)]
pub struct PostPass<'a> {
    pub m_label: &'a str,
    pub m_source: &'a str,
    pub m_scale: f32,
    pub m_keep: bool,
    pub m_params: &'a [f32],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct PassUniform {
    target_size: [f32; 2],
    source_size: [f32; 2],
    base_size: [f32; 2],
    pixel: f32,
    tick: f32,
    params: [[f32; PARAMS_PER_ROW]; PARAM_ROWS],
}

#[derive(Clone)]
struct ChainTexture {
    m_view: wgpu::TextureView,
    m_width: u32,
    m_height: u32,
}

impl ChainTexture {
    fn new(device: &wgpu::Device, label: &str, format: wgpu::TextureFormat, width: u32, height: u32) -> Self {
        let texture: wgpu::Texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        Self { m_view: texture.create_view(&wgpu::TextureViewDescriptor::default()), m_width: width, m_height: height }
    }

    fn size(&self) -> [f32; 2] { [self.m_width as f32, self.m_height as f32] }
}

struct PostStep {
    m_label: String,
    m_pipeline: wgpu::RenderPipeline,
    m_scale: f32,
    m_keep: bool,
    m_params: [[f32; PARAMS_PER_ROW]; PARAM_ROWS],
    m_uniform: wgpu::Buffer,
    m_bindings: Option<StepBindings>,
}

struct StepBindings {
    m_bindGroup: wgpu::BindGroup,
    m_target: Option<ChainTexture>,
    m_targetSize: [f32; 2],
    m_sourceSize: [f32; 2],
    m_baseSize: [f32; 2],
}

pub(crate) struct PostChain {
    m_layout: wgpu::BindGroupLayout,
    m_sampler: wgpu::Sampler,
    m_sceneFormat: wgpu::TextureFormat,
    m_scene: ChainTexture,
    m_steps: Vec<PostStep>,
    m_pixel: f32,
    m_ticks: u32,
}

fn packedParams(label: &str, values: &[f32]) -> Result<[[f32; PARAMS_PER_ROW]; PARAM_ROWS], RenderError> {
    if values.len() > POST_PARAM_LIMIT {
        return Err(RenderError::Shader(format!("{label}: {} params, limit {POST_PARAM_LIMIT}", values.len())));
    }

    let mut params: [[f32; PARAMS_PER_ROW]; PARAM_ROWS] = [[0.0; PARAMS_PER_ROW]; PARAM_ROWS];
    for (index, value) in values.iter().enumerate() {
        params[index / PARAMS_PER_ROW][index % PARAMS_PER_ROW] = *value;
    }
    Ok(params)
}

fn createLayout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("post layout"),
        entries: &[
            uniformEntry(0, wgpu::ShaderStages::FRAGMENT),
            textureEntry(1),
            textureEntry(2),
            wgpu::BindGroupLayoutEntry {
                binding: 3,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}

fn createPipeline(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    pass: &PostPass<'_>,
    format: wgpu::TextureFormat,
) -> Result<wgpu::RenderPipeline, RenderError> {
    let scope: wgpu::ErrorScopeGuard = device.push_error_scope(wgpu::ErrorFilter::Validation);
    let module: wgpu::ShaderModule = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(pass.m_label),
        source: wgpu::ShaderSource::Wgsl(format!("{PRELUDE}{}", pass.m_source).into()),
    });
    let pipelineLayout: wgpu::PipelineLayout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("post pipeline layout"),
        bind_group_layouts: &[Some(layout)],
        immediate_size: 0,
    });
    let pipeline: wgpu::RenderPipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(pass.m_label),
        layout: Some(&pipelineLayout),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL })],
        }),
        multiview_mask: None,
        cache: None,
    });
    match pollster::block_on(scope.pop()) {
        Some(wgpu::Error::Validation { description, .. }) => {
            Err(RenderError::Shader(format!("{}: {description}", pass.m_label)))
        }

        Some(error) => Err(RenderError::Shader(format!("{}: {error}", pass.m_label))),
        None => Ok(pipeline),
    }
}

impl PostChain {
    pub(crate) fn new(
        device: &wgpu::Device,
        sceneFormat: wgpu::TextureFormat,
        passes: &[PostPass<'_>],
        width: u32,
        height: u32,
    ) -> Result<Self, RenderError> {
        let layout: wgpu::BindGroupLayout = createLayout(device);
        let sampler: wgpu::Sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("post sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let mut steps: Vec<PostStep> = Vec::with_capacity(passes.len());
        for (index, pass) in passes.iter().enumerate() {
            let format: wgpu::TextureFormat = if index + 1 == passes.len() {
                sceneFormat
            } else {
                CHAIN_FORMAT
            };
            steps.push(PostStep {
                m_label: pass.m_label.to_string(),
                m_pipeline: createPipeline(device, &layout, pass, format)?,
                m_scale: pass.m_scale,
                m_keep: pass.m_keep,
                m_params: packedParams(pass.m_label, pass.m_params)?,
                m_uniform: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("post uniform"),
                    size: std::mem::size_of::<PassUniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                m_bindings: None,
            });
        }
        let mut chain: Self = Self {
            m_layout: layout,
            m_sampler: sampler,
            m_sceneFormat: sceneFormat,
            m_scene: ChainTexture::new(device, "post scene", sceneFormat, width, height),
            m_steps: steps,
            m_pixel: 1.0,
            m_ticks: 0,
        };
        chain.bind(device, width, height);
        Ok(chain)
    }

    pub(crate) fn resize(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        self.m_scene = ChainTexture::new(device, "post scene", self.m_sceneFormat, width, height);

        self.bind(device, width, height);
    }

    fn bind(&mut self, device: &wgpu::Device, width: u32, height: u32) {
        let mut source: ChainTexture = self.m_scene.clone();
        let mut base: ChainTexture = self.m_scene.clone();
        let last: usize = self.m_steps.len() - 1;
        for (index, step) in self.m_steps.iter_mut().enumerate() {
            let target: Option<ChainTexture> = (index != last).then(|| {
                let scaled = |side: u32| ((side as f32 * step.m_scale).ceil() as u32).max(1);
                ChainTexture::new(device, &step.m_label, CHAIN_FORMAT, scaled(width), scaled(height))
            });
            let bindGroup: wgpu::BindGroup = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("post bind group"),
                layout: &self.m_layout,
                entries: &[
                    wgpu::BindGroupEntry { binding: 0, resource: step.m_uniform.as_entire_binding() },
                    wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&source.m_view) },
                    wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&base.m_view) },
                    wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::Sampler(&self.m_sampler) },
                ],
            });
            step.m_bindings = Some(StepBindings {
                m_bindGroup: bindGroup,
                m_targetSize: target.as_ref().map_or([width as f32, height as f32], ChainTexture::size),
                m_sourceSize: source.size(),
                m_baseSize: base.size(),
                m_target: target.clone(),
            });
            if let Some(output) = target {
                if step.m_keep {
                    base = output.clone();
                }
                source = output;
            }
        }
    }

    pub(crate) fn setPixel(&mut self, pixel: f32) { self.m_pixel = pixel; }

    pub(crate) fn sceneView(&self) -> &wgpu::TextureView { &self.m_scene.m_view }

    pub(crate) fn run(&mut self, queue: &wgpu::Queue, encoder: &mut wgpu::CommandEncoder, output: &wgpu::TextureView) {
        self.m_ticks = (self.m_ticks + 1) % TICK_WRAP;
        for step in &self.m_steps {
            let Some(bindings) = &step.m_bindings else {
                tracing::error!(pass = %step.m_label, "post pass has no bindings");
                continue;
            };

            let uniform: PassUniform = PassUniform {
                target_size: bindings.m_targetSize,
                source_size: bindings.m_sourceSize,
                base_size: bindings.m_baseSize,
                pixel: self.m_pixel,
                tick: self.m_ticks as f32,
                params: step.m_params,
            };
            queue.write_buffer(&step.m_uniform, 0, bytemuck::bytes_of(&uniform));

            let view: &wgpu::TextureView = bindings.m_target.as_ref().map_or(output, |target| &target.m_view);
            let mut pass: wgpu::RenderPass<'_> = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(&step.m_label),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&step.m_pipeline);
            pass.set_bind_group(0, &bindings.m_bindGroup, &[]);
            pass.draw(0..TRIANGLE_VERTICES, 0..1);
        }
    }
}
