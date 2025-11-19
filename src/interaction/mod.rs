pub mod mouse_handler;
pub mod keyboard_handler;
pub mod selection;

use std::collections::HashSet;
use glam::Vec2;
use log::{info, debug, error};
use winit::{
    event::{MouseButton, KeyEvent, ElementState},
    keyboard::PhysicalKey,
    window::Window,
};

use crate::scene::element::ElementData;
use crate::scene::connection::{ConnectionData, InteractionConnectionData};
use crate::camera::Camera;

#[derive(Debug, Clone, PartialEq)]
pub enum InteractionMode {
    Normal,
    Panning,
    BoxSelection,
    Dragging,
    ConnectionMode,    // 连接模式：用于创建节点间的连接
}

#[derive(Debug, Clone)]
pub struct HitTestResult {
    pub element_type: ElementType,
    pub world_position: Vec2,
    pub distance: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElementType {
    Node(String),
    Connection(String),
    Empty,
}

pub struct InteractionManager {
    pub mode: InteractionMode,
    pub mouse_position_screen: Vec2,
    pub mouse_position_world: Vec2,
    pub is_mouse_left_pressed: bool,
    pub is_mouse_right_pressed: bool,
    pub is_ctrl_pressed: bool,
    pub is_shift_pressed: bool,

    // Hit testing with performance optimization
    pub hovered_element: Option<ElementType>,
    pub last_click_element: Option<ElementType>,
    cached_hit_result: Option<HitTestResult>,
    last_hit_test_position: Vec2,
    hit_test_threshold: f32,

    // Box selection
    pub box_selection_start: Option<Vec2>,
    pub box_selection_end: Option<Vec2>,

    // Dragging
    pub drag_start_position: Vec2,
    pub dragged_elements: HashSet<String>,
    pub dragged_elements_initial_positions: std::collections::HashMap<String, Vec2>, // 记录拖拽开始时的节点位置

    // Camera control for canvas dragging
    pub canvas_drag_start: Option<Vec2>,
    pub camera_start_transform: Option<(glam::Vec2, f32)>, // (position, zoom)

    // Connection mode
    pub connection_start_node: Option<String>,    // 连接起始节点ID
    pub connection_preview_end: Option<Vec2>,     // 连接预览终点位置
    pub is_creating_connection: bool,             // 是否正在创建连接
    pub completed_connection: Option<(String, String)>, // 已完成的连接 (from_node, to_node)
}

impl InteractionManager {
    pub fn new() -> Self {
        Self {
            mode: InteractionMode::Normal,
            mouse_position_screen: Vec2::ZERO,
            mouse_position_world: Vec2::ZERO,
            is_mouse_left_pressed: false,
            is_mouse_right_pressed: false,
            is_ctrl_pressed: false,
            is_shift_pressed: false,

            // Hit testing with performance optimization
            hovered_element: None,
            last_click_element: None,
            cached_hit_result: None,
            last_hit_test_position: Vec2::ZERO,
            hit_test_threshold: 2.0, // Only re-run hit test if mouse moves this many pixels

            // Box selection
            box_selection_start: None,
            box_selection_end: None,

            // Dragging
            drag_start_position: Vec2::ZERO,
            dragged_elements: HashSet::new(),
            dragged_elements_initial_positions: std::collections::HashMap::new(),

            // Camera control for canvas dragging
            canvas_drag_start: None,
            camera_start_transform: None,

            // Connection mode
            connection_start_node: None,
            connection_preview_end: None,
            is_creating_connection: false,
            completed_connection: None,
        }
    }

    pub fn update_mouse_position(&mut self, screen_pos: Vec2, world_pos: Vec2) {
        self.mouse_position_screen = screen_pos;
        self.mouse_position_world = world_pos;
    }

