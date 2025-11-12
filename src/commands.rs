use std::collections::HashMap;
use std::f32::EPSILON;
use bevy_color::{Color, ColorToComponents, LinearRgba, Oklcha, Srgba};
use glam::Vec2;
use itertools::Itertools;
use wgpu::util::DeviceExt;

use crate::app_state::State;
use crate::models::{};


#[allow(unused)]
#[derive(Debug)]
pub enum UserCommand {
    AttachCanvas(String),
    StateInitialized, // Notifies App that State setup is complete
    DestroyView,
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
        }
    }
}
