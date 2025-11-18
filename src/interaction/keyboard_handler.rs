use log::{info, debug};
use std::collections::HashMap;
use winit::{
    event::{KeyEvent, ElementState},
    keyboard::{PhysicalKey, KeyCode},
};

use crate::commands::UserCommand;
use super::selection::{SelectionState, SelectionChange};

#[derive(Debug, Clone, PartialEq)]
pub enum ShortcutAction {
    DeleteSelected,
    SelectAll,
    DeselectAll,
    CopySelected,
    Paste,
    Undo,
    Redo,
    Save,
    Open,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ToggleGrid,
    ToggleTheme,
    Custom(UserCommand),
}

pub struct KeyboardHandler {
    shortcuts: HashMap<(KeyCode, bool, bool), ShortcutAction>, // (key, ctrl, shift)
}

impl KeyboardHandler {
    pub fn new() -> Self {
        let mut shortcuts = HashMap::new();

        // File operations
        shortcuts.insert((KeyCode::KeyS, true, false), ShortcutAction::Save);
        shortcuts.insert((KeyCode::KeyO, true, false), ShortcutAction::Open);

        // Edit operations
        shortcuts.insert((KeyCode::Delete, false, false), ShortcutAction::DeleteSelected);
        shortcuts.insert((KeyCode::Backspace, false, false), ShortcutAction::DeleteSelected);
        shortcuts.insert((KeyCode::KeyA, true, false), ShortcutAction::SelectAll);
        shortcuts.insert((KeyCode::KeyD, true, false), ShortcutAction::DeselectAll);
        shortcuts.insert((KeyCode::KeyC, true, false), ShortcutAction::CopySelected);
        shortcuts.insert((KeyCode::KeyV, true, false), ShortcutAction::Paste);

        // Undo/Redo
        shortcuts.insert((KeyCode::KeyZ, true, false), ShortcutAction::Undo);
        shortcuts.insert((KeyCode::KeyZ, true, true), ShortcutAction::Redo); // Ctrl+Shift+Z
        shortcuts.insert((KeyCode::KeyY, true, false), ShortcutAction::Redo);

        // View operations
        shortcuts.insert((KeyCode::Equal, true, false), ShortcutAction::ZoomIn); // Ctrl++
        shortcuts.insert((KeyCode::Minus, true, false), ShortcutAction::ZoomOut); // Ctrl+-
        shortcuts.insert((KeyCode::Digit0, true, false), ShortcutAction::ZoomReset); // Ctrl+0
        shortcuts.insert((KeyCode::KeyG, false, false), ShortcutAction::ToggleGrid);
        shortcuts.insert((KeyCode::KeyT, true, false), ShortcutAction::ToggleTheme);

        Self { shortcuts }
    }

    pub fn handle_key_input(
        &self,
        key_event: KeyEvent,
        selection_state: &SelectionState,
        is_ctrl_pressed: bool,
        is_shift_pressed: bool,
    ) -> Option<ShortcutAction> {
        if key_event.state != ElementState::Pressed {
            return None;
        }

        if let PhysicalKey::Code(key_code) = key_event.physical_key {
            // Check for repeat events - we don't want to trigger actions on key repeat
            if key_event.repeat {
                return None;
            }

            let shortcut_key = (key_code, is_ctrl_pressed, is_shift_pressed);

            if let Some(action) = self.shortcuts.get(&shortcut_key) {
                debug!("Keyboard shortcut triggered: {:?}", action);

                // Some actions require valid selection
                match action {
                    ShortcutAction::DeleteSelected | ShortcutAction::CopySelected => {
                        if !selection_state.has_selection() {
                            debug!("Ignoring shortcut {:?} - no selection", action);
                            return None;
                        }
                    }
                    _ => {}
                }

                return Some(action.clone());
            }
        }

        None
    }

    pub fn execute_shortcut_action(
        action: &ShortcutAction,
        selection_state: &mut SelectionState,
    ) -> Option<(Vec<SelectionChange>, Vec<UserCommand>)> {
        let mut selection_changes = Vec::new();
        let mut commands = Vec::new();

        match action {
            ShortcutAction::DeleteSelected => {
                if selection_state.has_selection() {
                    // 根据选择的内容决定删除节点还是连接
                    if !selection_state.selected_nodes.is_empty() {
                        // 有节点被选中，删除节点
                        commands.push(UserCommand::RequestNodeDeletion);
                        info!("Delete key pressed - requesting deletion of {} selected nodes", selection_state.selected_nodes.len());
                    } else if !selection_state.selected_connections.is_empty() {
                        // 只有连接被选中，删除连接
                        commands.push(UserCommand::RequestConnectionDeletion);
                        info!("Delete key pressed - requesting deletion of {} selected connections", selection_state.selected_connections.len());
                    }
                }
            }

            ShortcutAction::SelectAll => {
                // This would need to be implemented with knowledge of all elements
                // For now, we'll just log it
                info!("Select all requested");
                // TODO: Implement select all functionality
            }

            ShortcutAction::DeselectAll => {
                let clear_changes = selection_state.clear_all();
                selection_changes.extend(clear_changes);
                info!("Deselected all elements");
            }

            ShortcutAction::CopySelected => {
                if selection_state.has_selection() {
                    let selected_ids = selection_state.get_all_selected_ids();
                    info!("Copied {} selected elements: {:?}", selected_ids.len(), selected_ids);
                    // TODO: Implement copy to clipboard
                }
            }

            ShortcutAction::Paste => {
                info!("Paste requested");
                // TODO: Implement paste from clipboard
            }

            ShortcutAction::Undo => {
                info!("Undo requested");
                commands.push(UserCommand::Undo);
            }

            ShortcutAction::Redo => {
                info!("Redo requested");
                commands.push(UserCommand::Redo);
            }

            ShortcutAction::Save => {
                info!("Save requested");
                commands.push(UserCommand::Save);
            }

            ShortcutAction::Open => {
                info!("Open requested");
                commands.push(UserCommand::Open);
            }

            ShortcutAction::ZoomIn => {
                commands.push(UserCommand::ZoomIn);
            }

            ShortcutAction::ZoomOut => {
                commands.push(UserCommand::ZoomOut);
            }

            ShortcutAction::ZoomReset => {
                commands.push(UserCommand::ZoomReset);
            }

            ShortcutAction::ToggleGrid => {
                info!("Toggle grid requested");
                // TODO: Implement grid toggle
            }

            ShortcutAction::ToggleTheme => {
                info!("Toggle theme requested");
                commands.push(UserCommand::ToggleTheme);
            }

            ShortcutAction::Custom(cmd) => {
                commands.push(cmd.clone());
            }
        }

        if !selection_changes.is_empty() || !commands.is_empty() {
            Some((selection_changes, commands))
        } else {
            None
        }
    }

    pub fn add_custom_shortcut(&mut self, key: KeyCode, ctrl: bool, shift: bool, action: ShortcutAction) {
        self.shortcuts.insert((key, ctrl, shift), action);
    }

    pub fn get_all_shortcuts(&self) -> Vec<((KeyCode, bool, bool), &ShortcutAction)> {
        self.shortcuts.iter().map(|(k, v)| (*k, v)).collect()
    }
}