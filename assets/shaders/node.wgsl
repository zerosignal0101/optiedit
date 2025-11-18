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

// Calculate position along rectangle perimeter (0.0 to 1.0) for dashed animation
// Starts from top-left corner and goes clockwise: top edge -> right edge -> bottom edge -> left edge
fn calculate_rectangular_perimeter_progress(pos: vec2<f32>, half_size: vec2<f32>) -> f32 {
    let perimeter = 2.0 * (half_size.x + half_size.y) * 2.0; // Total perimeter length
    let top_length = half_size.x * 2.0;
    let right_length = half_size.y * 2.0;
    let bottom_length = half_size.x * 2.0;

    // Normalize position to rectangle coordinates from center
    let normalized_x = (pos.x + half_size.x) / (half_size.x * 2.0); // 0.0 (left) to 1.0 (right)
    let normalized_y = (pos.y + half_size.y) / (half_size.y * 2.0); // 0.0 (top) to 1.0 (bottom)

    // Determine which edge we're on and calculate progress
    if (pos.y >= 0.0 && pos.x <= 0.0) {
        // Top edge: from top-left to top-right
        return normalized_x * 0.25;
    } else if (pos.x >= 0.0 && pos.y <= 0.0) {
        // Right edge: from top-right to bottom-right
        return 0.25 + normalized_y * 0.25;
    } else if (pos.y <= 0.0 && pos.x >= 0.0) {
        // Bottom edge: from bottom-right to bottom-left (moving left)
        return 0.5 + (1.0 - normalized_x) * 0.25;
    } else {
        // Left edge: from bottom-left to top-left (moving up)
        return 0.75 + (1.0 - normalized_y) * 0.25;
    }
}

// Vertex attributes for node instances
struct NodeInstance {
    position: vec2<f32>,
    size: vec2<f32>,
    color: vec4<f32>,
    node_type: u32,
    state: u32,
    border_width: f32,
    z_index: u32,
};

@group(1) @binding(0) var<storage, read> node_instances: array<NodeInstance>;

// Base mesh vertex
struct VertexInput {
    @location(0) mesh_pos: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_position: vec4<f32>,
    @location(0) world_position: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) node_type: u32,
    @location(3) @interpolate(flat) state: u32,
    @location(4) border_width: f32,
    @location(5) size: vec2<f32>,
    @location(6) node_center: vec2<f32>,
};

@vertex
fn vs_node(
    mesh_vertex: VertexInput,
    @builtin(instance_index) instance_idx: u32
) -> VertexOutput {
    let instance = node_instances[instance_idx];

    // Transform mesh vertex to world position
    let world_pos = mesh_vertex.mesh_pos * instance.size + instance.position;

    // Apply view-projection transform
    let view_pos = uniforms.view_matrix * vec4<f32>(world_pos, 0.0, 1.0);
    let clip_pos = uniforms.projection_matrix * view_pos;

    var output: VertexOutput;
    output.clip_position = clip_pos;
    output.world_position = world_pos;
    output.color = instance.color;
    output.node_type = instance.node_type;
    output.state = instance.state;
    output.border_width = instance.border_width;
    output.size = instance.size;
    output.node_center = instance.position;

    return output;
}

@fragment
fn fs_node(input: VertexOutput) -> @location(0) vec4<f32> {
    // Calculate distance from node center for circular nodes
    let center_dist = length(input.world_position - input.node_center);

    // Node type handling
    var is_circle = false;
    if (input.node_type == 0u || input.node_type == 1u || input.node_type == 5u) {
        // Transceiver, Roadm, Fused are circles
        is_circle = true;
    }

    var color = input.color;

    if (is_circle) {
        // Circular shape
        let radius = input.size.x * 0.5;
        let dist_from_center = length(input.world_position - input.node_center);

        if (dist_from_center > radius) {
            discard;
        }

        // Add border for circles
        if (input.border_width > 0.0 && dist_from_center > radius - input.border_width) {
            // Darken border
            color = color * 0.8;
        }
    } else {
        // Rectangular shape (Edfa, Fiber)
        let half_size = input.size * 0.5;
        let rect_pos = abs(input.world_position - input.node_center);

        if (rect_pos.x > half_size.x || rect_pos.y > half_size.y) {
            discard;
        }

        // Add border for rectangles
        if (input.border_width > 0.0 && (
            rect_pos.x > half_size.x - input.border_width ||
            rect_pos.y > half_size.y - input.border_width
        )) {
            // Darken border
            color = color * 0.8;
        }
    }

    // Hover effect - slight brightness increase
    if (input.state == 1u) {
        color = color * 1.2;
    }

    // Selected effect - dashed outline for both circles and rectangles
    if (input.state == 2u) {
        let time = uniforms.time;
        let border_width = 4.0;

        if (is_circle) {
            let radius = input.size.x * 0.5;
            let dist_from_center = length(input.world_position - input.node_center);

            if (dist_from_center > radius - border_width && dist_from_center < radius) {
                // Create a glowing white border with pulse effect
                let pulse = 0.8 + 0.2 * sin(time * 3.0); // Gentle pulse effect
                let glow_intensity = pulse;

                color = vec4<f32>(
                    color.r * 0.3 + glow_intensity * 0.7,  // Mix original color with white glow
                    color.g * 0.3 + glow_intensity * 0.7,
                    color.b * 0.3 + glow_intensity * 0.7,
                    1.0
                );
            }
        } else {
            // Rectangular selected state - solid glowing border
            let half_size = input.size * 0.5;
            let rect_pos = input.world_position - input.node_center;
            let abs_rect_pos = abs(rect_pos);

            // Check if we're on the border area
            let is_on_border = (abs_rect_pos.x > half_size.x - border_width && abs_rect_pos.x <= half_size.x) ||
                              (abs_rect_pos.y > half_size.y - border_width && abs_rect_pos.y <= half_size.y);

            if (is_on_border) {
                // Create a glowing white border with pulse effect
                let pulse = 0.8 + 0.2 * sin(time * 3.0); // Gentle pulse effect
                let glow_intensity = pulse;

                color = vec4<f32>(
                    color.r * 0.3 + glow_intensity * 0.7,  // Mix original color with white glow
                    color.g * 0.3 + glow_intensity * 0.7,
                    color.b * 0.3 + glow_intensity * 0.7,
                    1.0
                );
            }
        }
    }

    // 根据标志，将线性颜色转换为 sRGB 颜色
    if uniforms.needs_srgb_output_conversion == 1u {
        color.r = linear_to_srgb(color.r);
        color.g = linear_to_srgb(color.g);
        color.b = linear_to_srgb(color.b);
    }

    return color;
}