    pub fn hit_test(&mut self, elements: &[ElementData], connections: &[ConnectionData]) -> Option<HitTestResult> {
        // Check if we can reuse cached result (performance optimization)
        let position_delta = (self.mouse_position_world - self.last_hit_test_position).length();
        if position_delta < self.hit_test_threshold && self.cached_hit_result.is_some() {
            return self.cached_hit_result.clone();
        }

        let mut closest_result: Option<HitTestResult> = None;
        let mut closest_distance = f32::INFINITY;

        // Test nodes first (higher priority for interaction)
        for element in elements {
            let element_pos = glam::Vec2::new(element.metadata.location.x, element.metadata.location.y);

            // Get node type and size from configuration
            use crate::config::{ColorTheme, NodeType};
            let node_type = ColorTheme::node_type_from_string(&element.node_type);
            let (node_width, node_height) = ColorTheme::get_node_size(node_type);

            // Check if mouse hits the node based on its shape and size
            let hits_node = match node_type {
                NodeType::Transceiver | NodeType::Roadm | NodeType::Fused => {
                    // Circular nodes - use radius
                    let radius = node_width.min(node_height) * 0.5;
                    (self.mouse_position_world - element_pos).length() <= radius
                },
                NodeType::Edfa | NodeType::Fiber | NodeType::RamanFiber => {
                    // Rectangular nodes - use half-width and half-height
                    let half_width = node_width * 0.5;
                    let half_height = node_height * 0.5;
                    let offset = (self.mouse_position_world - element_pos).abs();
                    offset.x <= half_width && offset.y <= half_height
                },
            };

            if hits_node {
                let distance = (self.mouse_position_world - element_pos).length();
                if distance < closest_distance {
                    closest_distance = distance;
                    closest_result = Some(HitTestResult {
                        element_type: ElementType::Node(element.element_id.clone()),
                        world_position: element_pos,
                        distance,
                    });
                }
            }
        }

        // Only test connections if no node was hit (nodes have absolute priority over connections)
        if closest_result.is_none() {
            // Create a quick lookup for node positions
            let node_positions: std::collections::HashMap<String, Vec2> = elements
                .iter()
                .map(|elem| (elem.element_id.clone(), glam::Vec2::new(elem.metadata.location.x, elem.metadata.location.y)))
                .collect();

            let connection_hit_radius = 8.0; // Smaller hit radius for connections

            // Group connections by their node pairs to handle bidirectional connections
            let mut connection_groups: std::collections::HashMap<String, Vec<&ConnectionData>> = std::collections::HashMap::new();

            for connection in connections {
                let canonical_id = InteractionConnectionData::create_canonical_id(&connection.from_node, &connection.to_node);
                connection_groups.entry(canonical_id).or_insert_with(Vec::new).push(connection);
            }

            for (canonical_id, group) in connection_groups {
                // Skip if any endpoint doesn't exist
                let first_conn = &group[0];
                if let (Some(&from_pos), Some(&to_pos)) = (
                    node_positions.get(&first_conn.from_node),
                    node_positions.get(&first_conn.to_node)
                ) {
                    // Quick distance test to avoid expensive calculations for far connections
                    let connection_center = (from_pos + to_pos) * 0.5;
                    let distance_to_center = (self.mouse_position_world - connection_center).length();

                    // Quick bounding box test before detailed line segment test
                    if distance_to_center <= 100.0 + connection_hit_radius {
                        let connection_data = if group.len() == 2 {
                            // Bidirectional connection - use canonical ID
                            InteractionConnectionData::new_bidirectional(
                                (*first_conn).clone(),
                                from_pos,
                                to_pos,
                                first_conn.from_node.clone(),
                                first_conn.to_node.clone(),
                            )
                        } else {
                            // Unidirectional connection
                            InteractionConnectionData::new(
                                (*first_conn).clone(),
                                from_pos,
                                to_pos,
                                first_conn.from_node.clone(),
                                first_conn.to_node.clone(),
                            )
                        };

                        if let Some(distance) = connection_data.distance_to_point(self.mouse_position_world, connection_hit_radius) {
                            if distance < closest_distance {
                                closest_distance = distance;
                                let element_id = if connection_data.is_bidirectional_pair {
                                    // Use canonical ID for bidirectional connections
                                    canonical_id
                                } else {
                                    // Use actual connection ID for unidirectional connections
                                    first_conn.connection_id.clone()
                                };

                                closest_result = Some(HitTestResult {
                                    element_type: ElementType::Connection(element_id),
                                    world_position: connection_data.get_midpoint(),
                                    distance,
                                });
                            }
                        }
                    }
                }
            }
        }

        closest_result
    }

