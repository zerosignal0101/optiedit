// WebGPU topology rendering system
// This module handles the rendering of network topology elements

use log::{debug, warn};
use glam::Vec2;
use crate::camera::Camera;
use crate::render::pipelines::{TopologyRenderPipelines, Uniforms};
use crate::render::vertex_types::{NodeVertex, ConnectionVertex, ArrowInstance, ArrowVertex};
use crate::render::text_system::TopologyTextSystem;
use crate::config::{ColorTheme, NodeType, NodeState, get_grid_config, get_color_theme, get_arrow_config, ConnectionType};
use crate::scene::network::FullTopologyData;
use crate::scene::element::ElementData;
use crate::scene::arrow_positioning::calculate_arrow_positions;
use bevy_color::ColorToComponents;
use wgpu::*;
use std::collections::{HashMap, HashSet};

/// Arrow index mapping for efficient local updates
/// Maps connection IDs to their arrow vertex ranges in the arrows vector
#[derive(Debug, Default)]
pub struct ArrowIndexMap {
    /// Connection ID -> (start_vertex_index, vertex_count)
    connection_to_arrows: HashMap<u32, (usize, usize)>,
    /// Set of connection IDs whose arrows need to be regenerated
    dirty_connections: HashSet<u32>,
    /// Total number of arrow vertices currently allocated
    total_vertex_count: usize,
}

impl ArrowIndexMap {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register arrow vertices for a connection
    pub fn register_connection_arrows(&mut self, connection_id: u32, start_index: usize, vertex_count: usize) {
        self.connection_to_arrows.insert(connection_id, (start_index, vertex_count));
        self.total_vertex_count = self.total_vertex_count.max(start_index + vertex_count);
    }

    /// Mark a connection's arrows as needing regeneration
    pub fn mark_dirty(&mut self, connection_id: u32) {
        self.dirty_connections.insert(connection_id);
    }

    /// Mark multiple connections as dirty
    pub fn mark_dirty_batch(&mut self, connection_ids: &[u32]) {
        for &conn_id in connection_ids {
            self.dirty_connections.insert(conn_id);
        }
    }

    /// Get the vertex range for a connection
    pub fn get_arrow_range(&self, connection_id: u32) -> Option<(usize, usize)> {
        self.connection_to_arrows.get(&connection_id).copied()
    }

    /// Drain all dirty connections and return them
    pub fn drain_dirty(&mut self) -> HashSet<u32> {
        self.dirty_connections.drain().collect()
    }

    /// Clear all mappings (used for full regeneration)
    pub fn clear(&mut self) {
        self.connection_to_arrows.clear();
        self.dirty_connections.clear();
        self.total_vertex_count = 0;
    }

    /// Get all connection IDs that have arrows
    pub fn get_all_connections(&self) -> Vec<u32> {
        self.connection_to_arrows.keys().copied().collect()
    }
}

pub struct TopologyRenderer {
    pipelines: TopologyRenderPipelines,
    uniforms: Uniforms,
    nodes: Vec<NodeVertex>,
    connections: Vec<ConnectionVertex>,
    arrows: Vec<ArrowVertex>,
    topology_data: Option<FullTopologyData>,
    text_system: TopologyTextSystem,
    node_storage_bind_group: Option<wgpu::BindGroup>,
    connection_storage_bind_group: Option<wgpu::BindGroup>,
    /// Arrow index mapping for efficient local updates
    arrow_index_map: ArrowIndexMap,
}

impl TopologyRenderer {
    pub fn new(device: &Device, queue: &Queue, config: &SurfaceConfiguration, needs_srgb_conversion: bool) -> Self {
        // Create shaders
        let shaders = crate::render::shaders::ShaderLibrary::new(device);

        // Create pipelines
        let pipelines = TopologyRenderPipelines::new(device, config, &shaders);

        
        // Create uniforms
        let mut uniforms = Uniforms::new();
        uniforms.update_screen_size(config.width as f32, config.height as f32);
        uniforms.set_srgb_conversion(needs_srgb_conversion);

        // Create text system
        let text_system = TopologyTextSystem::new(device, queue, config, config.format, needs_srgb_conversion);

        Self {
            pipelines,
            uniforms,
            nodes: Vec::new(),
            connections: Vec::new(),
            arrows: Vec::new(),
            topology_data: None,
            text_system,
            node_storage_bind_group: None,
            connection_storage_bind_group: None,
            arrow_index_map: ArrowIndexMap::new(),
        }
    }

    pub fn load_topology(&mut self, topology: FullTopologyData, device: &Device) {
        self.topology_data = Some(topology.clone());
        self.update_vertices(&topology);
        self.text_system.update_topology_labels(&topology);

        // Create storage bind groups after loading topology
        self.create_storage_bind_groups(device);
    }

