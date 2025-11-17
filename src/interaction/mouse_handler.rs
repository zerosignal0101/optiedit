use log::{info, debug, warn};
use glam::Vec2;
use winit::event::{MouseButton, ElementState};
use winit::keyboard::KeyCode;
use instant::Instant;

use crate::scene::element::ElementData;
use crate::scene::connection::ConnectionData;
use crate::camera::Camera;

use super::{InteractionManager, HitTestResult, ElementType};
use super::selection::{SelectionState, SelectionChange, SelectionMode};

#[derive(Debug, Clone, PartialEq)]
pub enum MouseAction {
    Click,
    DoubleClick,
    DragStart,
    Dragging,
    DragEnd,
    HoverStart,
    HoverEnd,
    RightClick,
}

#[derive(Debug)]
pub struct MouseEvent {
    pub action: MouseAction,
    pub position_screen: Vec2,
    pub position_world: Vec2,
    pub element_type: Option<ElementType>,
    pub timestamp: Instant,
}

pub struct MouseHandler {
    last_click_time: Option<Instant>,
    last_click_element: Option<ElementType>,
    double_click_threshold: std::time::Duration,
    hover_threshold: std::time::Duration,
    hover_start_time: Option<Instant>,
    is_hovering: bool,
}

impl MouseHandler {
    pub fn new() -> Self {
        Self {
            last_click_time: None,
            last_click_element: None,
            double_click_threshold: std::time::Duration::from_millis(500),
            hover_threshold: std::time::Duration::from_millis(200),
            hover_start_time: None,
            is_hovering: false,
        }
    }

    pub fn handle_mouse_input(
        &mut self,
        button: MouseButton,
        state: ElementState,
        interaction_manager: &mut InteractionManager,
        camera: &Camera,
        elements: &[ElementData],
        connections: &[ConnectionData],
    ) -> Vec<MouseEvent> {
        let mut events = Vec::new();
        let now = Instant::now();

        match (button, state) {
            (MouseButton::Left, ElementState::Pressed) => {
                let mouse_world_pos = camera.screen_to_world(interaction_manager.mouse_position_screen);

                // Perform hit test
                if let Some(hit_result) = interaction_manager.hit_test(elements, connections) {
                    debug!("Mouse hit test: {:?} at {:?}", hit_result.element_type, hit_result.world_position);

                    // Check for double click
                    let is_double_click = self.check_double_click(&hit_result.element_type, now);

                    if is_double_click {
                        events.push(MouseEvent {
                            action: MouseAction::DoubleClick,
                            position_screen: interaction_manager.mouse_position_screen,
                            position_world: mouse_world_pos,
                            element_type: Some(hit_result.element_type.clone()),
                            timestamp: now,
                        });
                    } else {
                        events.push(MouseEvent {
                            action: MouseAction::Click,
                            position_screen: interaction_manager.mouse_position_screen,
                            position_world: mouse_world_pos,
                            element_type: Some(hit_result.element_type.clone()),
                            timestamp: now,
                        });
                    }

                    // Start dragging if not in box selection mode
                    if interaction_manager.mode != super::InteractionMode::BoxSelection {
                        events.push(MouseEvent {
                            action: MouseAction::DragStart,
                            position_screen: interaction_manager.mouse_position_screen,
                            position_world: mouse_world_pos,
                            element_type: Some(hit_result.element_type.clone()),
                            timestamp: now,
                        });

                        interaction_manager.drag_start_position = mouse_world_pos;
                        if let ElementType::Node(node_id) = &hit_result.element_type {
                            interaction_manager.dragged_elements.insert(node_id.clone());
                        }
                    }
                } else {
                    // Click on empty space - could start box selection
                    if interaction_manager.is_ctrl_pressed {
                        interaction_manager.start_box_selection(mouse_world_pos);
                    }

                    events.push(MouseEvent {
                        action: MouseAction::Click,
                        position_screen: interaction_manager.mouse_position_screen,
                        position_world: mouse_world_pos,
                        element_type: None,
                        timestamp: now,
                    });
                }

                self.last_click_time = Some(now);
                let hit_element = interaction_manager.hit_test(elements, connections)
                    .map(|h| h.element_type)
                    .unwrap_or(ElementType::Empty);
                self.last_click_element = Some(hit_element.clone());
            }

            (MouseButton::Left, ElementState::Released) => {
                let mouse_world_pos = camera.screen_to_world(interaction_manager.mouse_position_screen);

                events.push(MouseEvent {
                    action: MouseAction::DragEnd,
                    position_screen: interaction_manager.mouse_position_screen,
                    position_world: mouse_world_pos,
                    element_type: interaction_manager.last_click_element.clone(),
                    timestamp: now,
                });

                // Clear dragging state
                interaction_manager.dragged_elements.clear();
            }

            (MouseButton::Right, ElementState::Pressed) => {
                let mouse_world_pos = camera.screen_to_world(interaction_manager.mouse_position_screen);

                // Perform hit test for context menu
                if let Some(hit_result) = interaction_manager.hit_test(elements, connections) {
                    events.push(MouseEvent {
                        action: MouseAction::RightClick,
                        position_screen: interaction_manager.mouse_position_screen,
                        position_world: mouse_world_pos,
                        element_type: Some(hit_result.element_type),
                        timestamp: now,
                    });
                }
            }

            _ => {}
        }

        events
    }