    pub fn handle_mouse_input(&mut self, button: MouseButton, pressed: bool) {
        match button {
            MouseButton::Left => {
                self.is_mouse_left_pressed = pressed;
                if pressed {
                    debug!("INTERACTION MANAGER: Left button PRESSED, checking hovered element: {:?}, current_mode: {:?}", self.hovered_element, self.mode);
                    // Check what we're hovering over
                    match &self.hovered_element {
                        Some(ElementType::Node(node_id)) => {
                            // In connection mode, handle node clicks for connection creation
                            if self.mode == InteractionMode::ConnectionMode {
                                debug!("INTERACTION MANAGER: Node click in ConnectionMode - handle connection logic");
                                // Connection logic is handled in MouseHandler
                            } else {
                                // Record potential drag start, but don't set dragging mode yet
                                // Let MouseHandler determine if this becomes a drag or just a click
                                log::info!("Potential drag start on node: {} at ({:.1}, {:.1})", node_id, self.mouse_position_world.x, self.mouse_position_world.y);
                                self.drag_start_position = self.mouse_position_world;

                                // Don't set dragging mode here - let MouseHandler handle drag detection
                                // The mode will be set in MouseHandler when actual drag is detected
                                // Allow drag to start regardless of Ctrl state - DragStart handler will manage selection
                                debug!("INTERACTION MANAGER: Preparing for potential drag on node {} (ctrl: {})", node_id, self.is_ctrl_pressed);
                            }
                        }
                        Some(ElementType::Connection(_)) | Some(ElementType::Empty) => {
                            debug!("INTERACTION MANAGER: Not a draggable node, ctrl_pressed: {}, current_mode: {:?}", self.is_ctrl_pressed, self.mode);
                            // Don't start dragging for connections or nodes when Ctrl is pressed
                            // These will be handled by the selection system
                            if self.is_ctrl_pressed && self.mode != InteractionMode::ConnectionMode {
                                debug!("INTERACTION MANAGER: Starting BOX_SELECTION mode");
                                self.mode = InteractionMode::BoxSelection;
                                self.start_box_selection(self.mouse_position_world);
                            } else if self.mode != InteractionMode::ConnectionMode {
                                // Allow normal canvas interaction (only in non-connection modes)
                                debug!("INTERACTION MANAGER: Setting NORMAL mode (canvas can pan)");
                                self.mode = InteractionMode::Normal;
                            } else {
                                debug!("INTERACTION MANAGER: Staying in ConnectionMode for empty space click");
                            }
                        }
                        None => {
                            debug!("INTERACTION MANAGER: No hovered element, current_mode: {:?}", self.mode);
                            if self.mode != InteractionMode::ConnectionMode {
                                // Empty space - allow canvas panning in non-connection modes
                                self.mode = InteractionMode::Normal;
                            } else {
                                debug!("INTERACTION MANAGER: Staying in ConnectionMode for no element hover");
                            }
                        }
                    }
                } else {
                    if self.mode == InteractionMode::Dragging && !self.dragged_elements.is_empty() {
                        let final_pos = self.mouse_position_world;
                        let drag_distance = (final_pos - self.drag_start_position).length();
                        log::info!("Drag complete: {} moved to ({:.1}, {:.1}) distance: {:.1}",
                            self.dragged_elements.iter().next().unwrap_or(&"unknown".to_string()),
                            final_pos.x, final_pos.y, drag_distance);
                    }
                    debug!("INTERACTION MANAGER: Left button RELEASED - current_mode: {:?}", self.mode);
                    // Release button - clear dragging state
                    // Don't reset to Normal mode if we're in ConnectionMode
                    if self.mode != InteractionMode::ConnectionMode {
                        self.mode = InteractionMode::Normal;
                        debug!("INTERACTION MANAGER: Reset to NORMAL mode");
                    } else {
                        debug!("INTERACTION MANAGER: Staying in ConnectionMode after release");
                    }
                    self.dragged_elements.clear();
                    self.box_selection_start = None;
                    self.box_selection_end = None;
                }
            }
            MouseButton::Right => {
                self.is_mouse_right_pressed = pressed;
            }
            _ => {}
        }
    }

