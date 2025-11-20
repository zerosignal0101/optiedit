// Node edge intersection calculations for arrow positioning
// This module provides algorithms to calculate where connection lines intersect with node boundaries

use crate::config::{NodeType, ColorTheme, ConnectionType, get_arrow_config};
use crate::scene::element::ElementData;

/// Arrow positioning information
#[derive(Debug, Clone)]
pub struct ArrowPosition {
    pub tip_position: (f32, f32),     // Where arrow tip should be placed (on node edge)
    pub base_position: (f32, f32),    // Where arrow base should be placed (away from node)
    pub direction: (f32, f32),        // Normalized direction vector
}

/// Calculate arrow positions for a connection between two nodes
pub fn calculate_arrow_positions(
    from_element: &ElementData,
    to_element: &ElementData,
    connection_type: ConnectionType,
) -> Vec<ArrowPosition> {
    let mut positions = Vec::new();

    match connection_type {
        ConnectionType::Directed => {
            // Only one arrow at the end
            if let Some(pos) = calculate_single_arrow(from_element, to_element) {
                positions.push(pos);
            }
        }
        ConnectionType::Bidirectional => {
            // Two arrows: one pointing to each node, along the connection line
            // Arrow 1: points to start node (from end to start)
            if let Some(arrow_to_start) = calculate_arrow_towards_node(to_element, from_element) {
                positions.push(arrow_to_start);
            }
            // Arrow 2: points to end node (from start to end)
            if let Some(arrow_to_end) = calculate_arrow_towards_node(from_element, to_element) {
                positions.push(arrow_to_end);
            }
        }
        ConnectionType::Undirected => {
            // No arrows for undirected connections
        }
    }

    positions
}

/// Calculate a single arrow position from start_node to end_node
fn calculate_single_arrow(
    start_node: &ElementData,
    end_node: &ElementData,
) -> Option<ArrowPosition> {
    let start_pos = (start_node.metadata.location.x, start_node.metadata.location.y);
    let end_pos = (end_node.metadata.location.x, end_node.metadata.location.y);

    // Get node types and sizes
    let start_node_type = ColorTheme::node_type_from_string(&start_node.node_type);
    let end_node_type = ColorTheme::node_type_from_string(&end_node.node_type);

    let (start_width, start_height) = ColorTheme::get_node_size(start_node_type);
    let (end_width, end_height) = ColorTheme::get_node_size(end_node_type);

    // Calculate intersection points with node boundaries
    let start_intersection = calculate_node_boundary_intersection(
        end_pos, start_pos,
        start_node_type, start_width, start_height
    );

    let end_intersection = calculate_node_boundary_intersection(
        start_pos, end_pos,
        end_node_type, end_width, end_height
    );

    if let (Some(start_edge), Some(end_edge)) = (start_intersection, end_intersection) {
        // Arrow always points FROM start TO end (tip on end node edge)
        let tip_pos = end_edge;
        let base_pos = calculate_arrow_base_position(end_edge, start_edge);
        let direction = normalize_direction(tip_pos, base_pos);

        Some(ArrowPosition {
            tip_position: tip_pos,
            base_position: base_pos,
            direction: direction,
        })
    } else {
        None
    }
}

