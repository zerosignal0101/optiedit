use std::time::Duration;
use std::sync::Arc;
use log::debug;
use winit::{
    event::*,
    window::Window,
};
use instant::Instant;
use glam::Vec2;
use wgpu::util::DeviceExt;


use crate::camera::Camera;
use crate::scene::renderer::TopologyRenderer;
use crate::scene::network::FullTopologyData;
use crate::config::init_config;


pub struct State {
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub is_surface_configured: bool,

    pub camera: Camera,
    pub camera_needs_update: bool,

    // Depth texture
    pub depth_texture: crate::texture::Texture,

    // Topology renderer (now includes text system)
    pub topology_renderer: TopologyRenderer,

    pub mouse_current_pos_screen: Vec2,
    pub is_mouse_left_pressed: bool,

    pub last_frame_instant: instant::Instant,
    pub frame_count_in_second: u32,
    pub current_fps: u32,
}

impl State {
    // Now takes Arc<Window> for setup, doesn't store it.
    pub async fn new(window_arc: Arc<Window>) -> anyhow::Result<State> {
        // Initialize global configuration
        init_config(crate::config::AppConfig::default());

        let size = window_arc.inner_size();

        let gpu = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            #[cfg(not(target_arch = "wasm32"))]
            backends: wgpu::Backends::PRIMARY,
            #[cfg(target_arch = "wasm32")]
            backends: wgpu::Backends::BROWSER_WEBGPU,
            ..Default::default()
        });

        // Surface itself is !Send on WASM due to HtmlCanvasElement
        let surface = gpu.create_surface(window_arc).unwrap();

        let adapter = gpu
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::default(),
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .unwrap();
        let adapter_info = adapter.get_info();

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: None,
                required_features: wgpu::Features::empty(),
                experimental_features: wgpu::ExperimentalFeatures::disabled(),
                required_limits: wgpu::Limits::default(),
                memory_hints: Default::default(),
                trace: wgpu::Trace::Off,
            })
            .await
            .unwrap();

        let surface_caps = surface.get_capabilities(&adapter);
        let texture_format = surface_caps.formats
            .iter()
            .copied()
            .find(|f| f.is_srgb())
            .unwrap_or_else(|| {
                log::warn!("No sRGB surface format found, falling back to {:?}", surface_caps.formats[0]);
                surface_caps.formats[0]
            });

        // 确定是否需要着色器进行 sRGB 输出转换
        let needs_shader_srgb_output_conversion = !texture_format.is_srgb();

        log::info!(
            "Using {} ({:?}, Target Format: {:?}), Needs Shader sRGB Output Conversion: {}",
            adapter_info.name,
            adapter_info.backend,
            texture_format,
            needs_shader_srgb_output_conversion
        );

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format: texture_format,
            width: size.width,
            height: size.height,
            present_mode: surface_caps.present_modes[0],
            alpha_mode: surface_caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        #[allow(unused_mut)]
        let mut camera = Camera::new(size.width, size.height);

        // Set initial camera to show our test data (range: -200 to 200)
        camera.zoom = 0.01;  // Zoom out to see the full test area
        camera.position = glam::Vec2::new(0.0, 0.0);  // Center on origin

        let depth_texture = crate::texture::Texture::create_depth_texture(&device, &config, "depth_texture");

        // Create topology renderer
        let mut topology_renderer = TopologyRenderer::new(&device, &queue, &config, needs_shader_srgb_output_conversion);

        // Load sample topology directly for text performance testing
        debug!("Loading sample topology for text performance testing...");
        let sample_json = include_str!("../assets/data/pan_europe_network.json");
        let topology: FullTopologyData = serde_json::from_str(sample_json).expect("Failed to parse sample topology");
        topology_renderer.load_topology(topology, &device);

        // Start with empty topology
        debug!("Starting topology renderer...");

        Ok( Self {
            surface, device, queue, config, is_surface_configured: false,
            camera, camera_needs_update: true,
            depth_texture,
            topology_renderer,
            mouse_current_pos_screen: Vec2::ZERO, is_mouse_left_pressed: false,
            last_frame_instant: Instant::now(), frame_count_in_second: 0, current_fps: 0,
        })
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width > 0 && height > 0 {
            log::info!("Resize {}, {}", width, height);
            self.config.width = width;
            self.config.height = height;
            self.surface.configure(&self.device, &self.config);
            self.depth_texture = crate::texture::Texture::create_depth_texture(&self.device, &self.config, "depth_texture");

            self.camera.update_aspect_ratio(width, height);
            self.camera_needs_update = true;

            // Update topology renderer (includes text system)
            self.topology_renderer.update_screen_size(width as f32, height as f32);

            // Update text system resolution
            self.topology_renderer.update_text_resolution(width, height, &self.queue);
            self.is_surface_configured = true;
            // No request_redraw here, it's App's responsibility
        }
    }

    pub fn load_topology_data(&mut self, topology_json: &str) -> anyhow::Result<()> {
        let topology: FullTopologyData = serde_json::from_str(topology_json)?;
        self.topology_renderer.load_topology(topology, &self.device);
        Ok(())
    }

    pub fn load_sample_topology(&mut self) -> anyhow::Result<()> {
        // Load the sample pan_europe_network.json
        let sample_json = include_str!("../assets/data/pan_europe_network.json");
        self.load_topology_data(sample_json)
    }

    pub fn load_test_topology(&mut self) -> anyhow::Result<()> {
        // Create test connections with directional arrows for testing
        self.topology_renderer.create_test_connections(&self.device);
        Ok(())
    }

    // New function: arrow-only rendering test
    pub fn load_arrow_test(&mut self) -> anyhow::Result<()> {
        // Create standalone arrows for rendering testing
        self.topology_renderer.create_arrow_rendering_test(&self.device);
        Ok(())
    }

    pub fn update(&mut self, dt: Duration) -> bool {
        let mut needs_redraw = false;

        if self.camera_needs_update {
            self.camera_needs_update = false;
            needs_redraw = true;
        }

        needs_redraw
    }
}
