struct Uniforms {
    projection_matrix: mat4x4<f32>,
    view_matrix: mat4x4<f32>,
    screen_size: vec2<f32>,
    time: f32,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) grid_type: u32,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) grid_type: u32,
    @location(2) world_position: vec2<f32>,
};

@vertex
fn vs_grid(vertex: VertexInput) -> VertexOutput {
    let world_pos = vertex.position;

    // Apply view-projection transform
    let view_pos = uniforms.view_matrix * vec4<f32>(world_pos, 0.0, 1.0);
    let clip_pos = uniforms.projection_matrix * view_pos;

    var output: VertexOutput;
    output.clip_position = clip_pos;
    output.color = vertex.color;
    output.grid_type = vertex.grid_type;
    output.world_position = world_pos;

    return output;
}

@fragment
fn fs_grid(input: VertexOutput) -> @location(0) vec4<f32> {
    return input.color;
}