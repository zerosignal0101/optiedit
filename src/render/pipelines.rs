// WebGPU render pipelines for network topology visualization
// This module contains pipeline creation and management

use crate::render::vertex_types::*;
use crate::render::shaders::ShaderLibrary;
use crate::config::{get_grid_config, get_color_theme, get_arrow_config};
use wgpu::*;

#[repr(C)]
#[derive(Copy, Clone, bytemuck::Pod, bytemuck::Zeroable)]
pub struct Uniforms {
    pub projection_matrix: [[f32; 4]; 4],
    pub view_matrix: [[f32; 4]; 4],
    pub screen_size: [f32; 2],
    pub time: f32,
    pub needs_srgb_output_conversion: u32,
}

impl Uniforms {
    pub fn new() -> Self {
        Self {
            projection_matrix: glam::Mat4::IDENTITY.to_cols_array_2d(),
            view_matrix: glam::Mat4::IDENTITY.to_cols_array_2d(),
            screen_size: [0.0, 0.0],
            time: 0.0,
            needs_srgb_output_conversion: 0,
        }
    }

    pub fn update_projection(&mut self, projection: glam::Mat4) {
        self.projection_matrix = projection.to_cols_array_2d();
    }

    pub fn update_view(&mut self, view: glam::Mat4) {
        self.view_matrix = view.to_cols_array_2d();
    }

    pub fn update_screen_size(&mut self, width: f32, height: f32) {
        self.screen_size = [width, height];
    }

    pub fn update_time(&mut self, time: f32) {
        self.time = time;
    }

    pub fn set_srgb_conversion(&mut self, needs_conversion: bool) {
        self.needs_srgb_output_conversion = if needs_conversion { 1 } else { 0 };
    }
}

pub struct TopologyRenderPipelines {
    pub node_pipeline: RenderPipeline,
    pub connection_pipeline: RenderPipeline,
    pub grid_pipeline: RenderPipeline,
    pub arrow_pipeline: RenderPipeline,
    pub uniform_buffer: Buffer,
    pub uniform_bind_group_layout: BindGroupLayout,
    pub node_storage_bind_group_layout: BindGroupLayout,
    pub connection_storage_bind_group_layout: BindGroupLayout,
    pub bind_group: BindGroup,
    pub node_mesh_vertex_buffer: Buffer,
    pub node_mesh_index_buffer: Buffer,
    pub connection_vertex_buffer: Buffer,
    pub connection_index_buffer: Buffer,
    pub node_instance_buffer: Buffer,
    pub connection_instance_buffer: Buffer,
    pub arrow_vertex_buffer: Buffer,
    pub arrow_instance_buffer: Buffer,
    pub grid_vertex_buffer: Buffer,
    pub grid_index_buffer: Buffer,
}

