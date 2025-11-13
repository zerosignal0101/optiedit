// WebGPU topology rendering system
// This module handles the rendering of network topology elements

use log::{debug, warn};
use crate::render::pipelines::{TopologyRenderPipelines, Uniforms};
use crate::render::vertex_types::{NodeVertex, ConnectionVertex};
use crate::render::text_system::TopologyTextSystem;
use crate::config::{ColorTheme, NodeType, NodeState, get_grid_config, get_color_theme};
use crate::scene::network::FullTopologyData;
use bevy_color::ColorToComponents;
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

        // Create theme from global configuration
        let theme = get_color_theme();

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
        self.text_system.update_topology_labels(&topology, &self.theme);

        // Create storage bind groups after loading topology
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

        // Create a map of element_id to position for quick lookup
        let mut node_positions = std::collections::HashMap::new();
        println!("Loading {} nodes", topology.elements.len());
        for element in &topology.elements {
            node_positions.insert(&element.element_id, (element.metadata.location.x, element.metadata.location.y));
        }

        // Create connection vertices with actual positions
        println!("Loading {} connections", topology.connections.len());
        let mut missing_start_nodes = 0;
        let mut missing_end_nodes = 0;

        for connection in &topology.connections {
            let (start_x, start_y) = node_positions.get(&connection.from_node)
                .copied()
                .unwrap_or_else(|| {
                    missing_start_nodes += 1;
                    println!("Warning: Could not find start node with ID: {}", connection.from_node);
                    (0.0, 0.0)
                });
            let (mut end_x, mut end_y) = node_positions.get(&connection.to_node)
                .copied()
                .unwrap_or_else(|| {
                    missing_end_nodes += 1;
                    println!("Warning: Could not find end node with ID: {}", connection.to_node);
                    (0.0, 0.0)
                });

            
            // Calculate connection distance to determine rendering strategy
            let distance = ((end_x - start_x).powi(2) + (end_y - start_y).powi(2)).sqrt();

            // Classify connections based on distance
            let (connection_type, line_width, connection_color) = if distance < 1.0 {
                // Zero-distance or very short connections - logical connections
                (2u32, 2.0, self.theme.connection_selected)  // Type 2, thin, different color
            } else {
                // Normal distance connections - physical connections
                (1u32, 8.0, self.theme.connection_normal)    // Type 1, thick, normal color
            };

            let connection_vertex = ConnectionVertex::new(
                start_x, start_y,
                end_x, end_y,
                connection_color,
                line_width,
                0,    // Normal state
                connection_type,
            );

            self.connections.push(connection_vertex);
        }

        if missing_start_nodes > 0 || missing_end_nodes > 0 {
            println!("Connection loading summary: {} missing start nodes, {} missing end nodes",
                     missing_start_nodes, missing_end_nodes);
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

// TryFrom implementation is now in config.rs