    fn update_vertices(&mut self, topology: &FullTopologyData) {
        // Clear existing vertices
        self.nodes.clear();
        self.connections.clear();
        self.arrows.clear();

        // Load JSON nodes
        self.load_json_nodes(&topology);

        // Load JSON connections
        self.load_json_connections(&topology);

        // Generate arrows based on connections and node positions
        self.generate_arrows(&topology);
    }

    fn load_json_nodes(&mut self, topology: &FullTopologyData) {
        for (index, element) in topology.elements.iter().enumerate() {
            let node_type = ColorTheme::node_type_from_string(&element.node_type);
            let size = ColorTheme::get_node_size(node_type);
            let z_index = ColorTheme::get_node_z_index(node_type);
            let border_width = match node_type {
                NodeType::Edfa => 1.0,
                _ => 0.0,
            };

            let node_vertex = NodeVertex::new(
                element.metadata.location.x,
                element.metadata.location.y,
                size.0,
                size.1,
                get_color_theme().get_node_color(node_type, NodeState::Normal),
                node_type as u32,
                NodeState::Normal as u32,
                border_width,
                z_index,
            );

            self.nodes.push(node_vertex);
        }
    }

    fn load_json_connections(&mut self, topology: &FullTopologyData) {
        // Create a map of element_id to position for quick lookup
        let mut node_positions = std::collections::HashMap::new();
        for element in &topology.elements {
            node_positions.insert(&element.element_id, (element.metadata.location.x, element.metadata.location.y));
        }

        for (actual_index, connection) in topology.connections.iter().enumerate() {
            let (start_x, start_y) = node_positions.get(&connection.from_node)
                .copied()
                .unwrap_or((0.0, 0.0));
            let (end_x, end_y) = node_positions.get(&connection.to_node)
                .copied()
                .unwrap_or((0.0, 0.0));

            // Default to directed connections for JSON data
            let connection_type = ConnectionType::Directed;

            self.connections.push(ConnectionVertex::with_direction(
                start_x,
                start_y,
                end_x,
                end_y,
                get_color_theme().connection_normal,
                2.0,  // Line width
                0,    // Normal state
                connection_type as u32,
                2.0, // Arrow size
            ));
        }
    }

    fn generate_arrows(&mut self, topology: &FullTopologyData) {
        // Clear existing arrows and index mapping
        self.arrows.clear();
        self.arrow_index_map.clear();

        // Create element lookup map
        let mut element_map = std::collections::HashMap::new();
        for element in &topology.elements {
            element_map.insert(&element.element_id, element);
        }

        for (connection_id, connection) in topology.connections.iter().enumerate() {
            // Get the connected elements
            if let (Some(from_element), Some(to_element)) = (
                element_map.get(&connection.from_node),
                element_map.get(&connection.to_node)
            ) {
                // Determine connection type - for now, default to directed
                let connection_type = ConnectionType::Directed;

                // Calculate arrow positions using the arrow positioning system
                let arrow_positions = calculate_arrow_positions(from_element, to_element, connection_type);

                // Remember where this connection's arrows start
                let start_vertex_index = self.arrows.len();
                let mut arrow_vertex_count = 0;

                // Generate arrow vertices for each position
                for (arrow_index, arrow_pos) in arrow_positions.iter().enumerate() {
                    let arrow_type = match connection_type {
                        ConnectionType::Directed => 1, // End arrow
                        ConnectionType::Bidirectional => {
                            // Different types for start vs end arrows
                            if arrow_index == 0 { 0 } else { 1 } // 0=start, 1=end
                        }
                        ConnectionType::Undirected => continue, // No arrows for undirected
                    };

                    let arrow_config = get_arrow_config();
                    let arrow_instance = ArrowInstance::new(
                        arrow_pos.tip_position.0,
                        arrow_pos.tip_position.1,
                        arrow_pos.base_position.0,
                        arrow_pos.base_position.1,
                        get_color_theme().connection_normal,
                        arrow_config.base_size,
                        connection_id as u32,
                        arrow_type,
                    );

                    // Generate triangle vertices for this arrow
                    let arrow_vertices = arrow_instance.generate_vertices();
                    self.arrows.extend_from_slice(&arrow_vertices);
                    arrow_vertex_count += arrow_vertices.len();
                }

                // Register the arrow range for this connection
                if arrow_vertex_count > 0 {
                    self.arrow_index_map.register_connection_arrows(
                        connection_id as u32,
                        start_vertex_index,
                        arrow_vertex_count
                    );
                }
            }
        }
    }

