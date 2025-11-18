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
use crate::scene::element::ElementData;
use crate::scene::connection::ConnectionData;
use crate::config::init_config;
use crate::interaction::{InteractionManager, ElementType};
use crate::interaction::mouse_handler::MouseHandler;
use crate::interaction::keyboard_handler::KeyboardHandler;
use crate::interaction::selection::{SelectionState, SelectionMode};


pub struct State {
    pub surface: wgpu::Surface<'static>,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub config: wgpu::SurfaceConfiguration,
    pub is_surface_configured: bool,

    pub camera: Camera,
    pub camera_needs_update: bool,

    // Application start time for correct time calculations
    pub start_time: instant::Instant,

    // Depth texture
    pub depth_texture: crate::texture::Texture,

    // Topology renderer (now includes text system)
    pub topology_renderer: TopologyRenderer,

    // Interaction System
    pub interaction_manager: InteractionManager,
    pub mouse_handler: MouseHandler,
    pub keyboard_handler: KeyboardHandler,
    pub selection_state: SelectionState,

    // Legacy mouse state (will be migrated to interaction_manager)
    pub mouse_current_pos_screen: Vec2,
    pub is_mouse_left_pressed: bool,

    // Drag state for smooth movement
    pub last_drag_world_pos: Option<Vec2>,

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
        let sample_json = include_str!("../assets/data/example_test_network.json");
        let topology: FullTopologyData = serde_json::from_str(sample_json).expect("Failed to parse sample topology");
        topology_renderer.load_topology(topology, &device);

        // Start with empty topology
        debug!("Starting topology renderer...");

        // Initialize interaction system
        let interaction_manager = InteractionManager::new();
        let mouse_handler = MouseHandler::new();
        let keyboard_handler = KeyboardHandler::new();
        let selection_state = SelectionState::new();

