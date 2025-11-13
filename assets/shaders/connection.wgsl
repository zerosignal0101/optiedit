struct Uniforms {
    projection_matrix: mat4x4<f32>,
    view_matrix: mat4x4<f32>,
    screen_size: vec2<f32>,
    time: f32,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;

// Vertex attributes for connection instances
struct ConnectionInstance {
    start_pos: vec2<f32>,
    end_pos: vec2<f32>,
    color: vec4<f32>,
    width: f32,
    state: u32,
    connection_type: u32,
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
    @location(3) state: u32,
    @location(4) start_pos: vec2<f32>,
    @location(5) end_pos: vec2<f32>,
    @location(6) connection_type: u32,
};

@vertex
fn vs_connection(
    quad_vertex: VertexInput,
    @builtin(instance_index) instance_idx: u32
) -> VertexOutput {
    let instance = connection_instances[instance_idx];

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

    // Simple fragment shader since wide lines are now handled by quad geometry
    // in the vertex shader. No complex distance calculations needed here.

    // Add simple time-based animation like other shaders
    if (input.connection_type == 1u) {
        // Animate physical connections (Fiber-Edfa type)
        let anim = sin(uniforms.time * 2.0 + length(input.world_position) * 0.01) * 0.1 + 1.0;
        color.r *= anim;
        color.g *= anim;
        color.b *= anim;
    } else if (input.connection_type == 2u) {
        // Different animation for logical connections
        let pulse = sin(uniforms.time * 3.0) * 0.05 + 1.0;
        color.r *= pulse;
        color.g *= pulse * 0.8; // Slightly different color
        color.b *= pulse;
    }

    // State-based effects
    if (input.state == 1u) {
        color = color * 1.3; // Brighten selected connections
    }

    return color;
}