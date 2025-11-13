// Vertex data structures for network topology rendering
// This module contains vertex formats for nodes, connections, and grid

use bytemuck::{Pod, Zeroable};
use bevy_color::{Color, ColorToComponents};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct NodeVertex {
    pub position: [f32; 2],     // World position (x, y)
    pub size: [f32; 2],         // Width and height
    pub color: [f32; 4],        // RGBA color
    pub node_type: u32,         // Node type enum value
    pub state: u32,             // Node state (normal, hover, selected)
    pub border_width: f32,      // Border width in pixels
    pub z_index: u32,           // Rendering order
}

impl NodeVertex {
    pub fn new(
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        color: Color,
        node_type: u32,
        state: u32,
        border_width: f32,
        z_index: u32,
    ) -> Self {
        let color: [f32; 4] = bevy_color::LinearRgba::from(color).to_f32_array();
        Self {
            position: [x, y],
            size: [width, height],
            color,
            node_type,
            state,
            border_width,
            z_index,
        }
    }

    pub fn desc<'a>() -> wgpu::VertexBufferLayout<'a> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<NodeVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Instance, // Instance data
            attributes: &[
                // Position - start from location 1 to avoid conflict with mesh vertices
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Size
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Color
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2) as wgpu::BufferAddress,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // Node type
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2 + std::mem::size_of::<[f32; 4]>()) as wgpu::BufferAddress,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Uint32,
                },
                // State
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2 + std::mem::size_of::<[f32; 4]>() + std::mem::size_of::<u32>()) as wgpu::BufferAddress,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Uint32,
                },
                // Border width
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2 + std::mem::size_of::<[f32; 4]>() + std::mem::size_of::<u32>() * 2) as wgpu::BufferAddress,
                    shader_location: 6,
                    format: wgpu::VertexFormat::Float32,
                },
                // Z index
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() * 2 + std::mem::size_of::<[f32; 4]>() + std::mem::size_of::<u32>() * 2 + std::mem::size_of::<f32>()) as wgpu::BufferAddress,
                    shader_location: 7,
                    format: wgpu::VertexFormat::Uint32,
                },
            ],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct ConnectionVertex {
    pub start_pos: [f32; 2],   // Start position (x, y) - offset 0, 8 bytes
    pub end_pos: [f32; 2],     // End position (x, y) - offset 8, 8 bytes
    pub color: [f32; 4],       // RGBA color - offset 16, 16 bytes
    pub width: f32,            // Line width in pixels - offset 32, 4 bytes
    pub state: u32,            // Connection state (normal, selected) - offset 36, 4 bytes
    pub _padding: [u32; 2],    // Padding to ensure 16-byte alignment - offset 40, 8 bytes
}

impl ConnectionVertex {
    pub fn new(
        start_x: f32,
        start_y: f32,
        end_x: f32,
        end_y: f32,
        color: Color,
        width: f32,
        state: u32,
    ) -> Self {
        let color: [f32; 4] = bevy_color::LinearRgba::from(color).to_f32_array();
        Self {
            start_pos: [start_x, start_y],
            end_pos: [end_x, end_y],
            color,
            width,
            state,
            _padding: [0, 0], // Initialize padding to zero
        }
    }

