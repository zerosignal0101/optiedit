// src/commands.rs
use std::collections::HashMap;
use std::f32::EPSILON;
use bevy_color::{Color, ColorToComponents, LinearRgba, Oklcha, Srgba};
use glam::Vec2;
use itertools::Itertools;
use wgpu::util::DeviceExt;

use crate::app_state::State;
use crate::models::{};

// Import the helper function from lib.rs
#[cfg(target_arch = "wasm32")]
use crate::call_js_node_selected_callback;


#[allow(unused)]
#[derive(Debug)]
pub enum UserCommand {
    AttachCanvas(String),
    StateInitialized, // Notifies App that State setup is complete
    DestroyView,
    // ++ NEW: Command to simulate a node selection and send it to JS
    SimulateNodeSelection(String),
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
            // ++ NEW: Handle the simulation command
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
        }
    }
}
