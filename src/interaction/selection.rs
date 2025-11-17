use std::collections::HashSet;
use serde::{Deserialize, Serialize};
use glam::Vec2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SelectionMode {
    #[default]
    Single,
    Multiple,
    Additive,   // Ctrl+click to add/remove from selection
    BoxSelect,  // Drag box to select multiple
}

#[derive(Debug, Clone, PartialEq)]
pub enum SelectionChange {
    NodeSelected(String),
    NodeDeselected(String),
    ConnectionSelected(String),
    ConnectionDeselected(String),
    AllCleared,
    MultipleSelection(Vec<String>), // For batch operations
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SelectionState {
    pub selected_nodes: HashSet<String>,
    pub selected_connections: HashSet<String>,
    pub selection_mode: SelectionMode,
    pub last_selected_id: Option<String>,
}

impl SelectionState {
    pub fn new() -> Self {
        Self {
            selected_nodes: HashSet::new(),
            selected_connections: HashSet::new(),
            selection_mode: SelectionMode::Single,
            last_selected_id: None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.selected_nodes.is_empty() && self.selected_connections.is_empty()
    }

    pub fn has_selection(&self) -> bool {
        !self.is_empty()
    }

    pub fn is_node_selected(&self, node_id: &str) -> bool {
        self.selected_nodes.contains(node_id)
    }

    pub fn is_connection_selected(&self, connection_id: &str) -> bool {
        self.selected_connections.contains(connection_id)
    }

    pub fn select_node(&mut self, node_id: String, mode: SelectionMode) -> Vec<SelectionChange> {
        let mut changes = Vec::new();

        match mode {
            SelectionMode::Single => {
                // Clear all previous selections
                for old_node in &self.selected_nodes {
                    if old_node != &node_id {
                        changes.push(SelectionChange::NodeDeselected(old_node.clone()));
                    }
                }
                for old_conn in &self.selected_connections {
                    changes.push(SelectionChange::ConnectionDeselected(old_conn.clone()));
                }

                self.selected_nodes.clear();
                self.selected_connections.clear();

                if !self.selected_nodes.contains(&node_id) {
                    self.selected_nodes.insert(node_id.clone());
                    changes.push(SelectionChange::NodeSelected(node_id.clone()));
                    self.last_selected_id = Some(node_id);
                }
            }

            SelectionMode::Additive => {
                if self.selected_nodes.contains(&node_id) {
                    self.selected_nodes.remove(&node_id);
                    changes.push(SelectionChange::NodeDeselected(node_id.clone()));
                } else {
                    self.selected_nodes.insert(node_id.clone());
                    changes.push(SelectionChange::NodeSelected(node_id.clone()));
                    self.last_selected_id = Some(node_id);
                }
            }

            _ => {
                // For Multiple and BoxSelect, just add without clearing
                self.selected_nodes.insert(node_id.clone());
                changes.push(SelectionChange::NodeSelected(node_id.clone()));
                self.last_selected_id = Some(node_id);
            }
        }

        changes
    }

    pub fn select_connection(&mut self, connection_id: String, mode: SelectionMode) -> Vec<SelectionChange> {
        let mut changes = Vec::new();

        match mode {
            SelectionMode::Single => {
                // Clear all previous selections
                for old_node in &self.selected_nodes {
                    changes.push(SelectionChange::NodeDeselected(old_node.clone()));
                }
                for old_conn in &self.selected_connections {
                    if old_conn != &connection_id {
                        changes.push(SelectionChange::ConnectionDeselected(old_conn.clone()));
                    }
                }

                self.selected_nodes.clear();
                self.selected_connections.clear();

                if !self.selected_connections.contains(&connection_id) {
                    self.selected_connections.insert(connection_id.clone());
                    changes.push(SelectionChange::ConnectionSelected(connection_id.clone()));
                    self.last_selected_id = Some(connection_id);
                }
            }

            SelectionMode::Additive => {
                if self.selected_connections.contains(&connection_id) {
                    self.selected_connections.remove(&connection_id);
                    changes.push(SelectionChange::ConnectionDeselected(connection_id.clone()));
                } else {
                    self.selected_connections.insert(connection_id.clone());
                    changes.push(SelectionChange::ConnectionSelected(connection_id.clone()));
                    self.last_selected_id = Some(connection_id);
                }
            }

            _ => {
                self.selected_connections.insert(connection_id.clone());
                changes.push(SelectionChange::ConnectionSelected(connection_id.clone()));
                self.last_selected_id = Some(connection_id);
            }
        }

        changes
    }

    pub fn select_nodes_in_box(&mut self, node_ids: Vec<String>, mode: SelectionMode) -> Vec<SelectionChange> {
        let mut changes = Vec::new();

        if mode == SelectionMode::Single || mode == SelectionMode::BoxSelect {
            // For box select, replace current selection
            for old_node in &self.selected_nodes {
                if !node_ids.contains(old_node) {
                    changes.push(SelectionChange::NodeDeselected(old_node.clone()));
                }
            }
            self.selected_nodes.clear();
        }

        // Add all nodes in box
        for node_id in &node_ids {
            if !self.selected_nodes.contains(node_id) {
                self.selected_nodes.insert(node_id.clone());
                changes.push(SelectionChange::NodeSelected(node_id.clone()));
            }
        }

        if !node_ids.is_empty() {
            self.last_selected_id = Some(node_ids.last().unwrap().clone());
        }

        changes
    }

    pub fn clear_all(&mut self) -> Vec<SelectionChange> {
        let mut changes = Vec::new();

        for node_id in &self.selected_nodes {
            changes.push(SelectionChange::NodeDeselected(node_id.clone()));
        }
        for connection_id in &self.selected_connections {
            changes.push(SelectionChange::ConnectionDeselected(connection_id.clone()));
        }

        self.selected_nodes.clear();
        self.selected_connections.clear();
        self.last_selected_id = None;
        changes.push(SelectionChange::AllCleared);

        changes
    }

    pub fn delete_selected(&mut self) -> Vec<String> {
        let mut deleted_ids = Vec::new();

        // Collect all selected IDs
        deleted_ids.extend(self.selected_nodes.iter().cloned());
        deleted_ids.extend(self.selected_connections.iter().cloned());

        // Clear selection
        self.clear_all();

        deleted_ids
    }

    pub fn get_all_selected_ids(&self) -> Vec<String> {
        let mut all_ids = Vec::new();
        all_ids.extend(self.selected_nodes.iter().cloned());
        all_ids.extend(self.selected_connections.iter().cloned());
        all_ids
    }

    pub fn count(&self) -> usize {
        self.selected_nodes.len() + self.selected_connections.len()
    }

    // Helper method to check if a point is within the selection box
    pub fn is_point_in_selection_box(&self, point: Vec2, box_min: Vec2, box_max: Vec2) -> bool {
        point.x >= box_min.x && point.x <= box_max.x &&
        point.y >= box_min.y && point.y <= box_max.y
    }
}

#[cfg(target_arch = "wasm32")]
pub fn call_js_selection_changed_callback(selected_ids: Vec<String>) {
    use crate::call_js_node_selected_callback;

    // For now, call the existing callback for each selected node
    // TODO: Update this to call a more comprehensive selection callback
    for node_id in selected_ids {
        call_js_node_selected_callback(node_id);
    }
}