    /// Regenerate arrows for specific connections only (for performance optimization)
    fn regenerate_arrows_for_connections(&mut self, topology: &FullTopologyData, connection_ids: &[u32]) {
        // Create element lookup map
        let mut element_map = std::collections::HashMap::new();
        for element in &topology.elements {
            element_map.insert(&element.element_id, element);
        }

        for &connection_id in connection_ids {
            if let Some(connection) = topology.connections.get(connection_id as usize) {
                // Get the connected elements
                if let (Some(from_element), Some(to_element)) = (
                    element_map.get(&connection.from_node),
                    element_map.get(&connection.to_node)
                ) {
                    // Determine connection type - for now, default to directed
                    let connection_type = ConnectionType::Directed;

                    // Calculate arrow positions using the arrow positioning system
                    let arrow_positions = calculate_arrow_positions(from_element, to_element, connection_type);

                    // Get the existing arrow range for this connection
                    if let Some((start_index, old_vertex_count)) = self.arrow_index_map.get_arrow_range(connection_id) {
                        let new_arrow_vertices = self.generate_arrow_vertices_for_connection(
                            connection_id,
                            &arrow_positions,
                            connection_type
                        );

                        // Ensure we have enough space in the arrows vector
                        let required_size = start_index + new_arrow_vertices.len();
                        if self.arrows.len() < required_size {
                            self.arrows.resize(required_size, ArrowVertex::new(0.0, 0.0, get_color_theme().connection_normal, connection_id, 1));
                        }

                        // Replace the old arrow vertices with new ones
                        for (i, vertex) in new_arrow_vertices.iter().enumerate() {
                            self.arrows[start_index + i] = *vertex;
                        }

                        // Update the index map if vertex count changed
                        if new_arrow_vertices.len() != old_vertex_count {
                            self.arrow_index_map.register_connection_arrows(
                                connection_id,
                                start_index,
                                new_arrow_vertices.len()
                            );
                        }
                    }
                }
            }
        }
    }

    /// Generate arrow vertices for a specific connection
    fn generate_arrow_vertices_for_connection(
        &self,
        connection_id: u32,
        arrow_positions: &[crate::scene::arrow_positioning::ArrowPosition],
        connection_type: ConnectionType,
    ) -> Vec<ArrowVertex> {
        let mut arrow_vertices = Vec::new();

        for (arrow_index, arrow_pos) in arrow_positions.iter().enumerate() {
            let arrow_type = match connection_type {
                ConnectionType::Directed => 1, // End arrow
                ConnectionType::Bidirectional => {
                    // Different types for start vs end arrows
                    if arrow_index == 0 { 0 } else { 1 } // 0=start, 1=end
                }
                ConnectionType::Undirected => continue, // No arrows for undirected
            };

            let arrow_config = get_arrow_config();
            let arrow_instance = ArrowInstance::new(
                arrow_pos.tip_position.0,
                arrow_pos.tip_position.1,
                arrow_pos.base_position.0,
                arrow_pos.base_position.1,
                get_color_theme().connection_normal,
                arrow_config.base_size, // Use configured arrow size for consistency
                connection_id,
                arrow_type,
            );

            // Generate triangle vertices for this arrow
            let vertices = arrow_instance.generate_vertices();
            arrow_vertices.extend_from_slice(&vertices);
        }

        arrow_vertices
    }

    pub fn update_camera(&mut self, projection_matrix: glam::Mat4, view_matrix: glam::Mat4) {
        self.uniforms.update_projection(projection_matrix);
        self.uniforms.update_view(view_matrix);
    }

    pub fn update_screen_size(&mut self, width: f32, height: f32) {
        self.uniforms.update_screen_size(width, height);
    }

    pub fn update_time(&mut self, time: f32) {
        self.uniforms.update_time(time);
    }

