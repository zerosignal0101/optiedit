// Arrow rendering shader for independent arrow triangle rendering
// This shader renders arrows as separate triangles to avoid clipping issues

struct Uniforms {
    projection_matrix: mat4x4<f32>,
    view_matrix: mat4x4<f32>,
    screen_size: vec2<f32>,
    time: f32,
    needs_srgb_output_conversion: u32,
};

@group(0) @binding(0) var<uniform> uniforms: Uniforms;

// Convert linear color to sRGB for proper display on non-sRGB surfaces
fn linear_to_srgb(c: f32) -> f32 {
    if c < 0.0031308 { // This value is 0.04045 / 12.92
        return c * 12.92;
    } else {
        return 1.055 * pow(c, 1.0 / 2.4) - 0.055;
    }
}

// Arrow vertex input structure
struct VertexInput {
    @location(0) position: vec2<f32>,      // Vertex position
    @location(1) color: vec4<f32>,         // Arrow color
    @location(2) arrow_data: vec2<f32>,    // [connection_id, arrow_type]
};

// Vertex output structure
struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) color: vec4<f32>,
    @location(1) @interpolate(flat) arrow_type: u32,
    @location(2) screen_position: vec2<f32>, // For anti-aliasing calculations
};

@vertex
fn vs_arrow(vertex: VertexInput) -> VertexOutput {
    // Apply view-projection transformation with positive Z offset to bring arrows in front
    let view_pos = uniforms.view_matrix * vec4<f32>(vertex.position, 0.5, 1.0);
    let clip_pos = uniforms.projection_matrix * view_pos;

    var output: VertexOutput;
    output.clip_position = clip_pos;
    output.color = vertex.color;
    output.arrow_type = u32(vertex.arrow_data.y); // arrow_type is the second component
    output.screen_position = vertex.position;

    return output;
}

@fragment
fn fs_arrow(input: VertexOutput) -> @location(0) vec4<f32> {
    var color = input.color;

    // Apply time-based animation for certain arrow types
    if (input.arrow_type == 2u) { // Bidirectional arrows
        let pulse_factor = 0.8 + 0.2 * sin(uniforms.time * 3.0);
        color = color * pulse_factor;
    }

    // Simplified anti-aliasing: use fixed factor for now
    // The old calculate_edge_distance was making arrows transparent based on distance from origin
    let anti_alias_factor = 1.0; // Disable anti-aliasing for debugging visibility
    color.a = color.a * anti_alias_factor;

    // Apply sRGB conversion if needed
    if uniforms.needs_srgb_output_conversion == 1u {
        color.r = linear_to_srgb(color.r);
        color.g = linear_to_srgb(color.g);
        color.b = linear_to_srgb(color.b);
    }

    return color;
}

// Calculate distance from point to triangle edges for anti-aliasing
fn calculate_edge_distance(point: vec2<f32>) -> f32 {
    // This is a simplified anti-aliasing calculation
    // In a real implementation, you might want to calculate the actual
    // distance to triangle edges based on the triangle geometry

    // For now, we'll use a simple distance-from-center approach
    let center = vec2<f32>(0.0, 0.0); // This would be the triangle center
    let distance_from_center = length(point - center);

    // Create a smooth falloff for anti-aliasing
    return 1.0 - smoothstep(0.0, 50.0, distance_from_center);
}

// Alternative implementation with explicit edge calculation
fn calculate_triangle_edge_distance(point: vec2<f32>, v1: vec2<f32>, v2: vec2<f32>, v3: vec2<f32>) -> f32 {
    // Calculate signed distances to each edge
    let d1 = edge_distance_point_to_line(point, v1, v2);
    let d2 = edge_distance_point_to_line(point, v2, v3);
    let d3 = edge_distance_point_to_line(point, v3, v1);

    // Return minimum distance (for anti-aliasing)
    return min(min(d1, d2), d3);
}

// Calculate signed distance from point to line segment
fn edge_distance_point_to_line(point: vec2<f32>, line_start: vec2<f32>, line_end: vec2<f32>) -> f32 {
    let line_vec = line_end - line_start;
    let line_len = length(line_vec);

    if (line_len < 0.001) {
        return length(point - line_start);
    }

    let line_dir = line_vec / line_len;
    let point_to_start = point - line_start;
    let projection = dot(point_to_start, line_dir);

    // Clamp projection to line segment
    let clamped_projection = clamp(projection, 0.0, line_len);
    let closest_point = line_start + line_dir * clamped_projection;

    return length(point - closest_point);
}