    pub fn handle_mouse_move(
        &mut self,
        interaction_manager: &mut InteractionManager,
        camera: &Camera,
        elements: &[ElementData],
        connections: &[ConnectionData],
    ) -> Vec<MouseEvent> {
        let mut events = Vec::new();
        let now = Instant::now();

        // Update mouse position in world coordinates
        let mouse_world_pos = camera.screen_to_world(interaction_manager.mouse_position_screen);
        interaction_manager.update_mouse_position(interaction_manager.mouse_position_screen, mouse_world_pos);

        // Update box selection if active
        if interaction_manager.mode == super::InteractionMode::BoxSelection {
            interaction_manager.update_box_selection(mouse_world_pos);
        }

        // Perform hit test for hover detection
        let current_hovered = interaction_manager.hit_test(elements, connections)
            .map(|h| h.element_type);

        // Check for hover state changes
        match (&current_hovered, &interaction_manager.hovered_element) {
            (Some(current), Some(previous)) if current != previous => {
                // Hover changed from one element to another
                debug!("Hover changed from {:?} to {:?}", previous, current);
                events.push(MouseEvent {
                    action: MouseAction::HoverEnd,
                    position_screen: interaction_manager.mouse_position_screen,
                    position_world: mouse_world_pos,
                    element_type: Some(previous.clone()),
                    timestamp: now,
                });
                events.push(MouseEvent {
                    action: MouseAction::HoverStart,
                    position_screen: interaction_manager.mouse_position_screen,
                    position_world: mouse_world_pos,
                    element_type: Some(current.clone()),
                    timestamp: now,
                });
                self.hover_start_time = Some(now);
                self.is_hovering = true;
            }
            (Some(current), None) => {
                // Started hovering over an element
                debug!("Hover started over: {:?}", current);
                events.push(MouseEvent {
                    action: MouseAction::HoverStart,
                    position_screen: interaction_manager.mouse_position_screen,
                    position_world: mouse_world_pos,
                    element_type: Some(current.clone()),
                    timestamp: now,
                });
                self.hover_start_time = Some(now);
                self.is_hovering = true;
            }
            (None, Some(previous)) => {
                // Stopped hovering
                debug!("Hover ended over: {:?}", previous);
                events.push(MouseEvent {
                    action: MouseAction::HoverEnd,
                    position_screen: interaction_manager.mouse_position_screen,
                    position_world: mouse_world_pos,
                    element_type: Some(previous.clone()),
                    timestamp: now,
                });
                self.hover_start_time = None;
                self.is_hovering = false;
            }
            _ => {}
        }

        interaction_manager.hovered_element = current_hovered;

        // Emit dragging event if actively dragging
        if interaction_manager.mode == super::InteractionMode::Dragging && !interaction_manager.dragged_elements.is_empty() {
            debug!("Dragging {} elements", interaction_manager.dragged_elements.len());
            events.push(MouseEvent {
                action: MouseAction::Dragging,
                position_screen: interaction_manager.mouse_position_screen,
                position_world: mouse_world_pos,
                element_type: interaction_manager.last_click_element.clone(),
                timestamp: now,
            });
        }

        events
    }

    fn check_double_click(&mut self, current_element: &ElementType, now: Instant) -> bool {
        if let (Some(last_time), Some(last_element)) = (self.last_click_time, &self.last_click_element) {
            let time_diff = now.duration_since(last_time);

            if time_diff < self.double_click_threshold && last_element == current_element {
                return true;
            }
        }
        false
    }

    pub fn process_mouse_events(
        events: &[MouseEvent],
        selection_state: &mut SelectionState,
        interaction_manager: &mut InteractionManager,
    ) -> Vec<SelectionChange> {
        let mut changes = Vec::new();

        for event in events {
            match event.action {
                MouseAction::Click => {
                    let selection_mode = if interaction_manager.is_ctrl_pressed {
                        SelectionMode::Additive
                    } else {
                        SelectionMode::Single
                    };

                    if let Some(element_type) = &event.element_type {
                        match element_type {
                            ElementType::Node(node_id) => {
                                let node_changes = selection_state.select_node(node_id.clone(), selection_mode);
                                changes.extend(node_changes);
                            }
                            ElementType::Connection(conn_id) => {
                                let conn_changes = selection_state.select_connection(conn_id.clone(), selection_mode);
                                changes.extend(conn_changes);
                            }
                            ElementType::Empty => {}
                        }
                    } else {
                        // Click on empty space - clear selection
                        let clear_changes = selection_state.clear_all();
                        changes.extend(clear_changes);
                    }

                    interaction_manager.last_click_element = event.element_type.clone();
                }

                MouseAction::DoubleClick => {
                    info!("Double click detected on: {:?}", event.element_type);
                    // TODO: Handle double click actions (e.g., edit node properties)
                }

                MouseAction::HoverStart => {
                    info!("Hover started on: {:?}", event.element_type);
                }

                MouseAction::HoverEnd => {
                    info!("Hover ended on: {:?}", event.element_type);
                }

                MouseAction::DragStart => {
                    info!("Drag started: {:?}", event.element_type);
                }

                MouseAction::Dragging => {
                    debug!("Dragging: {:?}", event.element_type);
                }

                MouseAction::DragEnd => {
                    info!("Drag ended: {:?}", event.element_type);
                }

                MouseAction::RightClick => {
                    info!("Right click on: {:?}", event.element_type);
                    // TODO: Show context menu
                }
            }
        }

        changes
    }
}