/// Calculate an arrow that points towards a node from outside (for bidirectional connections)
fn calculate_arrow_towards_node(
    source_node: &ElementData,
    target_node: &ElementData,
) -> Option<ArrowPosition> {
    let source_pos = (source_node.metadata.location.x, source_node.metadata.location.y);
    let target_pos = (target_node.metadata.location.x, target_node.metadata.location.y);

    // Get node types and sizes
    let target_node_type = ColorTheme::node_type_from_string(&target_node.node_type);
    let (target_width, target_height) = ColorTheme::get_node_size(target_node_type);

    // For bidirectional arrows, we want a short arrow near the target node
    // Calculate a point close to the target node but not inside it
    let source_to_target = (
        target_pos.0 - source_pos.0,
        target_pos.1 - source_pos.1,
    );
    let distance_to_target = (source_to_target.0 * source_to_target.0 + source_to_target.1 * source_to_target.1).sqrt();

    // Normalize the direction and create a point some distance away from target node edge
    let normalized_direction = if distance_to_target > 0.0 {
        (source_to_target.0 / distance_to_target, source_to_target.1 / distance_to_target)
    } else {
        (0.0, 0.0)
    };

    // Calculate arrow base position: ensure it's outside the node
    // Use configuration-based offset for consistent arrow positioning
    let node_radius = target_width.max(target_height) * 0.5;
    let arrow_config = get_arrow_config();
    let arrow_base_offset = node_radius + arrow_config.bidirectional_offset;
    let arrow_base_point = (
        target_pos.0 - normalized_direction.0 * arrow_base_offset,
        target_pos.1 - normalized_direction.1 * arrow_base_offset,
    );

    // Calculate intersection point on target node edge
    let target_intersection = calculate_node_boundary_intersection(
        arrow_base_point, target_pos,
        target_node_type, target_width, target_height
    );

    if let Some(edge_point) = target_intersection {
        // Arrow points FROM outside TO target node edge
        // Tip should be on the node edge, base should be a configured distance away from tip
        let tip_pos = edge_point;
        let arrow_config = get_arrow_config();
        let arrow_length = arrow_config.bidirectional_length;
        let direction_away_from_node: (f32, f32) = normalize_direction(tip_pos, arrow_base_point);
        let base_pos = (
            tip_pos.0 + direction_away_from_node.0 * arrow_length,
            tip_pos.1 + direction_away_from_node.1 * arrow_length,
        );
        let towards_node = normalize_direction(base_pos, tip_pos);

        Some(ArrowPosition {
            tip_position: tip_pos,
            base_position: base_pos,
            direction: towards_node,
        })
    } else {
        None
    }
}

/// Calculate where a line from external point to node center intersects with the node boundary
fn calculate_node_boundary_intersection(
    external_point: (f32, f32),
    node_center: (f32, f32),
    node_type: NodeType,
    node_width: f32,
    node_height: f32,
) -> Option<(f32, f32)> {
    match node_type {
        NodeType::Transceiver | NodeType::Roadm | NodeType::Fused => {
            // Transceiver, Roadm, Fused are rendered as circles (matches shader logic)
            calculate_circle_intersection(external_point, node_center, node_width.min(node_height) * 0.5)
        }
        NodeType::Edfa | NodeType::Fiber | NodeType::RamanFiber => {
            // EDFAs, Fiber, RamanFiber are rendered as rectangles (matches shader logic)
            calculate_rectangle_intersection(external_point, node_center, node_width, node_height)
        }
    }
}

/// Calculate intersection with rectangular node boundary
fn calculate_rectangle_intersection(
    external_point: (f32, f32),
    center: (f32, f32),
    width: f32,
    height: f32,
) -> Option<(f32, f32)> {
    let dx = center.0 - external_point.0;  // Changed direction: from external to center
    let dy = center.1 - external_point.1;

    let half_width = width * 0.5;
    let half_height = height * 0.5;

    // Handle degenerate cases where point is at center
    if dx.abs() < 0.001 && dy.abs() < 0.001 {
        return Some(center);
    }

    // Calculate intersection with rectangle edges
    let mut t_min = f32::INFINITY;
    let mut intersection_point = center;
    let mut found_intersection = false;

    // Check intersection with each edge
    if dx.abs() > 0.001 {
        // Left edge (x = center.x - half_width)
        let t_left = (center.0 - half_width - external_point.0) / dx;
        let y_left = external_point.1 + t_left * dy;
        if t_left >= 0.0 && t_left < t_min && y_left >= center.1 - half_height && y_left <= center.1 + half_height {
            t_min = t_left;
            intersection_point = (center.0 - half_width, y_left);
            found_intersection = true;
        }

        // Right edge (x = center.x + half_width)
        let t_right = (center.0 + half_width - external_point.0) / dx;
        let y_right = external_point.1 + t_right * dy;
        if t_right >= 0.0 && t_right < t_min && y_right >= center.1 - half_height && y_right <= center.1 + half_height {
            t_min = t_right;
            intersection_point = (center.0 + half_width, y_right);
            found_intersection = true;
        }
    }

    if dy.abs() > 0.001 {
        // Bottom edge (y = center.y - half_height)
        let t_bottom = (center.1 - half_height - external_point.1) / dy;
        let x_bottom = external_point.0 + t_bottom * dx;
        if t_bottom >= 0.0 && t_bottom < t_min && x_bottom >= center.0 - half_width && x_bottom <= center.0 + half_width {
            t_min = t_bottom;
            intersection_point = (x_bottom, center.1 - half_height);
            found_intersection = true;
        }

        // Top edge (y = center.y + half_height)
        let t_top = (center.1 + half_height - external_point.1) / dy;
        let x_top = external_point.0 + t_top * dx;
        if t_top >= 0.0 && t_top < t_min && x_top >= center.0 - half_width && x_top <= center.0 + half_width {
            t_min = t_top;
            intersection_point = (x_top, center.1 + half_height);
            found_intersection = true;
        }
    }

    if found_intersection {
        Some(intersection_point)
    } else {
        None
    }
}

