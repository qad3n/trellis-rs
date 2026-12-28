struct Frame {
    target_size: vec2<f32>,
    source_size: vec2<f32>,
    base_size: vec2<f32>,
    pixel: f32,
    tick: f32,
    params: array<vec4<f32>, 4>,
};

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var base: texture_2d<f32>;
@group(0) @binding(3) var blend_sampler: sampler;

struct Varying {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> Varying {
    let uv: vec2<f32> = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var output: Varying;
    output.position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    output.uv = uv;
    return output;
}

fn param(index: u32) -> f32 {
    return frame.params[index / 4u][index % 4u];
}

// explicit lod so shaders can sample inside branches and loops
fn read_source(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(source, blend_sampler, uv, 0.0);
}

fn read_base(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(base, blend_sampler, uv, 0.0);
}

fn luma(color: vec3<f32>) -> f32 {
    return dot(color, vec3<f32>(0.299, 0.587, 0.114));
}