    pub fn create_test_connections(&mut self, device: &Device) {
        println!("Creating comprehensive test connections with directional visualization");

        // Create test nodes at different positions with different types
        let test_nodes = [
            // Node positions and types: (x, y, node_type_str, node_type_enum)
            (-200.0, -200.0, "edfa", crate::config::NodeType::Edfa),
            (0.0, -200.0, "transceiver", crate::config::NodeType::Transceiver),
            (200.0, -200.0, "raman_fiber", crate::config::NodeType::RamanFiber),
            (-200.0, 0.0, "roadm", crate::config::NodeType::Roadm),
            (0.0, 0.0, "fiber", crate::config::NodeType::Fiber),
            (200.0, 0.0, "fused", crate::config::NodeType::Fused),
            (-200.0, 200.0, "edfa", crate::config::NodeType::Edfa),
            (0.0, 200.0, "transceiver", crate::config::NodeType::Transceiver),
            (200.0, 200.0, "raman_fiber", crate::config::NodeType::RamanFiber),
        ];

        // Create test nodes
        for (x, y, node_type_str, node_type_enum) in &test_nodes {
            let size = ColorTheme::get_node_size(*node_type_enum);
            let z_index = ColorTheme::get_node_z_index(*node_type_enum);
            let border_width = match node_type_enum {
                NodeType::Edfa => 2.0,
                _ => 0.0,
            };

            let node_vertex = NodeVertex::new(
                *x, *y,
                size.0, size.1,
                get_color_theme().get_node_color(*node_type_enum, NodeState::Normal),
                *node_type_enum as u32,
                NodeState::Normal as u32,
                border_width,
                z_index,
            );

            self.nodes.push(node_vertex);
        }

        // Create test connections with different types to verify arrow rendering
        let test_connections = [
            // Directed connections (should show arrows at end)
            (0, 1, ConnectionType::Directed),   // Left to Center
            (1, 2, ConnectionType::Directed),   // Center to Right
            (3, 4, ConnectionType::Directed),   // Middle Left to Middle Center
            (4, 5, ConnectionType::Directed),   // Middle Center to Middle Right
            (6, 7, ConnectionType::Directed),   // Top Left to Top Center
            (7, 8, ConnectionType::Directed),   // Top Center to Top Right

            // Bidirectional connections (should show arrows at both ends)
            (0, 3, ConnectionType::Bidirectional), // Vertical bidirectional
            (3, 6, ConnectionType::Bidirectional), // Vertical bidirectional
            (2, 5, ConnectionType::Bidirectional), // Vertical bidirectional
            (5, 8, ConnectionType::Bidirectional), // Vertical bidirectional

            // Cross connections for testing arrow positioning on different node types
            (0, 4, ConnectionType::Directed),   // EDFAs to Fiber
            (2, 4, ConnectionType::Directed),   // Raman to Fiber
            (4, 7, ConnectionType::Directed),   // Fiber to Transceiver
            (6, 8, ConnectionType::Bidirectional), // EDFAs to Raman (bidirectional)
        ];

        println!("Creating {} test connections", test_connections.len());

        for (from_idx, to_idx, connection_type) in &test_connections {
            if let (Some(from_node), Some(to_node)) = (test_nodes.get(*from_idx), test_nodes.get(*to_idx)) {
                let (start_x, start_y, _, _) = from_node;
                let (end_x, end_y, _, _) = to_node;

                let arrow_config = get_arrow_config();

                self.connections.push(ConnectionVertex::with_direction(
                    *start_x,
                    *start_y,
                    *end_x,
                    *end_y,
                    get_color_theme().connection_normal,
                    2.0,  // Line width
                    0,    // Normal state
                    *connection_type as u32,
                    arrow_config.default_arrow_size,
                ));
            }
        }

        // Generate arrows for these test connections
        self.generate_test_arrows(&test_connections);

        // Create storage bind groups after adding test connections
        self.create_storage_bind_groups(device);

        println!("Created {} test nodes and {} test connections with arrows",
                 self.nodes.len(), self.connections.len());
    }

    // New function: standalone arrow rendering test
    pub fn create_arrow_rendering_test(&mut self, device: &Device) {
        println!("Creating simple arrow rendering test - standalone arrows only");

        // Clear any existing arrows and nodes
        self.arrows.clear();
        self.nodes.clear();
        self.connections.clear();

        // === SIMPLE ARROW GENERATOR FOR RENDERING TESTING ===
        // Create multiple arrows at different positions, sizes, and orientations
        // This bypasses all connection/node logic to test pure arrow rendering

        // Simplified test: arrows centered around origin with clear separation
        let test_arrows = [
            // (tip_x, tip_y, base_x, base_y, arrow_type, description)
            // Arrows very close to center - should all be visible
            (0.0, 0.0, -30.0, 0.0, 1, "Right arrow at center"),
            (0.0, 50.0, -30.0, 50.0, 1, "Right arrow above center"),
            (0.0, -50.0, -30.0, -50.0, 1, "Right arrow below center"),
            (50.0, 0.0, 50.0, -30.0, 1, "Up arrow to the right"),
            (-50.0, 0.0, -50.0, 30.0, 1, "Down arrow to the left"),

            // Slightly further out but still central
            (100.0, 0.0, 70.0, 0.0, 0, "Left arrow (type 0)"),
            (0.0, 100.0, 0.0, 70.0, 1, "Down arrow top"),
            (-100.0, 0.0, -70.0, 0.0, 1, "Right arrow left"),
            (0.0, -100.0, 0.0, -70.0, 1, "Up arrow bottom"),

            // Diagonal arrows
            (50.0, 50.0, 20.0, 20.0, 1, "Diagonal down-right"),
            (-50.0, 50.0, -20.0, 20.0, 1, "Diagonal down-left"),
            (50.0, -50.0, 20.0, -20.0, 1, "Diagonal up-right"),
            (-50.0, -50.0, -20.0, -20.0, 1, "Diagonal up-left"),

            // Type 2 arrows (should have different appearance)
            (150.0, 0.0, 150.0, -30.0, 2, "Type 2 arrow right"),
            (-150.0, 0.0, -150.0, 30.0, 2, "Type 2 arrow left"),
        ];

        println!("Generating {} standalone test arrows", test_arrows.len());

        for (i, (tip_x, tip_y, base_x, base_y, arrow_type, description)) in test_arrows.iter().enumerate() {
            println!("Arrow {}: tip=({:.1}, {:.1}), base=({:.1}, {:.1}), type={} - {}",
                     i, tip_x, tip_y, base_x, base_y, arrow_type, description);

            let arrow_instance = ArrowInstance::new(
                *tip_x,
                *tip_y,
                *base_x,
                *base_y,
                get_color_theme().connection_normal,
                20.0, // Arrow size - make them bigger for visibility
                i as u32,
                *arrow_type,
            );

            // Generate triangle vertices for this arrow
            let arrow_vertices = arrow_instance.generate_vertices();
            self.arrows.extend_from_slice(&arrow_vertices);

            println!("  Generated {} vertices for arrow {}", arrow_vertices.len(), i);
        }

        println!("FINAL: Generated {} arrow vertices ({} arrows)",
                 self.arrows.len(), self.arrows.len() / 3);

        // Print debug info about first few arrow vertices
        if !self.arrows.is_empty() {
            println!("First few arrow vertices:");
            for (i, vertex) in self.arrows.iter().take(9).enumerate() {
                println!("  Vertex {}: pos=({:.1}, {:.1})", i, vertex.position[0], vertex.position[1]);
            }
        }

        // Create storage bind groups for arrow rendering
        self.create_storage_bind_groups(device);

        println!("Created {} standalone arrows for rendering test", test_arrows.len());
    }