impl TopologyRenderPipelines {
    pub fn new(device: &Device, config: &SurfaceConfiguration, shaders: &ShaderLibrary) -> Self {
        // Create uniform buffer
        let uniform_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Uniform Buffer"),
            size: std::mem::size_of::<Uniforms>() as BufferAddress,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create uniform bind group layout (group 0)
        let uniform_bind_group_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Uniform Bind Group Layout"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX | ShaderStages::FRAGMENT,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: Some(std::num::NonZeroU64::new(
                            std::mem::size_of::<Uniforms>() as BufferAddress
                        ).unwrap()),
                    },
                    count: None,
                },
            ],
        });

        // Create storage buffer bind group layout for nodes (group 1)
        let node_storage_bind_group_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Node Storage Bind Group Layout"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        // Create storage buffer bind group layout for connections (group 1)
        let connection_storage_bind_group_layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: Some("Connection Storage Bind Group Layout"),
            entries: &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });

        // Create uniform bind group
        let bind_group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("Uniform Bind Group"),
            layout: &uniform_bind_group_layout,
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: uniform_buffer.as_entire_binding(),
                },
            ],
        });

        // Create node mesh buffers
        let node_mesh_vertex_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("Node Mesh Vertex Buffer"),
            contents: bytemuck::cast_slice(NODE_MESH_VERTICES),
            usage: BufferUsages::VERTEX,
        });

        let node_mesh_index_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("Node Mesh Index Buffer"),
            contents: bytemuck::cast_slice(NODE_MESH_INDICES),
            usage: BufferUsages::INDEX,
        });

        // Create connection vertex buffer
        let connection_vertex_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("Connection Vertex Buffer"),
            contents: bytemuck::cast_slice(CONNECTION_VERTICES),
            usage: BufferUsages::VERTEX,
        });

        // Create connection index buffer
        let connection_index_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("Connection Index Buffer"),
            contents: bytemuck::cast_slice(CONNECTION_INDICES),
            usage: BufferUsages::INDEX,
        });

        // Create instance buffers (will be updated dynamically)
        let node_instance_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Node Instance Buffer"),
            size: (std::mem::size_of::<NodeVertex>() * MAX_NODES) as BufferAddress,
            usage: BufferUsages::VERTEX | BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let connection_instance_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Connection Instance Buffer"),
            size: (std::mem::size_of::<ConnectionVertex>() * MAX_CONNECTIONS) as BufferAddress,
            usage: BufferUsages::VERTEX | BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        // Create grid buffers (will be populated with grid lines)
        let grid_vertices = Self::generate_grid_vertices();
        let grid_indices = Self::generate_grid_indices();

        let grid_vertex_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("Grid Vertex Buffer"),
            contents: bytemuck::cast_slice(&grid_vertices),
            usage: BufferUsages::VERTEX,
        });

        let grid_index_buffer = device.create_buffer_init(&BufferInitDescriptor {
            label: Some("Grid Index Buffer"),
            contents: bytemuck::cast_slice(&grid_indices),
            usage: BufferUsages::INDEX,
        });

        // Create pipelines
        let node_pipeline = Self::create_node_pipeline(
            device,
            config,
            &shaders.node_shader,
            &uniform_bind_group_layout,
            &node_storage_bind_group_layout,
        );

        let connection_pipeline = Self::create_connection_pipeline(
            device,
            config,
            &shaders.connection_shader,
            &uniform_bind_group_layout,
            &connection_storage_bind_group_layout,
        );

        let grid_pipeline = Self::create_grid_pipeline(
            device,
            config,
            &shaders.grid_shader,
            &uniform_bind_group_layout,
        );

        let arrow_pipeline = Self::create_arrow_pipeline(
            device,
            config,
            &shaders.arrow_shader,
            &uniform_bind_group_layout,
        );

        // Create arrow buffers with dynamic sizing based on configuration
        let arrow_config = get_arrow_config();
        let arrow_vertex_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Arrow Vertex Buffer"),
            size: (std::mem::size_of::<ArrowVertex>() * arrow_config.max_arrows * 3) as BufferAddress, // 3 vertices per arrow
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let arrow_instance_buffer = device.create_buffer(&BufferDescriptor {
            label: Some("Arrow Instance Buffer"),
            size: (std::mem::size_of::<ArrowInstance>() * arrow_config.max_arrows) as BufferAddress,
            usage: BufferUsages::VERTEX | BufferUsages::STORAGE | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        Self {
            node_pipeline,
            connection_pipeline,
            grid_pipeline,
            arrow_pipeline,
            uniform_buffer,
            uniform_bind_group_layout,
            node_storage_bind_group_layout,
            connection_storage_bind_group_layout,
            bind_group,
            node_mesh_vertex_buffer,
            node_mesh_index_buffer,
            connection_vertex_buffer,
            connection_index_buffer,
            node_instance_buffer,
            connection_instance_buffer,
            arrow_vertex_buffer,
            arrow_instance_buffer,
            grid_vertex_buffer,
            grid_index_buffer,
        }
    }

    fn create_node_pipeline(
        device: &Device,
        config: &SurfaceConfiguration,
        shader: &ShaderModule,
        uniform_bind_group_layout: &BindGroupLayout,
        storage_bind_group_layout: &BindGroupLayout,
    ) -> RenderPipeline {
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Node Pipeline Layout"),
            bind_group_layouts: &[uniform_bind_group_layout, storage_bind_group_layout],
            push_constant_ranges: &[],
        });

        let vertex_buffers = vec![
            NODE_MESH_VERTEX_BUFFER_LAYOUT.clone(),
            NodeVertex::desc(),
        ];

        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Node Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: shader,
                entry_point: Some("vs_node"),
                buffers: &vertex_buffers,
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: shader,
                entry_point: Some("fs_node"),
                targets: &[Some(ColorTargetState {
                    format: config.format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: FrontFace::Ccw,
                cull_mode: Some(Face::Back),
                polygon_mode: PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: CompareFunction::LessEqual,
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        })
    }

    fn create_connection_pipeline(
        device: &Device,
        config: &SurfaceConfiguration,
        shader: &ShaderModule,
        uniform_bind_group_layout: &BindGroupLayout,
        storage_bind_group_layout: &BindGroupLayout,
    ) -> RenderPipeline {
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Connection Pipeline Layout"),
            bind_group_layouts: &[uniform_bind_group_layout, storage_bind_group_layout],
            push_constant_ranges: &[],
        });

        let vertex_buffers = vec![
            CONNECTION_VERTEX_BUFFER_LAYOUT.clone(), // Use connection-specific layout
            ConnectionVertex::desc(),
        ];

        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Connection Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: shader,
                entry_point: Some("vs_connection"),
                buffers: &vertex_buffers,
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: shader,
                entry_point: Some("fs_connection"),
                targets: &[Some(ColorTargetState {
                    format: config.format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: CompareFunction::LessEqual,
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        })
    }

    fn create_grid_pipeline(
        device: &Device,
        config: &SurfaceConfiguration,
        shader: &ShaderModule,
        uniform_bind_group_layout: &BindGroupLayout,
    ) -> RenderPipeline {
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Grid Pipeline Layout"),
            bind_group_layouts: &[uniform_bind_group_layout],
            push_constant_ranges: &[],
        });

        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Grid Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: shader,
                entry_point: Some("vs_grid"),
                buffers: &[GridVertex::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: shader,
                entry_point: Some("fs_grid"),
                targets: &[Some(ColorTargetState {
                    format: config.format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState {
                topology: PrimitiveTopology::LineList,
                strip_index_format: None,
                front_face: FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: false, // Grid should be in background
                depth_compare: CompareFunction::LessEqual,
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        })
    }

    fn generate_grid_vertices() -> Vec<GridVertex> {
        let mut vertices = Vec::new();
        let grid_config = get_grid_config();
        let color_theme = get_color_theme();

        // Generate vertical lines
        for x in (-grid_config.range as i32..=grid_config.range as i32).step_by(grid_config.small_step as usize) {
            let grid_type = if x % grid_config.large_step as i32 == 0 { 1 } else { 0 };
            let color = color_theme.get_grid_color(grid_type);
            vertices.push(GridVertex::new(x as f32, -grid_config.range, color, grid_type));
            vertices.push(GridVertex::new(x as f32, grid_config.range, color, grid_type));
        }

        // Generate horizontal lines
        for y in (-grid_config.range as i32..=grid_config.range as i32).step_by(grid_config.small_step as usize) {
            let grid_type = if y % grid_config.large_step as i32 == 0 { 1 } else { 0 };
            let color = color_theme.get_grid_color(grid_type);
            vertices.push(GridVertex::new(-grid_config.range, y as f32, color, grid_type));
            vertices.push(GridVertex::new(grid_config.range, y as f32, color, grid_type));
        }

        vertices
    }

    fn generate_grid_indices() -> Vec<u16> {
        let mut indices = Vec::new();
        let grid_config = get_grid_config();
        let num_lines_per_direction = grid_config.lines_per_direction() as u16;
        let total_lines = num_lines_per_direction * 2; // Vertical + horizontal

        for i in 0..total_lines {
            // Each line has 2 vertices
            indices.push(i * 2);
            indices.push(i * 2 + 1);
        }

        indices
    }

    pub fn update_uniforms(&self, queue: &Queue, uniforms: &Uniforms) {
        queue.write_buffer(&self.uniform_buffer, 0, bytemuck::cast_slice(&[*uniforms]));
    }

    pub fn update_node_instances(&self, queue: &Queue, nodes: &[NodeVertex]) {
        if !nodes.is_empty() {
            queue.write_buffer(&self.node_instance_buffer, 0, bytemuck::cast_slice(nodes));
        }
    }

    pub fn update_connection_instances(&self, queue: &Queue, connections: &[ConnectionVertex]) {
        if !connections.is_empty() {
            queue.write_buffer(&self.connection_instance_buffer, 0, bytemuck::cast_slice(connections));
        }
    }

    pub fn update_arrow_vertices(&self, queue: &Queue, arrow_vertices: &[ArrowVertex]) {
        if !arrow_vertices.is_empty() {
            queue.write_buffer(&self.arrow_vertex_buffer, 0, bytemuck::cast_slice(arrow_vertices));
        }
    }

    fn create_arrow_pipeline(
        device: &Device,
        config: &SurfaceConfiguration,
        shader: &ShaderModule,
        uniform_bind_group_layout: &BindGroupLayout,
    ) -> RenderPipeline {
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("Arrow Pipeline Layout"),
            bind_group_layouts: &[uniform_bind_group_layout],
            push_constant_ranges: &[],
        });

        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Arrow Pipeline"),
            layout: Some(&pipeline_layout),
            vertex: VertexState {
                module: shader,
                entry_point: Some("vs_arrow"),
                buffers: &[ArrowVertex::desc()],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: shader,
                entry_point: Some("fs_arrow"),
                targets: &[Some(ColorTargetState {
                    format: config.format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState {
                topology: PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: FrontFace::Ccw,
                cull_mode: Some(Face::Back),
                polygon_mode: PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: CompareFunction::LessEqual,
                stencil: StencilState::default(),
                bias: DepthBiasState::default(),
            }),
            multisample: MultisampleState {
                count: 1,
                mask: !0,
                alpha_to_coverage_enabled: false,
            },
            multiview: None,
            cache: None,
        })
    }
}

// Helper trait for buffer initialization
trait DeviceExt {
    fn create_buffer_init(&self, desc: &BufferInitDescriptor) -> Buffer;
}

impl DeviceExt for wgpu::Device {
    fn create_buffer_init(&self, desc: &BufferInitDescriptor) -> Buffer {
        let buffer = self.create_buffer(&BufferDescriptor {
            label: desc.label,
            size: desc.contents.len() as BufferAddress,
            usage: desc.usage,
            mapped_at_creation: true,
        });

        buffer.slice(..).get_mapped_range_mut().copy_from_slice(desc.contents);
        buffer.unmap();
        buffer
    }
}

pub struct BufferInitDescriptor<'a> {
    pub label: Option<&'a str>,
    pub contents: &'a [u8],
    pub usage: BufferUsages,
}