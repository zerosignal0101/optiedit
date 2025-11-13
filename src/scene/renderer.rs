// WebGPU topology rendering system
// This module handles the rendering of network topology elements

use log::{debug, warn};
use crate::render::pipelines::{TopologyRenderPipelines, Uniforms};
use crate::render::vertex_types::{NodeVertex, ConnectionVertex};
use crate::render::text_system::TopologyTextSystem;
use crate::utils::colors::{ColorTheme, NodeType, NodeState, Theme};
use crate::scene::network::FullTopologyData;
use bevy_color::{Color, ColorToComponents, Srgba};
use wgpu::*;

pub struct TopologyRenderer {
    pipelines: TopologyRenderPipelines,
    theme: ColorTheme,
    uniforms: Uniforms,
    nodes: Vec<NodeVertex>,
    connections: Vec<ConnectionVertex>,
    topology_data: Option<FullTopologyData>,
    text_system: TopologyTextSystem,
    node_storage_bind_group: Option<wgpu::BindGroup>,
    connection_storage_bind_group: Option<wgpu::BindGroup>,
}

impl TopologyRenderer {
    pub fn new(device: &Device, queue: &Queue, config: &SurfaceConfiguration) -> Self {
        // Create shaders
        let shaders = crate::render::shaders::ShaderLibrary::new(device);

        // Create pipelines
        let pipelines = TopologyRenderPipelines::new(device, config, &shaders);

        // Create theme (default to dark)
        let theme = ColorTheme::new(Theme::Dark);

        // Create uniforms
        let mut uniforms = Uniforms::new();
        uniforms.update_screen_size(config.width as f32, config.height as f32);

        // Create text system
        let text_system = TopologyTextSystem::new(device, queue, config);

        Self {
            pipelines,
            theme,
            uniforms,
            nodes: Vec::new(),
            connections: Vec::new(),
            topology_data: None,
            text_system,
            node_storage_bind_group: None,
            connection_storage_bind_group: None,
        }
    }

    pub fn load_topology(&mut self, topology: FullTopologyData, device: &Device) {
        self.topology_data = Some(topology.clone());
        self.update_vertices(&topology);
        // TODO: Fix text system causing stack overflow
        // self.text_system.update_topology_labels(&topology, &self.theme);

        // Create storage bind groups after loading topology
        self.create_storage_bind_groups(device);
    }

    pub fn create_test_nodes(&mut self, device: &Device) {
        use crate::render::vertex_types::NodeVertex;
        use bevy_color::Color;

        self.nodes.clear();

        // Node 1: Red circle at (0, 0)
        let node1 = NodeVertex {
            position: [0.0, 0.0],
            size: [30.0, 30.0],
            color: [1.0, 0.0, 0.0, 1.0], // Red
            node_type: 0,
            state: 0,
            border_width: 0.0,
            z_index: 1,
        };

        // Node 2: Blue circle at (100, 50)
        let node2 = NodeVertex {
            position: [100.0, 50.0],
            size: [40.0, 40.0],
            color: [0.0, 0.0, 1.0, 1.0], // Blue
            node_type: 1,
            state: 0,
            border_width: 0.0,
            z_index: 1,
        };

        // Node 3: Green rectangle at (-50, 100)
        let node3 = NodeVertex {
            position: [-50.0, 100.0],
            size: [50.0, 30.0],
            color: [0.0, 1.0, 0.0, 1.0], // Green
            node_type: 2,
            state: 0,
            border_width: 0.0,
            z_index: 1,
        };

        self.nodes.push(node1);
        self.nodes.push(node2);
        self.nodes.push(node3);

        // Create storage bind groups for rendering
        self.create_storage_bind_groups(device);
    }

    fn update_vertices(&mut self, topology: &FullTopologyData) {
        // Clear existing vertices
        self.nodes.clear();
        self.connections.clear();

        // Create node vertices (limited)
        for (index, element) in topology.elements.iter().enumerate() {
            let node_type = ColorTheme::node_type_from_string(&element.node_type);
            let size = ColorTheme::get_node_size(node_type);
            let z_index = ColorTheme::get_node_z_index(node_type);
            let border_width = match node_type {
                NodeType::Edfa => 2.0,  // Edfa has border
                _ => 0.0,
            };

            let node_vertex = NodeVertex::new(
                element.metadata.location.x * 10.0,
                element.metadata.location.y * 10.0,
                size.0,
                size.1,
                self.theme.get_node_color(node_type, NodeState::Normal),
                node_type as u32,
                NodeState::Normal as u32,
                border_width,
                z_index,
            );

            self.nodes.push(node_vertex);
        }

        // Create connection vertices
        for _connection in &topology.connections {
            let connection_vertex = ConnectionVertex::new(
                0.0, 0.0,  // Will be updated based on node positions
                0.0, 0.0,  // Will be updated based on node positions
                self.theme.connection_normal,
                2.0,  // Line width
                0,    // Normal state
                0,    // Connection type
            );

            self.connections.push(connection_vertex);
        }

        // Update connection positions based on node positions
        self.update_connection_positions(&topology);
    }

