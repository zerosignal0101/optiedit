// src/commands.rs
use crate::app_state::State;

// Import the helper function from lib.rs
#[cfg(target_arch = "wasm32")]
use crate::call_js_node_selected_callback;


#[allow(unused)]
#[derive(Debug, Clone, PartialEq)]
pub enum UserCommand {
    AttachCanvas(String),
    StateInitialized, // Notifies App that State setup is complete
    DestroyView,

    // Simulation commands
    SimulateNodeSelection(String),

    // Interaction commands
    MouseClick { screen_pos: [f32; 2], world_pos: [f32; 2], ctrl_pressed: bool },
    MouseRelease { screen_pos: [f32; 2], world_pos: [f32; 2] },
    MouseMove { screen_pos: [f32; 2], world_pos: [f32; 2] },
    MouseRightClick { screen_pos: [f32; 2], world_pos: [f32; 2] },

    // Selection commands
    SelectElement(String),
    DeselectElement(String),
    ClearSelection,

    // Keyboard shortcuts
    Undo,
    Redo,
    Save,
    Open,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ToggleTheme,

    // Drag and drop
    DragStart { element_id: String, start_pos: [f32; 2] },
    DragUpdate { delta: [f32; 2] },
    DragEnd,

    // View commands
    PanCamera { delta: [f32; 2] },
}

impl State {
    pub fn process_command(&mut self, command: UserCommand) {
        match command {
            UserCommand::StateInitialized => {
                // ...
            }
            UserCommand::AttachCanvas (_) => {
                // ...
            }
            UserCommand::DestroyView => {
                // ...
            }

            // Handle the simulation command
            UserCommand::SimulateNodeSelection(node_id) => {
                log::info!("WASM: Simulating node selection for ID: {}", node_id);
                // In a real app, you'd determine this ID based on internal logic.
                // Here, we just pass what was given.

                #[cfg(target_arch = "wasm32")]
                {
                    // Call the JS callback if it's registered
                    call_js_node_selected_callback(node_id);
                }
            }

            // Interaction commands will be handled by the interaction manager
            UserCommand::MouseClick { .. } => {
                // TODO: Delegate to interaction manager
                log::info!("Mouse click command received");
            }
            UserCommand::MouseRelease { .. } => {
                // TODO: Delegate to interaction manager
                log::info!("Mouse release command received");
            }
            UserCommand::MouseMove { .. } => {
                // TODO: Delegate to interaction manager
            }
            UserCommand::MouseRightClick { .. } => {
                // TODO: Delegate to interaction manager
                log::info!("Mouse right click command received");
            }

            UserCommand::SelectElement(element_id) => {
                log::info!("Element selected: {}", element_id);
                #[cfg(target_arch = "wasm32")]
                call_js_node_selected_callback(element_id);
            }

            UserCommand::DeselectElement(element_id) => {
                log::info!("Element deselected: {}", element_id);
            }

            UserCommand::ClearSelection => {
                log::info!("Selection cleared");
            }

            UserCommand::ZoomIn => {
                self.camera.zoom_by(1.2, self.camera.screen_to_world(self.mouse_current_pos_screen));
                self.camera_needs_update = true;
            }

            UserCommand::ZoomOut => {
                self.camera.zoom_by(0.8, self.camera.screen_to_world(self.mouse_current_pos_screen));
                self.camera_needs_update = true;
            }

            UserCommand::ZoomReset => {
                self.camera.reset_zoom();
                self.camera_needs_update = true;
            }

            UserCommand::ToggleTheme => {
                log::info!("Theme toggle requested");
                // TODO: Implement theme toggle
            }

            // Camera panning
            UserCommand::PanCamera { delta } => {
                let delta_vec = glam::Vec2::new(delta[0], delta[1]);
                self.camera.pan_by(delta_vec);
                self.camera_needs_update = true;
            }

            // Drag and drop commands
            UserCommand::DragStart { element_id, start_pos } => {
                log::info!("Drag started for element: {} at {:?}", element_id, start_pos);
                // TODO: Implement drag start logic
            }

            UserCommand::DragUpdate { delta } => {
                log::debug!("Drag update delta: {:?}", delta);
                // TODO: Implement drag update logic
            }

            UserCommand::DragEnd => {
                log::info!("Drag ended");
                // TODO: Implement drag end logic
            }

            // Other commands
            UserCommand::Undo => {
                log::info!("Undo requested");
                // TODO: Implement undo
            }

            UserCommand::Redo => {
                log::info!("Redo requested");
                // TODO: Implement redo
            }

            UserCommand::Save => {
                log::info!("Save requested");
                // TODO: Implement save
            }

            UserCommand::Open => {
                log::info!("Open requested");
                // TODO: Implement open
            }
        }
    }
}
