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
    pub start_pos: [f32; 2],
    pub end_pos: [f32; 2],
    pub color: [f32; 4],
    pub width: f32,
    pub state: u32,
    pub _padding: [u32; 2],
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

    pub fn with_direction(
        start_x: f32,
        start_y: f32,
        end_x: f32,
        end_y: f32,
        color: Color,
        width: f32,
        state: u32,
        connection_type: u32,
        arrow_size: f32,
    ) -> Self {
        let color: [f32; 4] = bevy_color::LinearRgba::from(color).to_f32_array();
        Self {
            start_pos: [start_x, start_y],
            end_pos: [end_x, end_y],
            color,
            width,
            state,
            _padding: [connection_type, arrow_size as u32], // Use padding fields for connection data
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
// Note: MAX_ARROWS is now configurable via ArrowConfig in config.rs

// Arrow rendering vertex types for independent arrow rendering system

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct ArrowVertex {
    pub position: [f32; 2],        // Arrow triangle vertex position
    _padding1: u32,                // Padding for 16-byte alignment
    _padding2: u32,                // Padding for 16-byte alignment
    pub color: [f32; 4],           // Arrow color (RGBA) - now 16-byte aligned at offset 16
    pub arrow_data: [f32; 2],      // [connection_id, arrow_type] where arrow_type: 0=start, 1=end, 2=both
    _padding3: [u32; 2],           // Padding to make total size 16-byte aligned (48 bytes total)
}

impl ArrowVertex {
    pub fn new(x: f32, y: f32, color: Color, connection_id: u32, arrow_type: u32) -> Self {
        let color: [f32; 4] = bevy_color::LinearRgba::from(color).to_f32_array();
        Self {
            position: [x, y],
            _padding1: 0,
            _padding2: 0,
            color,
            arrow_data: [connection_id as f32, arrow_type as f32],
            _padding3: [0, 0],
        }
    }

    pub fn desc<'a>() -> wgpu::VertexBufferLayout<'a> {
        wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ArrowVertex>() as wgpu::BufferAddress,
            step_mode: wgpu::VertexStepMode::Vertex, // Each vertex is unique
            attributes: &[
                // Position
                wgpu::VertexAttribute {
                    offset: 0,
                    shader_location: 0,
                    format: wgpu::VertexFormat::Float32x2,
                },
                // Color (now at offset 16 due to padding)
                wgpu::VertexAttribute {
                    offset: 16, // position(8) + padding1(4) + padding2(4) = 16
                    shader_location: 1,
                    format: wgpu::VertexFormat::Float32x4,
                },
                // Arrow data (at offset 32)
                wgpu::VertexAttribute {
                    offset: 32, // color(16) = 32
                    shader_location: 2,
                    format: wgpu::VertexFormat::Float32x2,
                },
            ],
        }
    }
}

// Arrow instance data for storage buffer (similar to ConnectionVertex but arrow-specific)
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct ArrowInstance {
    pub tip_position: [f32; 2],    // Arrow tip position (on node edge)
    pub base_position: [f32; 2],   // Arrow base position (slightly away from node)
    pub direction: [f32; 2],       // Normalized direction vector
    pub color: [f32; 4],           // Arrow color
    pub width: f32,                // Arrow base width
    pub connection_id: u32,        // Associated connection ID
    pub arrow_type: u32,           // Arrow type: 0=start, 1=end, 2=both
    _padding: u32,                 // Padding for 16-byte alignment
}

impl ArrowInstance {
    pub fn new(
        tip_x: f32,
        tip_y: f32,
        base_x: f32,
        base_y: f32,
        color: Color,
        width: f32,
        connection_id: u32,
        arrow_type: u32,
    ) -> Self {
        let color: [f32; 4] = bevy_color::LinearRgba::from(color).to_f32_array();
        let tip = [tip_x, tip_y];
        let base = [base_x, base_y];
        let direction = [
            tip_x - base_x,
            tip_y - base_y,
        ];
        let dir_length = (direction[0] * direction[0] + direction[1] * direction[1]).sqrt();
        let normalized_dir = if dir_length > 0.0 {
            [direction[0] / dir_length, direction[1] / dir_length]
        } else {
            [0.0, 0.0]
        };


        Self {
            tip_position: tip,
            base_position: base,
            direction: normalized_dir,
            color,
            width,
            connection_id,
            arrow_type,
            _padding: 0,
        }
    }

    // Generate triangle vertices for this arrow instance
    pub fn generate_vertices(&self) -> [ArrowVertex; 3] {
        // The tip_position and base_position are already correctly calculated
        // by arrow_positioning.rs. We just need to create the triangle vertices.

        // Calculate perpendicular vector to the arrow direction for width
        let perp = [-self.direction[1], self.direction[0]];

        // Arrow triangle vertices
        // 1. Tip point - exactly at the calculated tip position
        let v1 = ArrowVertex::new(
            self.tip_position[0],
            self.tip_position[1],
            bevy_color::Color::srgb(self.color[0], self.color[1], self.color[2]),
            self.connection_id,
            self.arrow_type,
        );

        // 2. Base left corner - base position shifted perpendicular by half width
        let half_width = self.width * 0.5;
        let v2 = ArrowVertex::new(
            self.base_position[0] + perp[0] * half_width,
            self.base_position[1] + perp[1] * half_width,
            bevy_color::Color::srgb(self.color[0], self.color[1], self.color[2]),
            self.connection_id,
            self.arrow_type,
        );

        // 3. Base right corner - base position shifted perpendicular by half width in opposite direction
        let v3 = ArrowVertex::new(
            self.base_position[0] - perp[0] * half_width,
            self.base_position[1] - perp[1] * half_width,
            bevy_color::Color::srgb(self.color[0], self.color[1], self.color[2]),
            self.connection_id,
            self.arrow_type,
        );

        [v1, v2, v3]
    }
}
