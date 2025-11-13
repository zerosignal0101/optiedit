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

// Base line vertex
struct VertexInput {
    @location(0) line_t: f32, // Parameter along line (0.0 to 1.0)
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
    line_vertex: VertexInput,
    @builtin(instance_index) instance_idx: u32
) -> VertexOutput {
    let instance = connection_instances[instance_idx];

    // Interpolate position along line
    let world_pos = mix(instance.start_pos, instance.end_pos, line_vertex.line_t);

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
}

@fragment
fn fs_connection(input: VertexOutput) -> @location(0) vec4<f32> {
    var color = input.color;

    // State-based effects
    if (input.state == 1u) {
        // Selected - make brighter and add slight pulse
        let pulse = sin(uniforms.time * 3.0) * 0.1 + 1.0;
        color = color * 1.3 * pulse;
    }

    // Fiber connections have special rendering
    if (input.connection_type == 1u) {
        // Add subtle animation for fiber connections
        let anim = sin(uniforms.time * 2.0 + length(input.world_position) * 0.01) * 0.05 + 1.0;
        color.g = min(color.g * anim, 1.0);
    }

    return color;
}