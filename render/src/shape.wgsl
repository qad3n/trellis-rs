struct Globals {
    screen_size: vec2<f32>,
    padding: vec2<f32>,
};

@group(0) @binding(0) var<uniform> globals: Globals;

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) local_pos: vec2<f32>,
    @location(2) half_size: vec2<f32>,
    @location(3) params: vec2<f32>,
    @location(4) color: vec4<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) local_pos: vec2<f32>,
    @location(1) half_size: vec2<f32>,
    @location(2) params: vec2<f32>,
    @location(3) color: vec4<f32>,
};

@vertex
fn vs_main(input: VertexInput) -> VertexOutput {
    var output: VertexOutput;
    let ndc: vec2<f32> = vec2<f32>(
        input.position.x / globals.screen_size.x * 2.0 - 1.0,
        1.0 - input.position.y / globals.screen_size.y * 2.0,
    );
    output.clip_position = vec4<f32>(ndc, 0.0, 1.0);
    output.local_pos = input.local_pos;
    output.half_size = input.half_size;
    output.params = input.params;
    output.color = input.color;
    return output;
}

fn rounded_box(point: vec2<f32>, half_size: vec2<f32>, radius: f32) -> f32 {
    let q: vec2<f32> = abs(point) - half_size + vec2<f32>(radius);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - radius;
}

// params is corner radius then border width and a border of zero fills the shape
@fragment
fn fs_main(input: VertexOutput) -> @location(0) vec4<f32> {
    let fill: f32 = rounded_box(input.local_pos, input.half_size, input.params.x);
    let border: f32 = input.params.y;
    let ring: f32 = abs(fill + border * 0.5) - border * 0.5;
    let distance: f32 = select(fill, ring, border > 0.0);
    let feather: f32 = max(length(vec2<f32>(dpdx(distance), dpdy(distance))), 0.0001);
    let coverage: f32 = clamp(0.5 - distance / feather, 0.0, 1.0);
    return vec4<f32>(input.color.rgb, input.color.a * coverage);
}
