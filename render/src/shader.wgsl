struct Globals {
    screen_size: vec2<f32>,
    padding: vec2<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var sprite_texture: texture_2d<f32>;
@group(1) @binding(1) var sprite_sampler: sampler;

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    let ndc: vec2<f32> = vec2<f32>(
        input.position.x / globals.screen_size.x * 2.0 - 1.0,
        1.0 - input.position.y / globals.screen_size.y * 2.0,
    );
    output.clip_position = vec4<f32>(ndc, 0.0, 1.0);
    output.uv = input.uv;
    output.color = input.color;
    return output;
}

@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    return textureSample(sprite_texture, sprite_sampler, input.uv) * input.color;
}

// fills the sprite shape with the tint colour for flat afterimages
@fragment
fn fs_fill(input: VertexOutput) -> @location(0) vec4<f32> {
    let texel: vec4<f32> = textureSample(sprite_texture, sprite_sampler, input.uv);
    return vec4<f32>(input.color.rgb, texel.a * input.color.a);
}