        Ok(Self {
            surface, device, queue, config, is_surface_configured: false,
            camera, camera_needs_update: true,
            start_time: Instant::now(), // Record application start time
            depth_texture,
            topology_renderer,
            interaction_manager,
            mouse_handler,
            keyboard_handler,
            selection_state,
            mouse_current_pos_screen: Vec2::ZERO, is_mouse_left_pressed: false,
            last_drag_world_pos: None,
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

    // Interaction system methods
    pub fn handle_mouse_input(&mut self, button: winit::event::MouseButton, state: winit::event::ElementState) -> Vec<crate::interaction::mouse_handler::MouseEvent> {
        debug!("APP_STATE: handle_mouse_input called with button={:?}, state={:?}", button, state);
        let screen_pos = self.mouse_current_pos_screen;
        let world_pos = self.camera.screen_to_world(screen_pos);

        // Update interaction manager
        self.interaction_manager.update_mouse_position(screen_pos, world_pos);

        // Get current topology data for hit testing
        let elements = self.get_current_elements();
        let connections = self.get_current_connections();

        // Update interaction manager state first
        self.interaction_manager.handle_mouse_input(button, state.is_pressed());

        // Handle mouse input through mouse handler
        let events = self.mouse_handler.handle_mouse_input(
            button,
            state,
            &mut self.interaction_manager,
            &self.camera,
            &elements,
            &connections,
        );

        // Process mouse events for selection
        let selection_changes = crate::interaction::mouse_handler::MouseHandler::process_mouse_events(
            &events,
            &mut self.selection_state,
            &mut self.interaction_manager,
            &mut self.mouse_handler,
        );

        // Handle selection changes
        self.process_selection_changes(selection_changes);

        // Handle drag start
        if button == winit::event::MouseButton::Left && state == winit::event::ElementState::Pressed {
            if self.interaction_manager.mode == crate::interaction::InteractionMode::Dragging {
                log::info!("Drag started with {} elements", self.interaction_manager.dragged_elements.len());
            }
        }

        events
    }

    pub fn handle_mouse_move(&mut self, screen_pos: Vec2) -> Vec<crate::interaction::mouse_handler::MouseEvent> {
        // debug!("APP_STATE: handle_mouse_move called at ({:.1}, {:.1})", screen_pos.x, screen_pos.y);
        let world_pos = self.camera.screen_to_world(screen_pos);

        // Update interaction manager
        self.interaction_manager.update_mouse_position(screen_pos, world_pos);

        // Get current topology data for hit testing
        let elements = self.get_current_elements();
        let connections = self.get_current_connections();

        // Handle mouse move through mouse handler
        let events = self.mouse_handler.handle_mouse_move(
            &mut self.interaction_manager,
            &self.camera,
            &elements,
            &connections,
        );

        // Process mouse events (including DragStart to populate dragged_elements)
        let selection_changes = crate::interaction::mouse_handler::MouseHandler::process_mouse_events(
            &events,
            &mut self.selection_state,
            &mut self.interaction_manager,
            &mut self.mouse_handler,
        );

        // Handle selection changes
        self.process_selection_changes(selection_changes);

        // Handle dragging - update node positions
        if self.interaction_manager.mode == crate::interaction::InteractionMode::Dragging {
            // Initialize last_drag_world_pos if this is the start of dragging
            if self.last_drag_world_pos.is_none() {
                self.last_drag_world_pos = Some(world_pos);
                debug!("Initialized drag position at ({:.1}, {:.1})", world_pos.x, world_pos.y);
            }

            // Calculate drag delta from last position to current position
            if let Some(last_world_pos) = self.last_drag_world_pos {
                let drag_delta = world_pos - last_world_pos;

                if drag_delta.length() > 1.0 { // OPTIMIZED: Increased threshold to reduce update frequency
                    debug!("Node drag delta: ({:.1}, {:.1}), dragging {} nodes", drag_delta.x, drag_delta.y, self.interaction_manager.dragged_elements.len());

                    // Collect dragged node IDs to avoid borrow conflict
                    let dragged_nodes: Vec<String> = self.interaction_manager.dragged_elements.iter().cloned().collect();
                    for node_id in dragged_nodes {
                        // Get current node position and apply incremental delta
                        if let Some(current_pos) = self.topology_renderer.get_node_position_by_id(&node_id) {
                            let new_pos = current_pos + drag_delta;
                            self.update_node_position(&node_id, new_pos);

                            // Update connections for this node
                            self.topology_renderer.update_connections_for_node(&node_id);
                        }
                    }
                    // Update GPU buffers to reflect position changes (OPTIMIZED: use local updates for dragging)
                    self.topology_renderer.update_dirty_arrow_buffers(&self.queue);

                    // Store current position for next frame
                    self.last_drag_world_pos = Some(world_pos);
                }
            }
        } else {
            // Reset drag position when not in dragging mode
            self.last_drag_world_pos = None;
        }

        events
    }

    /// Handle mouse movement without hit testing for better performance during dragging operations
    pub fn handle_mouse_move_no_hover(&mut self, screen_pos: Vec2) -> Vec<crate::interaction::mouse_handler::MouseEvent> {
        let world_pos = self.camera.screen_to_world(screen_pos);

        // Update interaction manager position only (no hit testing)
        self.interaction_manager.update_mouse_position(screen_pos, world_pos);

        // Handle dragging - update node positions
        if self.interaction_manager.mode == crate::interaction::InteractionMode::Dragging {
            // Calculate drag delta from last position to current position
            if let Some(last_world_pos) = self.last_drag_world_pos {
                let drag_delta = world_pos - last_world_pos;

                if drag_delta.length() > 1.0 { // OPTIMIZED: Increased threshold to reduce update frequency
                    // Collect dragged node IDs to avoid borrow conflict
                    let dragged_nodes: Vec<String> = self.interaction_manager.dragged_elements.iter().cloned().collect();
                    for node_id in dragged_nodes {
                        // Get current node position and apply incremental delta
                        if let Some(current_pos) = self.topology_renderer.get_node_position_by_id(&node_id) {
                            let new_pos = current_pos + drag_delta;
                            self.update_node_position(&node_id, new_pos);

                            // Update connections for this node
                            self.topology_renderer.update_connections_for_node(&node_id);
                        }
                    }
                    // Update GPU buffers to reflect position changes (OPTIMIZED: use local updates)
                    self.topology_renderer.update_dirty_arrow_buffers(&self.queue);
                }
            }

            // Store current position for next frame
            self.last_drag_world_pos = Some(world_pos);
        } else {
            // Reset last drag position when not dragging
            self.last_drag_world_pos = None;
        }

        // Return empty events vector since we're not processing hover/click events
        Vec::new()
    }

    pub fn handle_keyboard_input(&mut self, key: &winit::event::KeyEvent) {
        // Update keyboard state in interaction manager
        self.interaction_manager.handle_keyboard_input(key);

        // Handle keyboard shortcuts
        if let Some(action) = self.keyboard_handler.handle_key_input(
            key.clone(),
            &self.selection_state,
            self.interaction_manager.is_ctrl_pressed,
            self.interaction_manager.is_shift_pressed,
        ) {
            if let Some((selection_changes, commands)) = crate::interaction::keyboard_handler::KeyboardHandler::execute_shortcut_action(
                &action,
                &mut self.selection_state,
            ) {
                // Process selection changes
                self.process_selection_changes(selection_changes);

                // Process commands
                for command in commands {
                    self.process_command(command);
                }
            }
        }
    }

    fn process_selection_changes(&mut self, changes: Vec<crate::interaction::selection::SelectionChange>) {
        for change in changes {
            match change {
                crate::interaction::selection::SelectionChange::NodeSelected(node_id) => {
                    log::info!("Node selected: {}", node_id);
                    self.update_node_visual_state(&node_id, crate::config::NodeState::Selected);
                    #[cfg(target_arch = "wasm32")]
                    crate::call_js_node_selected_callback(node_id);
                }
                crate::interaction::selection::SelectionChange::NodeDeselected(node_id) => {
                    log::info!("Node deselected: {}", node_id);
                    self.update_node_visual_state(&node_id, crate::config::NodeState::Normal);
                }
                crate::interaction::selection::SelectionChange::ConnectionSelected(conn_id) => {
                    log::info!("Connection selected: {}", conn_id);
                }
                crate::interaction::selection::SelectionChange::ConnectionDeselected(conn_id) => {
                    log::info!("Connection deselected: {}", conn_id);
                }
                crate::interaction::selection::SelectionChange::AllCleared => {
                    log::info!("Selection cleared");
                    self.clear_all_visual_selection();
                }
                crate::interaction::selection::SelectionChange::MultipleSelection(ids) => {
                    log::info!("Multiple selection: {:?}", ids);
                    for id in ids {
                        self.update_node_visual_state(&id, crate::config::NodeState::Selected);
                        #[cfg(target_arch = "wasm32")]
                        crate::call_js_node_selected_callback(id);
                    }
                }
            }
        }
    }

    pub fn get_current_elements(&self) -> Vec<ElementData> {
        // Extract elements from topology renderer
        if let Some(topology) = self.topology_renderer.get_topology() {
            topology.elements.clone()
        } else {
            Vec::new()
        }
    }

    pub fn get_current_connections(&self) -> Vec<ConnectionData> {
        // Extract connections from topology renderer
        if let Some(topology) = self.topology_renderer.get_topology() {
            topology.connections.clone()
        } else {
            Vec::new()
        }
    }

    fn update_node_visual_state(&mut self, node_id: &str, state: crate::config::NodeState) {
        // Find the node index by element_id
        if let Some(topology) = self.topology_renderer.get_topology() {
            for (index, element) in topology.elements.iter().enumerate() {
                if element.element_id == node_id {
                    self.topology_renderer.set_node_state(index, state);
                    break;
                }
            }
        }
    }

    fn clear_all_visual_selection(&mut self) {
        self.topology_renderer.clear_selection();
    }

    fn update_node_position(&mut self, node_id: &str, new_world_pos: glam::Vec2) {
        // Update the node vertex data in the renderer directly
        // Find the node by element_id and update its position
        self.topology_renderer.update_node_position_by_id(node_id, new_world_pos.x, new_world_pos.y);
    }

    pub fn update_hover_visual_feedback(&mut self) {
        // Collect topology data first to avoid borrow conflicts
        let topology_data = if let Some(topology) = self.topology_renderer.get_topology() {
            Some(topology.clone())
        } else {
            None
        };

        if let Some(topology) = topology_data {
            let hovered_node_id = self.interaction_manager.hovered_element
                .as_ref()
                .and_then(|el| match el {
                    crate::interaction::ElementType::Node(id) => Some(id.clone()),
                    _ => None,
                });

            for (index, element) in topology.elements.iter().enumerate() {
                let is_hovered = hovered_node_id.as_ref()
                    .map(|id| id == &element.element_id)
                    .unwrap_or(false);

                let is_selected = self.selection_state.is_node_selected(&element.element_id);

                let state = if is_selected {
                    crate::config::NodeState::Selected
                } else if is_hovered {
                    crate::config::NodeState::Hover
                } else {
                    crate::config::NodeState::Normal
                };

                self.topology_renderer.set_node_state(index, state);
            }
        }
    }
}