    pub fn desc<'a>() -> wgpu::VertexBufferLayout<'a> {
        const START_POS_SIZE: usize = std::mem::size_of::<[f32; 2]>();
        const COLOR_SIZE: usize = std::mem::size_of::<[f32; 4]>();
        const SCALAR_SIZE: usize = std::mem::size_of::<f32>();
        const ARRAY_STRIDE: wgpu::BufferAddress = std::mem::size_of::<ConnectionVertex>() as wgpu::BufferAddress;

        wgpu::VertexBufferLayout {
            array_stride: ARRAY_STRIDE,
            step_mode: wgpu::VertexStepMode::Instance, // Instance data
            attributes: &[
                // Start position - start from location 1 to avoid conflict with line vertices
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // End position
                wgpu::VertexAttribute {
                    offset: START_POS_SIZE as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Color
                wgpu::VertexAttribute {
                    offset: (START_POS_SIZE * 2) as wgpu::BufferAddress,
                    shader_location: 3,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // Width
                wgpu::VertexAttribute {
                    offset: (START_POS_SIZE * 2 + COLOR_SIZE) as wgpu::BufferAddress,
                    shader_location: 4,
                    format: wgpu::VertexFormat::Float32,
                },
                // State
                wgpu::VertexAttribute {
                    offset: (START_POS_SIZE * 2 + COLOR_SIZE + SCALAR_SIZE) as wgpu::BufferAddress,
                    shader_location: 5,
                    format: wgpu::VertexFormat::Uint32,
                },
                // Note: _padding field is not exposed to shaders (common practice for alignment)
            ],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct GridVertex {
    pub position: [f32; 2],     // Vertex position
    pub color: [f32; 4],        // RGBA color
    pub grid_type: u32,         // Grid type (small: 0, large: 1)
}

impl GridVertex {
    pub fn new(x: f32, y: f32, color: Color, grid_type: u32) -> Self {
        let color: [f32; 4] = bevy_color::LinearRgba::from(color).to_f32_array();
        Self {
            position: [x, y],
            color,
            grid_type,
        }
    }

    pub fn desc<'a>() -> wgpu::VertexBufferLayout<'a> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<GridVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex, // Per-vertex data
            attributes: &[
                // Position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Color
                wgpu::VertexAttribute {
                    offset: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // Grid type
                wgpu::VertexAttribute {
                    offset: (std::mem::size_of::<[f32; 2]>() + std::mem::size_of::<[f32; 4]>()) as wgpu::BufferAddress,
                    shader_location: 2,
                    format: wgpu::VertexFormat::Uint32,
                },
            ],
        }
    }
}

// Base mesh vertices for rendering primitives
pub const NODE_MESH_VERTICES: &[f32] = &[
    // Rectangle mesh (centered at origin, size 2.0 x 2.0)
    -1.0, -1.0,  // bottom left
     1.0, -1.0,  // bottom right
     1.0,  1.0,  // top right
    -1.0,  1.0,  // top left
];

pub const NODE_MESH_INDICES: &[u16] = &[
    0, 1, 2,  // first triangle
    2, 3, 0,  // second triangle
];

// Connection quad vertices for wide line rendering
// Each vertex represents (position_along_line, position_perpendicular)
// position_along_line: 0.0 = start, 1.0 = end
// position_perpendicular: -0.5 = one side, 0.5 = other side
pub const CONNECTION_VERTICES: &[f32] = &[
    // First quad vertex: start, -0.5 (one side of line at start)
    0.0, -0.5,
    // Second quad vertex: start, 0.5 (other side of line at start)
    0.0,  0.5,
    // Third quad vertex: end, -0.5 (one side of line at end)
    1.0, -0.5,
    // Fourth quad vertex: end, 0.5 (other side of line at end)
    1.0,  0.5,
];

pub const CONNECTION_INDICES: &[u16] = &[
    0, 1, 2,  // First triangle
    2, 1, 3,  // Second triangle
];

pub const NODE_MESH_VERTEX_BUFFER_LAYOUT: wgpu::VertexBufferLayout<'_> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &[
        wgpu::VertexAttribute {
            offset: 0,
            shader_location: 0,
            format: wgpu::VertexFormat::Float32x2,
        },
    ],
};

pub const CONNECTION_VERTEX_BUFFER_LAYOUT: wgpu::VertexBufferLayout<'_> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<[f32; 2]>() as wgpu::BufferAddress,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &[
        wgpu::VertexAttribute {
            offset: 0,
            shader_location: 0,
            format: wgpu::VertexFormat::Float32x2,
        },
    ],
};

// Constants for rendering
pub const MAX_NODES: usize = 2000;
pub const MAX_CONNECTIONS: usize = 5000;