    pub fn handle_keyboard_input(&mut self, key: &KeyEvent) {
        if let PhysicalKey::Code(code) = key.physical_key {
            match key.state {
                ElementState::Pressed => {
                    match code {
                        winit::keyboard::KeyCode::ControlLeft | winit::keyboard::KeyCode::ControlRight => {
                            self.is_ctrl_pressed = true;
                        }
                        winit::keyboard::KeyCode::ShiftLeft | winit::keyboard::KeyCode::ShiftRight => {
                            self.is_shift_pressed = true;
                        }
                        _ => {}
                    }
                }
                ElementState::Released => {
                    match code {
                        winit::keyboard::KeyCode::ControlLeft | winit::keyboard::KeyCode::ControlRight => {
                            self.is_ctrl_pressed = false;
                        }
                        winit::keyboard::KeyCode::ShiftLeft | winit::keyboard::KeyCode::ShiftRight => {
                            self.is_shift_pressed = false;
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    pub fn start_box_selection(&mut self, start_pos: Vec2) {
        self.box_selection_start = Some(start_pos);
        self.box_selection_end = Some(start_pos);
        self.mode = InteractionMode::BoxSelection;
    }

    pub fn update_box_selection(&mut self, current_pos: Vec2) {
        if self.mode == InteractionMode::BoxSelection {
            self.box_selection_end = Some(current_pos);
        }
    }

    pub fn get_box_selection_bounds(&self) -> Option<(Vec2, Vec2)> {
        if let (Some(start), Some(end)) = (self.box_selection_start, self.box_selection_end) {
            let min = Vec2::new(start.x.min(end.x), start.y.min(end.y));
            let max = Vec2::new(start.x.max(end.x), start.y.max(end.y));
            Some((min, max))
        } else {
            None
        }
    }

    // Canvas dragging control methods
    pub fn start_canvas_drag(&mut self, screen_pos: Vec2, camera: &Camera) {
        self.canvas_drag_start = Some(screen_pos);
        self.camera_start_transform = Some((camera.position, camera.zoom));
        debug!("Canvas drag started at screen ({:.1}, {:.1}), camera at ({:.1}, {:.1}) zoom {:.2}",
            screen_pos.x, screen_pos.y, camera.position.x, camera.position.y, camera.zoom);
    }

    pub fn update_canvas_drag(&mut self, screen_pos: Vec2, camera: &mut Camera) {
        if let (Some(start_screen_pos), Some((start_camera_pos, _start_zoom))) =
            (self.canvas_drag_start, self.camera_start_transform) {

            // Calculate screen movement delta (how much the mouse moved)
            let screen_delta = start_screen_pos - screen_pos;

            // Use the same calculation as the original Camera::pan method
            // Calculate world units per pixel based on camera's current view
            let world_visible_width = (2.0 / camera.zoom) * camera.aspect_ratio;
            let world_visible_height = 2.0 / camera.zoom;

            let world_units_per_pixel_x = world_visible_width / camera.viewport_size.x;
            let world_units_per_pixel_y = world_visible_height / camera.viewport_size.y;

            // Convert screen delta to world delta
            let world_delta_x = screen_delta.x * world_units_per_pixel_x;
            let world_delta_y = screen_delta.y * world_units_per_pixel_y;

            // Update camera position using correct logic
            // When mouse moves right (positive screen_delta.x), camera should move right (positive world_delta_x)
            // When mouse moves down (positive screen_delta.y), camera should move down (negative world_delta.y due to coordinate system)
            camera.position.x = start_camera_pos.x + world_delta_x;
            camera.position.y = start_camera_pos.y - world_delta_y;

            debug!("Canvas drag: screen delta ({:.1}, {:.1}), zoom {:.2}, world delta ({:.1}, {:.1}), new camera pos ({:.1}, {:.1})",
                screen_delta.x, screen_delta.y, camera.zoom, world_delta_x, world_delta_y, camera.position.x, camera.position.y);
        }
    }

    pub fn end_canvas_drag(&mut self) {
        self.canvas_drag_start = None;
        self.camera_start_transform = None;
        debug!("Canvas drag ended");
    }

    // Connection mode methods
    pub fn set_connection_mode(&mut self, enabled: bool) {
        if enabled {
            self.mode = InteractionMode::ConnectionMode;
            // 重置连接状态
            self.connection_start_node = None;
            self.connection_preview_end = None;
            self.is_creating_connection = false;
            info!("Connection mode enabled");
        } else {
            self.mode = InteractionMode::Normal;
            // 退出连接模式时清理状态
            self.connection_start_node = None;
            self.connection_preview_end = None;
            self.is_creating_connection = false;
            info!("Connection mode disabled");
        }
    }

    pub fn is_in_connection_mode(&self) -> bool {
        self.mode == InteractionMode::ConnectionMode
    }

    pub fn start_connection(&mut self, node_id: String) {
        if self.is_in_connection_mode() {
            self.connection_start_node = Some(node_id.clone());
            self.is_creating_connection = true;
            info!("开始创建连接，起始节点: {}", node_id);
        }
    }

    pub fn update_connection_preview(&mut self, world_pos: Vec2) {
        if self.is_in_connection_mode() && self.is_creating_connection {
            self.connection_preview_end = Some(world_pos);
        }
    }

    pub fn finish_connection(&mut self, target_node: String, _elements: &[ElementData], connections: &[ConnectionData]) -> Option<(String, String)> {
        if self.is_in_connection_mode() && self.is_creating_connection {
            let start_node = self.connection_start_node.clone()?;

            // Check for duplicate connection
            if self.is_duplicate_connection(&start_node, &target_node, connections) {
                info!("检测到重复连接，从节点 {} 到节点 {}，阻止创建", start_node, target_node);
                self.cancel_connection(); // Reset connection state
                return None;
            }

            // 存储已完成的连接信息
            self.completed_connection = Some((start_node.clone(), target_node.clone()));

            // 重置连接状态
            self.connection_start_node = None;
            self.connection_preview_end = None;
            self.is_creating_connection = false;

            info!("完成连接创建，从节点 {} 到节点 {}", start_node, target_node);
            Some((start_node, target_node))
        } else {
            None
        }
    }

    /// Check if a connection between two nodes already exists
    fn is_duplicate_connection(&self, from_node: &str, to_node: &str, connections: &[ConnectionData]) -> bool {
        // Don't allow self-connections
        if from_node == to_node {
            info!("阻止自连接: {}", from_node);
            return true;
        }

        // Check if there's already a connection in the same direction
        for connection in connections {
            if connection.from_node == from_node && connection.to_node == to_node {
                info!("发现重复连接: {} -> {} (existing ID: {})", from_node, to_node, connection.connection_id);
                return true;
            }
        }

        false
    }

    pub fn get_completed_connection(&mut self) -> Option<(String, String)> {
        self.completed_connection.take()
    }

    pub fn cancel_connection(&mut self) {
        if self.is_in_connection_mode() {
            self.connection_start_node = None;
            self.connection_preview_end = None;
            self.is_creating_connection = false;
            info!("取消连接创建");
        }
    }

    pub fn get_connection_preview(&self) -> Option<(String, Vec2)> {
        if self.is_in_connection_mode() && self.is_creating_connection {
            self.connection_start_node.clone()
                .map(|start| (start, self.connection_preview_end.unwrap_or(Vec2::ZERO)))
        } else {
            None
        }
    }

    pub fn is_canvas_dragging(&self) -> bool {
        self.canvas_drag_start.is_some()
    }
}