    fn update_connection_positions(&mut self, topology: &FullTopologyData) {
        // Create a map of element_id to position for quick lookup
        let mut node_positions = std::collections::HashMap::new();
        for element in &topology.elements {
            node_positions.insert(&element.element_id, (element.metadata.location.x, element.metadata.location.y));
        }

        // Update connection start and end positions
        for (i, connection) in topology.connections.iter().enumerate() {
            if let Some((start_x, start_y)) = node_positions.get(&connection.from_node) {
                if let Some((end_x, end_y)) = node_positions.get(&connection.to_node) {
                    if let Some(conn_vertex) = self.connections.get_mut(i) {
                        conn_vertex.start_pos = [*start_x, *start_y];
                        conn_vertex.end_pos = [*end_x, *end_y];
                    }
                }
            }
        }
    }

    pub fn update_camera(&mut self, projection_matrix: glam::Mat4, view_matrix: glam::Mat4) {
        self.uniforms.update_projection(projection_matrix);
        self.uniforms.update_view(view_matrix);
    }

    pub fn update_screen_size(&mut self, width: f32, height: f32) {
        self.uniforms.update_screen_size(width, height);
        self.text_system.update_resolution(width as u32, height as u32);
    }

    pub fn update_time(&mut self, time: f32) {
        self.uniforms.update_time(time);
    }

    pub fn render<'a>(&'a self, render_pass: &mut RenderPass<'a>) {
        // Update uniforms
        render_pass.set_bind_group(0, &self.pipelines.bind_group, &[]);

        // Render grid (background)
        self.render_grid(render_pass);

        // Render connections
        self.render_connections(render_pass);

        // Render nodes
        self.render_nodes(render_pass);

        // Render text labels (placeholder)
        if let Err(e) = self.text_system.render(render_pass) {
            eprintln!("Text rendering error: {:?}", e);
        }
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

    pub fn prepare_text(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        view: &TextureView,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.text_system.prepare(device, queue, encoder, view)?;
        Ok(())
    }

    pub fn trim_text_atlas(&mut self) {
        self.text_system.trim_atlas();
    }

    fn render_grid(&self, render_pass: &mut RenderPass) {
        render_pass.set_pipeline(&self.pipelines.grid_pipeline);
        render_pass.set_vertex_buffer(0, self.pipelines.grid_vertex_buffer.slice(..));
        render_pass.set_index_buffer(self.pipelines.grid_index_buffer.slice(..), IndexFormat::Uint16);

              let grid_step = 50.0;
        let grid_range = 2000.0;
        let num_lines_per_direction = (2.0 * grid_range / grid_step) as u32 + 1;
        let total_lines = num_lines_per_direction * 2; // Vertical + horizontal
        let num_indices = total_lines * 2; // Each line has 2 vertices
        render_pass.draw_indexed(0..num_indices, 0, 0..1);
    }

    fn render_connections(&self, render_pass: &mut RenderPass) {
        if self.connections.is_empty() {
            return;
        }

        render_pass.set_pipeline(&self.pipelines.connection_pipeline);
        render_pass.set_vertex_buffer(0, self.pipelines.connection_vertex_buffer.slice(..));
        render_pass.set_vertex_buffer(1, self.pipelines.connection_instance_buffer.slice(..));

        // Set storage bind group for connections
        if let Some(ref bind_group) = self.connection_storage_bind_group {
            render_pass.set_bind_group(1, bind_group, &[]);
        }

        let num_connections = self.connections.len() as u32;
        render_pass.draw(0..2, 0..num_connections);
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
    }

    pub fn get_topology(&self) -> Option<&FullTopologyData> {
        self.topology_data.as_ref()
    }

    pub fn get_node_at_position(&self, world_x: f32, world_y: f32) -> Option<usize> {
        for (i, node) in self.nodes.iter().enumerate() {
            let dx = world_x - node.position[0];
            let dy = world_y - node.position[1];

            let node_type = NodeType::try_from(node.node_type).unwrap_or(NodeType::RamanFiber);
            let (width, height) = ColorTheme::get_node_size(node_type);

            // Check if point is within node bounds
            if dx.abs() <= width * 0.5 && dy.abs() <= height * 0.5 {
                return Some(i);
            }
        }
        None
    }

    pub fn set_node_state(&mut self, node_index: usize, state: NodeState) {
        if let Some(node) = self.nodes.get_mut(node_index) {
            if let Some(topology) = &self.topology_data {
                if let Some(element) = topology.elements.get(node_index) {
                    let node_type = ColorTheme::node_type_from_string(&element.node_type);
                    let color: [f32; 4] = bevy_color::Srgba::from(self.theme.get_node_color(node_type, state)).to_f32_array();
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
}

// Helper conversion
impl TryFrom<u32> for NodeType {
    type Error = ();

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(NodeType::Transceiver),
            1 => Ok(NodeType::Roadm),
            2 => Ok(NodeType::Edfa),
            3 => Ok(NodeType::Fiber),
            4 => Ok(NodeType::RamanFiber),
            5 => Ok(NodeType::Fused),
            _ => Err(()),
        }
    }
}