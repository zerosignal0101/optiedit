// Shader management system for WebGPU topology rendering
// This module loads WGSL shaders from external files

// Shader compilation helper
pub struct ShaderLibrary {
    pub node_shader: wgpu::ShaderModule,
    pub connection_shader: wgpu::ShaderModule,
    pub grid_shader: wgpu::ShaderModule,
}

impl ShaderLibrary {
    pub fn new(device: &wgpu::Device) -> Self {
        // Load shaders from external WGSL files
        let node_shader = Self::load_shader(device, "assets/shaders/node.wgsl", "Node Shader");
        let connection_shader = Self::load_shader(device, "assets/shaders/connection.wgsl", "Connection Shader");
        let grid_shader = Self::load_shader(device, "assets/shaders/grid.wgsl", "Grid Shader");

        Self {
            node_shader,
            connection_shader,
            grid_shader,
        }
    }

    fn load_shader(device: &wgpu::Device, path: &str, label: &str) -> wgpu::ShaderModule {
        // Load WGSL shader from file
        let shader_source = std::fs::read_to_string(path)
            .unwrap_or_else(|_| panic!("Failed to load shader file: {}", path));

        let shader_desc = wgpu::ShaderModuleDescriptor {
            label: Some(label),
            source: wgpu::ShaderSource::Wgsl(shader_source.into()),
        };

        device.create_shader_module(shader_desc)
    }
}