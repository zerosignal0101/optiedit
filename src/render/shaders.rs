// Shader management system for WebGPU topology rendering
// This module embeds WGSL shaders using include_str! for WASM compatibility

// Shader compilation helper
pub struct ShaderLibrary {
    pub node_shader: wgpu::ShaderModule,
    pub connection_shader: wgpu::ShaderModule,
    pub grid_shader: wgpu::ShaderModule,
    pub arrow_shader: wgpu::ShaderModule,
}

impl ShaderLibrary {
    pub fn new(device: &wgpu::Device) -> Self {
        // Create shaders from embedded source code using include_str!
        let node_shader = Self::create_shader(device, include_str!("../../assets/shaders/node.wgsl"), "Node Shader");
        let connection_shader = Self::create_shader(device, include_str!("../../assets/shaders/connection.wgsl"), "Connection Shader");
        let grid_shader = Self::create_shader(device, include_str!("../../assets/shaders/grid.wgsl"), "Grid Shader");
        let arrow_shader = Self::create_shader(device, include_str!("../../assets/shaders/arrow.wgsl"), "Arrow Shader");

        Self {
            node_shader,
            connection_shader,
            grid_shader,
            arrow_shader,
        }
    }

    fn create_shader(device: &wgpu::Device, source: &str, label: &str) -> wgpu::ShaderModule {
        let shader_desc = wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        };

        device.create_shader_module(shader_desc)
    }
}