    fn generate_test_arrows(&mut self, test_connections: &[(usize, usize, ConnectionType)]) {
        println!("Generating arrows for {} test connections", self.connections.len());

        // Create mock ElementData for test nodes
        let mut test_elements = Vec::new();
        for (i, node) in self.nodes.iter().enumerate() {
            let element_type_str = match crate::config::NodeType::try_from(node.node_type) {
                Ok(NodeType::Edfa) => "edfa",
                Ok(NodeType::Roadm) => "roadm",
                Ok(NodeType::Transceiver) => "transceiver",
                Ok(NodeType::RamanFiber) => "raman_fiber",
                Ok(NodeType::Fiber) => "fiber",
                Ok(NodeType::Fused) => "fused",
                Err(_) => "raman_fiber",
            };

            let element = crate::scene::element::ElementData {
                name: format!("Test Node {}", i),
                node_type: element_type_str.to_string(),
                type_variety: "standard".to_string(),
                metadata: crate::scene::element::Metadata {
                    location: crate::scene::element::Location {
                        x: node.position[0],
                        y: node.position[1],
                    },
                },
                element_id: format!("test_node_{}", i),
            };
            test_elements.push(element);
            println!("Test element {}: type={}, pos=({:.1}, {:.1})",
                     i, element_type_str, node.position[0], node.position[1]);
        }

        // Generate arrows for each connection using correct indices
        for (connection_id, (from_idx, to_idx, connection_type)) in test_connections.iter().enumerate() {
            println!("Connection {}: from_idx={}, to_idx={}, type={:?}",
                     connection_id, from_idx, to_idx, connection_type);

            // Get the corresponding connections from our connections array
            if let Some(connection) = self.connections.get(connection_id) {
                if let (Some(from_element), Some(to_element)) = (
                    test_elements.get(*from_idx),
                    test_elements.get(*to_idx)
                ) {
                    // Calculate arrow positions
                    let arrow_positions = calculate_arrow_positions(from_element, to_element, *connection_type);
                    println!("  Arrow positions calculated: {} positions", arrow_positions.len());

                    // Generate arrow vertices for each position
                    for (arrow_index, arrow_pos) in arrow_positions.iter().enumerate() {
                        let arrow_type = match connection_type {
                            ConnectionType::Directed => 1, // End arrow
                            ConnectionType::Bidirectional => {
                                // Different types for start vs end arrows
                                if arrow_index == 0 { 0 } else { 1 } // 0=start, 1=end
                            }
                            ConnectionType::Undirected => continue, // No arrows for undirected
                        };

                        println!("    Arrow {}: tip=({:.1}, {:.1}), base=({:.1}, {:.1}), type={}",
                                 arrow_index, arrow_pos.tip_position.0, arrow_pos.tip_position.1,
                                 arrow_pos.base_position.0, arrow_pos.base_position.1, arrow_type);

                        let arrow_config = get_arrow_config();
                        let arrow_instance = ArrowInstance::new(
                            arrow_pos.tip_position.0,
                            arrow_pos.tip_position.1,
                            arrow_pos.base_position.0,
                            arrow_pos.base_position.1,
                            get_color_theme().connection_normal,
                            arrow_config.base_size,
                            connection_id as u32,
                            arrow_type,
                        );

                        // Generate triangle vertices for this arrow
                        let arrow_vertices = arrow_instance.generate_vertices();
                        let old_arrow_count = self.arrows.len() / 3;
                        self.arrows.extend_from_slice(&arrow_vertices);
                        let new_arrow_count = self.arrows.len() / 3;
                        println!("    Generated {} vertices, arrow count: {} -> {}",
                                 arrow_vertices.len(), old_arrow_count, new_arrow_count);
                    }
                } else {
                    println!("  ERROR: Could not find elements for connection!");
                }
            } else {
                println!("  ERROR: Could not find connection data!");
            }
        }

        println!("FINAL: Generated {} arrow vertices ({} arrows)",
                 self.arrows.len(), self.arrows.len() / 3);

        // Print some debug info about arrow vertices
        if !self.arrows.is_empty() {
            println!("First few arrow vertices:");
            for (i, vertex) in self.arrows.iter().take(9).enumerate() {
                println!("  Vertex {}: pos=({:.1}, {:.1})", i, vertex.position[0], vertex.position[1]);
            }
        }
    }

