use log::{info, debug, warn};
use glam::Vec2;
use std::collections::HashSet;
use instant::Instant;

use crate::scene::element::ElementData;
use crate::camera::Camera;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DragOperation {
    NodeMove,
    BoxSelection,
    ConnectionAdjust,
}

#[derive(Debug)]
pub struct DragState {
    pub operation: DragOperation,
    pub start_position: Vec2,
    pub current_position: Vec2,
    pub delta: Vec2,
    pub dragged_element_ids: HashSet<String>,
    pub start_time: Instant,
    pub is_dragging: bool,
}

#[derive(Debug, Clone)]
pub struct DragEvent {
    pub operation: DragOperation,
    pub element_ids: Vec<String>,
    pub delta: Vec2,
    pub new_positions: Vec<(String, Vec2)>,
    pub is_start: bool,
    pub is_end: bool,
}

pub struct DragDropHandler {
    drag_threshold: f32,
    current_drag: Option<DragState>,
}

impl DragDropHandler {
    pub fn new() -> Self {
        Self {
            drag_threshold: 5.0, // Minimum movement before considering it a drag
            current_drag: None,
        }
    }

    pub fn start_drag(
        &mut self,
        operation: DragOperation,
        start_position: Vec2,
        element_ids: HashSet<String>,
    ) {
        let drag_state = DragState {
            operation: operation.clone(),
            start_position,
            current_position: start_position,
            delta: Vec2::ZERO,
            dragged_element_ids: element_ids,
            start_time: Instant::now(),
            is_dragging: false,
        };

        self.current_drag = Some(drag_state);
        debug!("Started drag operation: {:?} at {:?}", operation, start_position);
    }

    pub fn update_drag(
        &mut self,
        current_position: Vec2,
        _camera: &Camera,
    ) -> Option<DragEvent> {
        if let Some(drag_state) = &mut self.current_drag {
            drag_state.current_position = current_position;
            drag_state.delta = current_position - drag_state.start_position;

            // Check if we've moved past the drag threshold
            if !drag_state.is_dragging && drag_state.delta.length() >= self.drag_threshold {
                drag_state.is_dragging = true;
                debug!("Drag threshold passed, now actively dragging");
            }

            if drag_state.is_dragging {
                // Get the data we need before borrowing drag_state
                let operation = drag_state.operation.clone();
                let element_ids: Vec<String> = drag_state.dragged_element_ids.iter().cloned().collect();
                let delta = drag_state.delta;

                return Some(DragEvent {
                    operation,
                    element_ids,
                    delta,
                    new_positions: Vec::new(), // Will be calculated by the caller
                    is_start: false,
                    is_end: false,
                });
            }
        }

        None
    }

    pub fn end_drag(&mut self) -> Option<DragEvent> {
        if let Some(drag_state) = self.current_drag.take() {
            debug!("Ended drag operation: {:?}", drag_state.operation);

            if drag_state.is_dragging {
                return Some(DragEvent {
                    operation: drag_state.operation,
                    element_ids: drag_state.dragged_element_ids.iter().cloned().collect(),
                    delta: drag_state.delta,
                    new_positions: Vec::new(), // Will be calculated by the update handler
                    is_start: false,
                    is_end: true,
                });
            }
        }

        None
    }

    pub fn is_dragging(&self) -> bool {
        self.current_drag
            .as_ref()
            .map(|state| state.is_dragging)
            .unwrap_or(false)
    }

    pub fn get_dragged_elements(&self) -> HashSet<String> {
        self.current_drag
            .as_ref()
            .map(|state| state.dragged_element_ids.clone())
            .unwrap_or_else(HashSet::new)
    }

    pub fn get_drag_delta(&self) -> Vec2 {
        self.current_drag
            .as_ref()
            .map(|state| state.delta)
            .unwrap_or(Vec2::ZERO)
    }

    fn calculate_new_positions(&self, drag_state: &DragState, _camera: &Camera) -> Vec<(String, Vec2)> {
        match drag_state.operation {
            DragOperation::NodeMove => {
                // For node movement, we need to apply the delta to each node's position
                // This would typically require access to the original node positions
                // For now, we'll return empty and let the caller calculate based on the delta
                Vec::new()
            }

            DragOperation::BoxSelection => {
                // For box selection, we don't move individual nodes
                // We just track the selection box bounds
                Vec::new()
            }

            DragOperation::ConnectionAdjust => {
                // For connection adjustment, we might move control points
                // This would be implemented later
                Vec::new()
            }
        }
    }

    pub fn apply_node_drag(
        nodes: &mut Vec<ElementData>,
        drag_event: &DragEvent,
    ) {
        if drag_event.operation != DragOperation::NodeMove {
            return;
        }

        for node in nodes {
            if drag_event.element_ids.contains(&node.element_id) {
                node.metadata.location.x += drag_event.delta.x;
                node.metadata.location.y += drag_event.delta.y;
                debug!("Moved node {} by {:?}", node.element_id, drag_event.delta);
            }
        }
    }

    pub fn get_box_selection_bounds(&self) -> Option<(Vec2, Vec2)> {
        if let Some(drag_state) = &self.current_drag {
            if drag_state.operation == DragOperation::BoxSelection {
                let start = drag_state.start_position;
                let end = drag_state.current_position;

                let min = Vec2::new(start.x.min(end.x), start.y.min(end.y));
                let max = Vec2::new(start.x.max(end.x), start.y.max(end.y));

                return Some((min, max));
            }
        }
        None
    }

    pub fn select_nodes_in_box(
        nodes: &[ElementData],
        box_min: Vec2,
        box_max: Vec2,
    ) -> Vec<String> {
        nodes
            .iter()
            .filter(|node| {
                let pos_x = node.metadata.location.x;
                let pos_y = node.metadata.location.y;
                pos_x >= box_min.x
                    && pos_x <= box_max.x
                    && pos_y >= box_min.y
                    && pos_y <= box_max.y
            })
            .map(|node| node.element_id.clone())
            .collect()
    }
}