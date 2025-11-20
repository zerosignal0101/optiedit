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
    // Track if we're potentially starting a drag to avoid clearing selection on canvas drag
    click_start_position: Option<Vec2>,
    drag_started: bool,
    // Track screen position for drag distance calculation
    last_screen_position: Option<Vec2>,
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
            click_start_position: None,
            drag_started: false,
            last_screen_position: None,
        }
    }

    /// Check if currently in a drag operation
    pub fn is_dragging(&self) -> bool {
        self.drag_started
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

                // Reset drag state and record click start position
                self.click_start_position = Some(mouse_world_pos);
                self.drag_started = false;
                self.last_screen_position = Some(interaction_manager.mouse_position_screen);
                debug!("Mouse pressed: click_start_position set to ({:.1}, {:.1}), screen pos ({:.1}, {:.1})",
                    mouse_world_pos.x, mouse_world_pos.y,
                    interaction_manager.mouse_position_screen.x, interaction_manager.mouse_position_screen.y);

                // Handle connection mode clicks
                if interaction_manager.is_in_connection_mode() {
                    let hit_result = interaction_manager.hit_test(elements, connections);
                    if let Some(ref hit_result) = hit_result {
                        if let ElementType::Node(node_id) = &hit_result.element_type {
                            // In connection mode, clicking on nodes creates connections
                            if interaction_manager.connection_start_node.is_some() {
                                // Finish connection at this node
                                interaction_manager.finish_connection(node_id.clone(), elements, connections);
                            } else {
                                // Start new connection from this node
                                interaction_manager.start_connection(node_id.clone());
                            }
                        }
                    } else {
                        // Click on empty space in connection mode - cancel current connection
                        interaction_manager.cancel_connection();
                    }

                    // In connection mode, don't generate click events for normal processing
                    // This prevents conflicts with normal node selection logic
                    // Also don't prepare for dragging in connection mode
                } else {
                    // Normal mode handling
                    // Perform hit test
                    let hit_result = interaction_manager.hit_test(elements, connections);
                    if let Some(ref hit_result) = hit_result {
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

                        // Prepare for potential dragging but don't start yet
                        // Actual drag detection happens in handle_mouse_move
                        if interaction_manager.mode != super::InteractionMode::BoxSelection {
                            // Store drag start position for later drag detection
                            interaction_manager.drag_start_position = mouse_world_pos;

                            // Don't generate DragStart event here - wait for actual drag detection
                            debug!("Preparing potential drag on {:?}", hit_result.element_type);
                        }
                    } else {
                        // Click on empty space - could start box selection or canvas drag
                        if interaction_manager.is_ctrl_pressed {
                            interaction_manager.start_box_selection(mouse_world_pos);
                        }

                        // Don't generate Click event immediately for empty space clicks
                        // Wait to see if this becomes a drag operation
                        // This prevents clearing selection when user intends to drag canvas
                    }
                }

                self.last_click_time = Some(now);
                // Get the hit result for last click tracking
                let current_hit_result = interaction_manager.hit_test(elements, connections);
                let hit_element = if let Some(ref hit_result) = current_hit_result {
                    hit_result.element_type.clone()
                } else {
                    ElementType::Empty
                };
                self.last_click_element = Some(hit_element.clone());
            }

            (MouseButton::Left, ElementState::Released) => {
                let mouse_world_pos = camera.screen_to_world(interaction_manager.mouse_position_screen);

                // End canvas dragging if it was active
                if interaction_manager.is_canvas_dragging() {
                    interaction_manager.end_canvas_drag();
                    debug!("Canvas drag ended on mouse release");
                }

                // For DragEnd, use None for empty space clicks to ensure proper event processing
                let drag_end_element_type = if let Some(element) = &self.last_click_element {
                    match element {
                        ElementType::Empty => None,
                        _ => self.last_click_element.clone(),
                    }
                } else {
                    None
                };

                events.push(MouseEvent {
                    action: MouseAction::DragEnd,
                    position_screen: interaction_manager.mouse_position_screen,
                    position_world: mouse_world_pos,
                    element_type: drag_end_element_type,
                    timestamp: now,
                });

                // Clear dragging state
                interaction_manager.dragged_elements.clear();

                // If this wasn't a drag operation and we clicked on empty space, generate a Click event now
                if !self.drag_started {
                    // Check if this was a click on empty space (no hit element)
                    if self.last_click_element.is_none() ||
                       self.last_click_element.as_ref() == Some(&ElementType::Empty) {
                        events.push(MouseEvent {
                            action: MouseAction::Click,
                            position_screen: interaction_manager.mouse_position_screen,
                            position_world: mouse_world_pos,
                            element_type: None,
                            timestamp: now,
                        });
                    }
                }

                // Don't reset drag_started immediately - let Click event processing check it first
                // Reset click tracking state will happen after event processing
                // self.click_start_position = None;
                // self.drag_started = false;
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
                } else {
                    // Right click on empty space
                    events.push(MouseEvent {
                        action: MouseAction::RightClick,
                        position_screen: interaction_manager.mouse_position_screen,
                        position_world: mouse_world_pos,
                        element_type: None,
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

        debug!("MouseHandler::handle_mouse_move called at world pos: ({:.1}, {:.1})", mouse_world_pos.x, mouse_world_pos.y);

        // Update connection preview if in connection mode
        if interaction_manager.is_in_connection_mode() {
            interaction_manager.update_connection_preview(mouse_world_pos);
        }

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

        // Handle canvas dragging if active
        if interaction_manager.is_canvas_dragging() {
            debug!("Canvas dragging detected, camera will be updated");
            // Note: Camera will be updated in the main loop via interaction_manager.update_canvas_drag
        }

        // Emit dragging event if actively dragging nodes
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

        // Check if we're starting a drag on canvas (empty space)
        if let Some(start_screen_pos) = self.last_screen_position {
            // Use screen coordinates for drag distance calculation in camera pan mode
            // This avoids the issue where camera movement cancels out world coordinate changes
            let drag_distance = (interaction_manager.mouse_position_screen - start_screen_pos).length();

            // Only log drag distance if we haven't already started dragging and the distance is significant
            if !self.drag_started && drag_distance > 1.0 {
                debug!("Checking drag: distance {:.1}, threshold 8.0", drag_distance);
            }

            // In connection mode, only allow canvas dragging, not node dragging
            let is_connection_mode = interaction_manager.is_in_connection_mode();

            // Use a moderate threshold to distinguish between click and drag
            if drag_distance > 8.0 && !self.drag_started {
                // Consider this as drag starting, don't clear selection on mouse release
                debug!("Drag started with distance: {:.1}, connection_mode: {}", drag_distance, is_connection_mode);
                self.drag_started = true;

                if let Some(ElementType::Node(node_id)) = &interaction_manager.hovered_element && !is_connection_mode {
                    // Node dragging - set dragging mode and generate DragStart event (only in normal mode)
                    interaction_manager.mode = super::InteractionMode::Dragging;

                    events.push(MouseEvent {
                        action: MouseAction::DragStart,
                        position_screen: interaction_manager.mouse_position_screen,
                        position_world: mouse_world_pos,
                        element_type: interaction_manager.hovered_element.clone(),
                        timestamp: now,
                    });

                    // Don't add nodes to dragged_elements here - let DragStart event handler manage it
                    debug!("Node drag started for {} - DragStart event generated", node_id);
                } else if interaction_manager.hovered_element.is_none() || is_connection_mode {
                    // Canvas dragging - start canvas drag mode
                    // Allow canvas dragging in both normal mode and connection mode
                    debug!("Canvas drag detected, starting canvas drag");
                    interaction_manager.start_canvas_drag(interaction_manager.mouse_position_screen, camera);
                }
            }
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
        mouse_handler: &mut MouseHandler,
        elements: &[ElementData],
    ) -> Vec<SelectionChange> {
        let mut changes = Vec::new();
        let mut had_drag_end = false;

        for event in events {
            match event.action {
                MouseAction::Click => {
                    // Skip click handling if this was part of a node drag operation
                    // Canvas drags should still process clicks to clear selection
                    if mouse_handler.drag_started && interaction_manager.mode == super::InteractionMode::Dragging {
                        debug!("Skipping click event processing due to node drag operation");
                        continue;
                    }

                    // Handle node clicks with Ctrl support for multi-selection
                    if let Some(ElementType::Node(node_id)) = &event.element_type {
                        if interaction_manager.is_ctrl_pressed {
                            // Ctrl+click: toggle selection state of this node
                            let node_changes = selection_state.select_node(node_id.clone(), SelectionMode::Additive);
                            changes.extend(node_changes);
                            debug!("Node {} selection toggled with Ctrl+click (Ctrl: {})", node_id, interaction_manager.is_ctrl_pressed);
                        } else {
                            // Normal click: only select this node if it wasn't already selected
                            // If it's already selected, don't change anything (let potential drag operation handle it)
                            if !selection_state.is_node_selected(node_id) {
                                let node_changes = selection_state.select_node(node_id.clone(), SelectionMode::Single);
                                changes.extend(node_changes);
                                debug!("Node {} selected with Single mode (was unselected, Ctrl: {})", node_id, interaction_manager.is_ctrl_pressed);
                            } else {
                                debug!("Node {} was already selected, not changing selection (Ctrl: {})", node_id, interaction_manager.is_ctrl_pressed);
                            }
                        }
                    } else {
                        // Process non-node clicks normally (empty space, connections)
                        let selection_mode = if interaction_manager.is_ctrl_pressed {
                            SelectionMode::Additive
                        } else {
                            SelectionMode::Single
                        };

                        // Handle empty space clicks to clear selection
                        if event.element_type.is_none() || event.element_type.as_ref() == Some(&ElementType::Empty) {
                            let clear_changes = selection_state.clear_all();
                            changes.extend(clear_changes);
                            debug!("Cleared all selections due to empty space click");
                        } else if let Some(element_type) = &event.element_type {
                            match element_type {
                                ElementType::Connection(conn_id) => {
                                    let conn_changes = selection_state.select_connection(conn_id.clone(), selection_mode);
                                    changes.extend(conn_changes);
                                }
                                _ => {}
                            }
                        }
                    }

                    interaction_manager.last_click_element = event.element_type.clone();
                }

                MouseAction::DoubleClick => {
                    info!("Double click detected on: {:?}", event.element_type);
                    // TODO: Handle double click actions (e.g., edit node properties)
                }

                MouseAction::HoverStart => {
                    // info!("Hover started on: {:?}", event.element_type);
                }

                MouseAction::HoverEnd => {
                    // info!("Hover ended on: {:?}", event.element_type);
                }

                MouseAction::DragStart => {
                    // info!("Drag started: {:?}", event.element_type);

                    // If we're starting a drag on a node, set up dragging elements
                    if let Some(ElementType::Node(node_id)) = &event.element_type {
                        // Clear existing dragged elements and their initial positions
                        interaction_manager.dragged_elements.clear();
                        interaction_manager.dragged_elements_initial_positions.clear();

                        // // Handle selection and drag setup based on current selection state
                        // debug!("DragStart on node {}, current selection: {:?}, Ctrl: {}",
                        //     node_id, selection_state.selected_nodes, interaction_manager.is_ctrl_pressed);

                        if selection_state.is_node_selected(node_id) {
                            // Node is already selected - drag all selected nodes together
                            debug!("Node {} is already selected, adding all {} selected nodes to drag",
                                node_id, selection_state.selected_nodes.len());
                            for selected_node_id in &selection_state.selected_nodes.clone() {
                                interaction_manager.dragged_elements.insert(selected_node_id.clone());

                                // Record initial position for this selected node
                                if let Some(element) = elements.iter().find(|e| &e.element_id == selected_node_id) {
                                    let initial_pos = glam::Vec2::new(element.metadata.location.x, element.metadata.location.y);
                                    interaction_manager.dragged_elements_initial_positions.insert(selected_node_id.clone(), initial_pos);
                                    debug!("Recorded initial position ({:.1}, {:.1}) for selected node {}",
                                        initial_pos.x, initial_pos.y, selected_node_id);
                                } else {
                                    log::warn!("Could not find element for selected node {}", selected_node_id);
                                }

                                debug!("Adding selected node {} to drag operation", selected_node_id);
                            }
                            info!("Starting multi-node drag with {} nodes (node was already selected)", interaction_manager.dragged_elements.len());
                        } else {
                            // Node is not selected - clear other selections and select only this node for dragging
                            if !selection_state.selected_nodes.is_empty() {
                                let clear_changes = selection_state.clear_all();
                                changes.extend(clear_changes);
                                debug!("Cleared existing selection for single-node drag");
                            }

                            let select_changes = selection_state.select_node(node_id.clone(), SelectionMode::Single);
                            changes.extend(select_changes);

                            interaction_manager.dragged_elements.insert(node_id.clone());

                            // Record initial position for this single node
                            if let Some(element) = elements.iter().find(|e| &e.element_id == node_id) {
                                let initial_pos = glam::Vec2::new(element.metadata.location.x, element.metadata.location.y);
                                interaction_manager.dragged_elements_initial_positions.insert(node_id.clone(), initial_pos);
                                debug!("Recorded initial position ({:.1}, {:.1}) for single node {}",
                                    initial_pos.x, initial_pos.y, node_id);
                            } else {
                                log::warn!("Could not find element for single node {}", node_id);
                            }

                            info!("Starting single-node drag for node {} (cleared other selections)", node_id);
                        }
                    }
                }

                MouseAction::Dragging => {
                    // debug!("Dragging: {:?}", event.element_type);
                }

                MouseAction::DragEnd => {
                    // info!("Drag ended: {:?}", event.element_type);
                    // info!("DRAG END: dragged_elements count before reset: {}", interaction_manager.dragged_elements.len());
                    had_drag_end = true;
                }

                MouseAction::RightClick => {
                    // info!("Right click on: {:?}", event.element_type);

                    // Determine context menu request data - will be processed outside this function
                    // The actual command processing happens in app_state.rs after this function returns
                }
            }
        }

        // Reset drag tracking state after processing all events
        if had_drag_end {
            // Note: process_drag_end needs topology data, which will be handled in app_state.rs
            // Reset both drag tracking and screen position for next drag operation
            info!("DRAG END: About to reset dragged_elements. Current count: {}", interaction_manager.dragged_elements.len());
            mouse_handler.drag_started = false;
            mouse_handler.last_screen_position = None;
            // Always reset to Normal mode, unless we're in ConnectionMode (connection mode should persist)
            if interaction_manager.mode != super::InteractionMode::ConnectionMode {
                interaction_manager.mode = super::InteractionMode::Normal;
            } else {
                debug!("Remaining in ConnectionMode after drag end");
            }
            info!("DRAG END: Reset dragged_elements. New count: {}", interaction_manager.dragged_elements.len());
            debug!("Drag end completed - reset all dragging states");
        }

        changes
    }
}