    pub fn prepare_text(&mut self, device: &Device, queue: &Queue, camera: &crate::camera::Camera) -> Result<(), Box<dyn std::error::Error>> {
        self.text_system.prepare(device, queue, camera)
    }

    pub fn render_topology<'a>(&'a mut self, render_pass: &mut RenderPass<'a>) {
        // Update uniforms
        render_pass.set_bind_group(0, &self.pipelines.bind_group, &[]);

        // === NORMAL RENDERING ORDER ===
        // Restore full rendering pipeline now that arrow visibility is fixed

        // Render grid (background)
        self.render_grid(render_pass);

        // Render connections
        self.render_connections(render_pass);

        // Render arrows on top of connections
        self.render_arrows(render_pass);

        // Render nodes (on top of arrows)
        self.render_nodes(render_pass);
    }

    pub fn render_text<'a>(&'a mut self, device: &Device, queue: &Queue, view: &TextureView) -> Result<(), Box<dyn std::error::Error>> {
        // Create a separate render pass for text without depth buffer
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Text Render Encoder"),
        });

        {
            let mut text_render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Text Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,  // Don't clear, preserve existing content
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: None, // No depth attachment for text rendering
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            self.text_system.render(&mut text_render_pass)?;
        }

        // Submit text rendering commands
        queue.submit(std::iter::once(encoder.finish()));
        Ok(())
    }

    pub fn render<'a>(&'a mut self, render_pass: &mut RenderPass<'a>) {
        // Render topology elements (grid, connections, arrows, nodes)
        self.render_topology(render_pass);
    }

    fn create_storage_bind_groups(&mut self, device: &Device) {
        // Create node storage bind group
        self.node_storage_bind_group = Some(device.create_bind_group(&BindGroupDescriptor {
            label: Some("Node Storage Bind Group"),
            layout: &self.pipelines.node_storage_bind_group_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: self.pipelines.node_instance_buffer.as_entire_binding(),
                },
            ],
        }));

        // Create connection storage bind group
        self.connection_storage_bind_group = Some(device.create_bind_group(&BindGroupDescriptor {
            label: Some("Connection Storage Bind Group"),
            layout: &self.pipelines.connection_storage_bind_group_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: self.pipelines.connection_instance_buffer.as_entire_binding(),
                },
            ],
        }));
    }

    
    fn render_grid(&self, render_pass: &mut RenderPass) {
        render_pass.set_pipeline(&self.pipelines.grid_pipeline);
        render_pass.set_vertex_buffer(0, self.pipelines.grid_vertex_buffer.slice(..));
        render_pass.set_index_buffer(self.pipelines.grid_index_buffer.slice(..), IndexFormat::Uint16);

        let grid_config = get_grid_config();
        let num_lines_per_direction = grid_config.lines_per_direction();
        let total_lines = grid_config.total_lines();
        let num_indices = grid_config.total_indices();
        render_pass.draw_indexed(0..num_indices, 0, 0..1);
    }

    fn render_connections(&self, render_pass: &mut RenderPass) {
        if self.connections.is_empty() {
            return;
        }

        render_pass.set_pipeline(&self.pipelines.connection_pipeline);
        render_pass.set_vertex_buffer(0, self.pipelines.connection_vertex_buffer.slice(..));
        render_pass.set_vertex_buffer(1, self.pipelines.connection_instance_buffer.slice(..));

        // Add index buffer for connection quads
        render_pass.set_index_buffer(self.pipelines.connection_index_buffer.slice(..), IndexFormat::Uint16);

        // Set storage bind group for connections
        if let Some(ref bind_group) = self.connection_storage_bind_group {
            render_pass.set_bind_group(1, bind_group, &[]);
        }

        let num_connections = self.connections.len() as u32;
        // Use indexed drawing for quads (6 indices per connection)
        render_pass.draw_indexed(0..6, 0, 0..num_connections);
    }

    fn render_arrows(&self, render_pass: &mut RenderPass) {
        if self.arrows.is_empty() {
            return;
        }

        render_pass.set_pipeline(&self.pipelines.arrow_pipeline);
        render_pass.set_vertex_buffer(0, self.pipelines.arrow_vertex_buffer.slice(..));

        let num_vertices = self.arrows.len() as u32;
        render_pass.draw(0..num_vertices, 0..1);
    }

    fn render_nodes(&self, render_pass: &mut RenderPass) {
        if self.nodes.is_empty() {
            return;
        }

        render_pass.set_pipeline(&self.pipelines.node_pipeline);
        render_pass.set_vertex_buffer(0, self.pipelines.node_mesh_vertex_buffer.slice(..));
        render_pass.set_vertex_buffer(1, self.pipelines.node_instance_buffer.slice(..));
        render_pass.set_index_buffer(self.pipelines.node_mesh_index_buffer.slice(..), IndexFormat::Uint16);

        // Set storage bind group for nodes
        if let Some(ref bind_group) = self.node_storage_bind_group {
            render_pass.set_bind_group(1, bind_group, &[]);
        } else {
            return;
        }

        let num_nodes = self.nodes.len() as u32;
        render_pass.draw_indexed(0..6, 0, 0..num_nodes);
    }

    pub fn update_buffers(&self, queue: &Queue) {
        // Update uniforms
        self.pipelines.update_uniforms(queue, &self.uniforms);

        // Update node instances
        if !self.nodes.is_empty() {
            self.pipelines.update_node_instances(queue, &self.nodes);
        }

        // Update connection instances
        self.pipelines.update_connection_instances(queue, &self.connections);

        // Update arrow vertices
        if !self.arrows.is_empty() {
            self.pipelines.update_arrow_vertices(queue, &self.arrows);
        }
    }

    pub fn get_topology(&self) -> Option<&FullTopologyData> {
        self.topology_data.as_ref()
    }

    pub fn get_topology_mut(&mut self) -> Option<&mut FullTopologyData> {
        self.topology_data.as_mut()
    }

    /// Get node position by ID, returns None if not found
    pub fn get_node_position_by_id(&self, node_id: &str) -> Option<glam::Vec2> {
        if let Some(topology) = &self.topology_data {
            for element in &topology.elements {
                if element.element_id == node_id {
                    return Some(glam::Vec2::new(element.metadata.location.x, element.metadata.location.y));
                }
            }
        }
        None
    }

    pub fn update_node_position_by_id(&mut self, node_id: &str, new_x: f32, new_y: f32) {
        // Update topology data if available
        if let Some(topology) = &mut self.topology_data {
            for element in &mut topology.elements {
                if element.element_id == node_id {
                    element.metadata.location.x = new_x;
                    element.metadata.location.y = new_y;
                    break;
                }
            }
        }

        // Update renderer node vertex data
        if let Some(topology) = &self.topology_data {
            for (index, element) in topology.elements.iter().enumerate() {
                if element.element_id == node_id {
                    if let Some(node) = self.nodes.get_mut(index) {
                        node.position[0] = new_x;
                        node.position[1] = new_y;
                    }
                    break;
                }
            }
        }

        // Update text label position for this node
        let new_position = glam::Vec2::new(new_x, new_y);
        let moved_node_positions = vec![(node_id.to_string(), new_position)];
        self.update_text_positions_for_nodes(&moved_node_positions);
    }

    // NOTE: Connections will be updated by the calling code to avoid duplicate updates
    // This prevents the double update that was causing performance issues

  
    pub fn update_gpu_buffers(&mut self, queue: &wgpu::Queue) {
        // Update node vertex buffer
        if !self.nodes.is_empty() {
            queue.write_buffer(&self.pipelines.node_instance_buffer, 0, bytemuck::cast_slice(&self.nodes));
        }

        // Update connection vertex buffer
        if !self.connections.is_empty() {
            queue.write_buffer(&self.pipelines.connection_instance_buffer, 0, bytemuck::cast_slice(&self.connections));
        }

        // Update arrow vertex buffer
        if !self.arrows.is_empty() {
            queue.write_buffer(&self.pipelines.arrow_vertex_buffer, 0, bytemuck::cast_slice(&self.arrows));
        }
    }

    /// Update only dirty arrow regions for better performance during dragging
    pub fn update_dirty_arrow_buffers(&self, queue: &wgpu::Queue) {
        // Get all dirty connections
        let dirty_connections = self.arrow_index_map.dirty_connections.iter().cloned().collect::<Vec<_>>();

        for connection_id in dirty_connections {
            if let Some((start_index, vertex_count)) = self.arrow_index_map.get_arrow_range(connection_id) {
                let offset = (start_index * std::mem::size_of::<ArrowVertex>()) as wgpu::BufferAddress;
                let size = (vertex_count * std::mem::size_of::<ArrowVertex>()) as wgpu::BufferAddress;

                // Update only this specific region of the arrow buffer
                if start_index + vertex_count <= self.arrows.len() {
                    queue.write_buffer(
                        &self.pipelines.arrow_vertex_buffer,
                        offset,
                        bytemuck::cast_slice(&self.arrows[start_index..start_index + vertex_count])
                    );
                }
            }
        }
    }

    pub fn set_node_state(&mut self, node_index: usize, state: NodeState) {
        if let Some(node) = self.nodes.get_mut(node_index) {
            if let Some(topology) = &self.topology_data {
                if let Some(element) = topology.elements.get(node_index) {
                    let node_type = ColorTheme::node_type_from_string(&element.node_type);
                    let color: [f32; 4] = bevy_color::LinearRgba::from(get_color_theme().get_node_color(node_type, state)).to_f32_array();
                    node.color = color;
                    node.state = state as u32;
                }
            }
        }
    }

    pub fn clear_selection(&mut self) {
        let node_count = self.nodes.len();
        for i in 0..node_count {
            self.set_node_state(i, NodeState::Normal);
        }
    }

    /// Update connections after a node position change (HIGHLY OPTIMIZED VERSION)
    pub fn update_connections_for_node(&mut self, node_id: &str) {
        // Skip expensive debug logging for better performance
        // log::debug!("Updating connections for node: {}", node_id);

        // Get the moved node position efficiently using existing method
        let moved_node_pos = self.get_node_position_by_id(node_id)
            .unwrap_or(glam::Vec2::ZERO);

        // Pre-collect all node positions to avoid borrow conflicts
        let mut node_positions = HashMap::new();
        if let Some(topology) = &self.topology_data {
            for (index, element) in topology.elements.iter().enumerate() {
                if let Some(node) = self.nodes.get(index) {
                    node_positions.insert(
                        element.element_id.clone(),
                        glam::Vec2::new(node.position[0], node.position[1])
                    );
                }
            }
        }

        // Find and update only connections that involve the moved node
        let mut affected_connection_ids = Vec::new();
        if let Some(topology) = &self.topology_data {
            for (index, connection_vertex) in self.connections.iter_mut().enumerate() {
                if let Some(conn_data) = topology.connections.get(index) {
                    if conn_data.from_node == node_id || conn_data.to_node == node_id {
                        // Get positions from pre-built hashmap
                        let from_pos = if conn_data.from_node == node_id {
                            moved_node_pos
                        } else {
                            node_positions.get(&conn_data.from_node)
                                .copied().unwrap_or(glam::Vec2::ZERO)
                        };

                        let to_pos = if conn_data.to_node == node_id {
                            moved_node_pos
                        } else {
                            node_positions.get(&conn_data.to_node)
                                .copied().unwrap_or(glam::Vec2::ZERO)
                        };

                        // Update vertex positions
                        connection_vertex.start_pos = [from_pos.x, from_pos.y];
                        connection_vertex.end_pos = [to_pos.x, to_pos.y];

                        affected_connection_ids.push(index as u32);
                    }
                }
            }
        }

        // OPTIMIZED: Only regenerate arrows for affected connections (batch operation)
        if !affected_connection_ids.is_empty() {
            // Batch mark connections as dirty
            self.arrow_index_map.mark_dirty_batch(&affected_connection_ids);

            // Clone topology for the mutable borrow (only when needed)
            if let Some(topology) = self.topology_data.clone() {
                self.regenerate_arrows_for_connections(&topology, &affected_connection_ids);
            }

            // Update text position for the moved node only
            let moved_node_positions = vec![(node_id.to_string(), moved_node_pos)];
            self.update_text_positions_for_nodes(&moved_node_positions);
        }

        // Reduce logging frequency for better performance
        // log::debug!("Updated positions for {} connections, arrow regeneration for {} connections",
        //            affected_connection_ids.len(), affected_connection_ids.len());
    }

    pub fn update_text_resolution(&mut self, width: u32, height: u32, queue: &Queue) {
        self.text_system.update_resolution(width, height, queue);
    }

    /// Update connection vertices with selection state
    pub fn update_connection_selection(&mut self, selected_connections: &std::collections::HashSet<String>) {
        if let Some(topology) = &self.topology_data {
            for (index, connection_vertex) in self.connections.iter_mut().enumerate() {
                if let Some(conn_data) = topology.connections.get(index) {
                    // Update state based on selection: 1 for selected, 0 for normal
                    connection_vertex.state = if selected_connections.contains(&conn_data.connection_id) {
                        1u32
                    } else {
                        0u32
                    };
                }
            }
        }
    }

    pub fn trim_text_atlas(&mut self) {
        self.text_system.trim_atlas();
    }

    /// Update text label positions for specific nodes (called during node dragging)
    pub fn update_text_positions_for_nodes(&mut self, node_positions: &[(String, Vec2)]) {
        self.text_system.update_node_label_positions(node_positions);
    }

    /// Force update all text font sizes after topology changes
    /// Call this after loading new topology to prevent text size flickering
    pub fn force_update_text_font_sizes(&mut self, camera: &Camera) {
        self.text_system.force_update_all_font_sizes(camera);
    }

    /// Clear dirty arrow markings (call after updating GPU buffers)
    pub fn clear_dirty_arrow_marks(&mut self) {
        self.arrow_index_map.drain_dirty();
    }

    /// Get arrow performance statistics
    pub fn get_arrow_performance_stats(&self) -> (usize, usize, usize) {
        let total_arrows = self.arrows.len() / 3; // 3 vertices per arrow
        let total_connections = self.arrow_index_map.connection_to_arrows.len();
        let dirty_connections = self.arrow_index_map.dirty_connections.len();

        (total_arrows, total_connections, dirty_connections)
    }
}

// TryFrom implementation is now in config.rs