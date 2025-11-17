use serde::{Deserialize, Serialize};
use glam::Vec2;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct ConnectionData {
    pub from_node: String,
    pub to_node: String,
    pub connection_id: String,
}

/// Extended connection data with computed positions for interaction
#[derive(Debug, Clone)]
pub struct InteractionConnectionData {
    pub base: ConnectionData,
    pub from_position: Vec2,
    pub to_position: Vec2,
    pub from_node_id: String,
    pub to_node_id: String,
    pub is_bidirectional_pair: bool, // Indicates if this is one of a bidirectional pair
}

impl InteractionConnectionData {
    pub fn new(
        base: ConnectionData,
        from_position: Vec2,
        to_position: Vec2,
        from_node_id: String,
        to_node_id: String,
    ) -> Self {
        Self {
            base,
            from_position,
            to_position,
            from_node_id,
            to_node_id,
            is_bidirectional_pair: false,
        }
    }

    pub fn new_bidirectional(
        base: ConnectionData,
        from_position: Vec2,
        to_position: Vec2,
        from_node_id: String,
        to_node_id: String,
    ) -> Self {
        Self {
            base,
            from_position,
            to_position,
            from_node_id,
            to_node_id,
            is_bidirectional_pair: true,
        }
    }

    /// Create a canonical representation for bidirectional connections
    /// This ensures both directions of the same connection map to the same representation
    pub fn create_canonical_id(node1_id: &str, node2_id: &str) -> String {
        // Sort the node IDs to create a consistent key
        let mut ids = vec![node1_id, node2_id];
        ids.sort();
        format!("bidirectional_{}__{}", ids[0], ids[1])
    }
}

impl InteractionConnectionData {
    /// Calculate distance from point to line segment for hit testing
    pub fn distance_to_point(&self, point: Vec2, hit_radius: f32) -> Option<f32> {
        let line_start = self.from_position;
        let line_end = self.to_position;

        // Vector from start to end of line segment
        let line_vec = line_end - line_start;
        let line_length_sq = line_vec.length_squared();

        if line_length_sq == 0.0 {
            // Degenerate line segment (start == end)
            let distance = (point - line_start).length();
            return Some(distance);
        }

        // Vector from start to point
        let point_vec = point - line_start;

        // Project point onto line segment (parameter t from 0 to 1)
        let t = point_vec.dot(line_vec) / line_length_sq;
        let t_clamped = t.clamp(0.0, 1.0);

        // Closest point on line segment
        let closest_point = line_start + line_vec * t_clamped;

        // Distance from point to closest point on line segment
        let distance = (point - closest_point).length();

        if distance <= hit_radius {
            Some(distance)
        } else {
            None
        }
    }

    /// Get the midpoint of the connection
    pub fn get_midpoint(&self) -> Vec2 {
        (self.from_position + self.to_position) * 0.5
    }
}
