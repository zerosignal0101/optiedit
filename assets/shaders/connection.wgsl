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

// Vertex attributes for connection instances
struct ConnectionInstance {
    start_pos: vec2<f32>,           // 8 bytes, offset 0
    end_pos: vec2<f32>,             // 8 bytes, offset 8
    color: vec4<f32>,               // 16 bytes, offset 16
    width: f32,                     // 4 bytes, offset 32
    state: u32,                     // 4 bytes, offset 36
    connection_type: u32,           // 4 bytes, offset 40
};

@group(1) @binding(0) var<storage, read> connection_instances: array<ConnectionInstance>;

// Base quad vertex for wide line rendering
struct VertexInput {
    @location(0) quad_coords: vec2<f32>, // (position_along_line, position_perpendicular)
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) width: f32,
    @location(3) @interpolate(flat) state: u32,
    @location(4) start_pos: vec2<f32>,
    @location(5) end_pos: vec2<f32>,
    @location(6) @interpolate(flat) connection_type: u32,
};

@vertex
fn vs_connection(
    quad_vertex: VertexInput,
    @builtin(instance_index) instance_idx: u32
) -> VertexOutput {
    let instance = connection_instances[instance_idx];
    return process_connection(quad_vertex, instance);
}

fn process_connection(quad_vertex: VertexInput, instance: ConnectionInstance) -> VertexOutput {
    // Calculate line direction and length
    let line_vec = instance.end_pos - instance.start_pos;
    let line_len = length(line_vec);

    if (line_len > 0.001) {
        // Normalize line direction and calculate perpendicular
        let line_dir = line_vec / line_len;
        let perp_dir = vec2<f32>(-line_dir.y, line_dir.x); // Perpendicular to line direction

        // Position along the line (0.0 = start, 1.0 = end)
        let pos_along_line = quad_vertex.quad_coords.x;
        let base_pos = mix(instance.start_pos, instance.end_pos, pos_along_line);

        // Perpendicular offset for width (quad_coords.y is -0.5 to 0.5)
        let perp_offset = perp_dir * instance.width * quad_vertex.quad_coords.y;

        let world_pos = base_pos + perp_offset;

        // Apply view-projection transform
        let view_pos = uniforms.view_matrix * vec4<f32>(world_pos, 0.0, 1.0);
        let clip_pos = uniforms.projection_matrix * view_pos;

        var output: VertexOutput;
        output.clip_position = clip_pos;
        output.world_position = world_pos;
        output.color = instance.color;
        output.width = instance.width;
        output.state = instance.state;
        output.start_pos = instance.start_pos;
        output.end_pos = instance.end_pos;
        output.connection_type = instance.connection_type;

        return output;
    } else {
        // Degenerate case: start and end are the same point
        // Render as a circle/point
        let world_pos = instance.start_pos;
        let view_pos = uniforms.view_matrix * vec4<f32>(world_pos, 0.0, 1.0);
        let clip_pos = uniforms.projection_matrix * view_pos;

        var output: VertexOutput;
        output.clip_position = clip_pos;
        output.world_position = world_pos;
        output.color = instance.color;
        output.width = instance.width;
        output.state = instance.state;
        output.start_pos = instance.start_pos;
        output.end_pos = instance.end_pos;
        output.connection_type = instance.connection_type;

        return output;
    }
}

@fragment
fn fs_connection(input: VertexOutput) -> @location(0) vec4<f32> {
    var color = input.color;

    // State-based effects
    if (input.state == 1u) {
        // Enhanced selection appearance:
        // 1. Increase brightness significantly
        // 2. Make color more vibrant by shifting towards white
        // 3. Add a subtle glow effect by increasing alpha slightly
        color = color * 1.8; // Significantly brighten selected connections

        // Mix with white for vibrancy (assign components individually)
        let mixed_rgb = mix(vec3<f32>(color.r, color.g, color.b), vec3<f32>(1.0, 1.0, 1.0), 0.3);
        color.r = mixed_rgb.r;
        color.g = mixed_rgb.g;
        color.b = mixed_rgb.b;
    }

    // 根据标志，将线性颜色转换为 sRGB 颜色
    if uniforms.needs_srgb_output_conversion == 1u {
        color.r = linear_to_srgb(color.r);
        color.g = linear_to_srgb(color.g);
        color.b = linear_to_srgb(color.b);
    }

    return color;
}