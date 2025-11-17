pub mod mouse_handler;
pub mod keyboard_handler;
pub mod selection;
pub mod drag_drop;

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

#[derive(Debug, Clone, PartialEq)]
pub enum InteractionMode {
    Normal,
    Panning,
    BoxSelection,
    Dragging,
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
                    debug!("INTERACTION MANAGER: Left button PRESSED, checking hovered element: {:?}", self.hovered_element);
                    // Check what we're hovering over
                    match &self.hovered_element {
                        Some(ElementType::Node(node_id)) if !self.is_ctrl_pressed => {
                            log::info!("Starting drag: node {} at ({:.1}, {:.1})", node_id, self.mouse_position_world.x, self.mouse_position_world.y);
                            // Start dragging only nodes, not connections
                            self.mode = InteractionMode::Dragging;
                            self.dragged_elements.insert(node_id.clone());
                            self.drag_start_position = self.mouse_position_world;
                        }
                        Some(ElementType::Connection(_)) | Some(ElementType::Node(_)) | Some(ElementType::Empty) => {
                            debug!("INTERACTION MANAGER: Not a draggable node, ctrl_pressed: {}", self.is_ctrl_pressed);
                            // Don't start dragging for connections or nodes when Ctrl is pressed
                            // These will be handled by the selection system
                            if self.is_ctrl_pressed {
                                debug!("INTERACTION MANAGER: Starting BOX_SELECTION mode");
                                self.mode = InteractionMode::BoxSelection;
                                self.start_box_selection(self.mouse_position_world);
                            } else {
                                // Allow normal canvas interaction
                                debug!("INTERACTION MANAGER: Setting NORMAL mode (canvas can pan)");
                                self.mode = InteractionMode::Normal;
                            }
                        }
                        None => {
                            debug!("INTERACTION MANAGER: No hovered element, setting NORMAL mode (canvas can pan)");
                            // Empty space - allow canvas panning
                            self.mode = InteractionMode::Normal;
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
                    debug!("INTERACTION MANAGER: Left button RELEASED - setting NORMAL mode");
                    // Release button - clear dragging state
                    self.mode = InteractionMode::Normal;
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
}