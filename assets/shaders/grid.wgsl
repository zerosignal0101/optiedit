struct Uniforms {
    projection_matrix: mat4x4<f32>,
    view_matrix: mat4x4<f32>,
    screen_size: vec2<f32>,
    time: f32,
    needs_srgb_output_conversion: u32,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;

// 转换线性颜色到 sRGB 颜色（用于在非 sRGB 表面上正确显示）
fn linear_to_srgb(c: f32) -> f32 {
    if c < 0.0031308 { // This value is 0.04045 / 12.92
        return c * 12.92;
    } else {
        return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
    }
}

struct VertexInput {
    @location(0) position: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) grid_type: u32,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) @interpolate(flat) grid_type: u32,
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
    var color = input.color;

    // 根据标志，将线性颜色转换为 sRGB 颜色
    if uniforms.needs_srgb_output_conversion == 1u {
        color.r = linear_to_srgb(color.r);
        color.g = linear_to_srgb(color.g);
        color.b = linear_to_srgb(color.b);
    }

    return color;
}