/// Calculate intersection with circular node boundary
fn calculate_circle_intersection(
    external_point: (f32, f32),
    center: (f32, f32),
    radius: f32,
) -> Option<(f32, f32)> {
    let dx = external_point.0 - center.0;
    let dy = external_point.1 - center.1;

    let distance_squared = dx * dx + dy * dy;

    if distance_squared < 0.001 {
        return Some(center);
    }

    let distance = distance_squared.sqrt();

    // Calculate intersection point along the line from external point to center
    // We want the point where the line from external_point to center hits the circle edge
    let t = (distance - radius) / distance;

    if t >= 0.0 && t <= 1.0 {
        let intersection_x = external_point.0 + t * (center.0 - external_point.0);
        let intersection_y = external_point.1 + t * (center.1 - external_point.1);
        Some((intersection_x, intersection_y))
    } else {
        Some(center)
    }
}

/// Calculate arrow base position (slightly away from node edge)
fn calculate_arrow_base_position(
    tip_position: (f32, f32),
    opposite_position: (f32, f32),
) -> (f32, f32) {
    let direction = normalize_direction(tip_position, opposite_position);
    let arrow_config = get_arrow_config();
    let arrow_offset = arrow_config.unidirectional_offset; // Distance from tip to base

    (
        tip_position.0 + direction.0 * arrow_offset,
        tip_position.1 + direction.1 * arrow_offset,
    )
}

/// Normalize direction vector
fn normalize_direction(
    from: (f32, f32),
    to: (f32, f32),
) -> (f32, f32) {
    let dx = to.0 - from.0;
    let dy = to.1 - from.1;

    let length = (dx * dx + dy * dy).sqrt();

    if length > 0.001 {
        (dx / length, dy / length)
    } else {
        (0.0, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_direction() {
        let result = normalize_direction((0.0, 0.0), (1.0, 0.0));
        assert!((result.0 - 1.0).abs() < 0.001);
        assert!((result.1 - 0.0).abs() < 0.001);

        let result = normalize_direction((0.0, 0.0), (0.0, 1.0));
        assert!((result.0 - 0.0).abs() < 0.001);
        assert!((result.1 - 1.0).abs() < 0.001);
    }

    #[test]
    fn test_circle_intersection() {
        let external = (10.0, 0.0);
        let center = (0.0, 0.0);
        let radius = 5.0;

        let intersection = calculate_circle_intersection(external, center, radius);
        assert!(intersection.is_some());

        let (x, y) = intersection.unwrap();
        assert!((x - 5.0).abs() < 0.001);
        assert!((y - 0.0).abs() < 0.001);
    }

    #[test]
    fn test_rectangle_intersection() {
        let external = (10.0, 0.0);
        let center = (0.0, 0.0);
        let width = 8.0;
        let height = 6.0;

        let intersection = calculate_rectangle_intersection(external, center, width, height);
        assert!(intersection.is_some());

        let (x, y) = intersection.unwrap();
        assert!((x - 4.0).abs() < 0.001); // half_width = 4.0
        assert!((y - 0.0).abs() < 0.001);
    }
}