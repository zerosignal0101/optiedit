// Color system and theme management for network topology visualization
// Based on Carbon Design System colors provided by Vue 3 frontend

use bevy_color::{Color, Hsla, Srgba};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeType {
    Transceiver,
    Roadm,
    Edfa,
    Fiber,
    RamanFiber,
    Fused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeState {
    Normal,
    Hover,
    Selected,
}

pub struct ColorTheme {
    pub theme: Theme,
    // Node colors for each type and state
    pub node_colors: [[Color; 3]; 6], // [NodeType][NodeState]
    // Grid colors
    pub grid_small: Color,
    pub grid_large: Color,
    // Connection colors
    pub connection_normal: Color,
    pub connection_selected: Color,
    // Text colors
    pub text_primary: Color,
    pub text_secondary: Color,
    // Background colors
    pub background: Color,
}

impl ColorTheme {
    pub fn new(theme: Theme) -> Self {
        match theme {
            Theme::Light => Self::light_theme(),
            Theme::Dark => Self::dark_theme(),
        }
    }

    fn light_theme() -> Self {
        Self {
            theme: Theme::Light,
            node_colors: [
                // Transceiver - Blue
                [
                    Color::srgb(0.059, 0.392, 0.996),  // blue[60] #0f62fe
                    Color::srgb(0.122, 0.533, 1.0),   // blue[50] #4589ff (hover)
                    Color::srgb(0.059, 0.392, 0.996), // blue[60] (selected)
                ],
                // Roadm - Teal
                [
                    Color::srgb(0.0, 0.490, 0.470),    // teal[60] #007d79
                    Color::srgb(0.0, 0.616, 0.604),    // teal[50] #009d9a (hover)
                    Color::srgb(0.0, 0.490, 0.470),    // teal[60] (selected)
                ],
                // Edfa - Magenta
                [
                    Color::srgb(0.812, 0.149, 0.439),  // magenta[80] #d02670
                    Color::srgb(0.624, 0.094, 0.325),  // magenta[70] #9f1853 (hover)
                    Color::srgb(0.812, 0.149, 0.439),  // magenta[80] (selected)
                ],
                // Fiber - Cyan
                [
                    Color::srgb(0.0, 0.447, 0.765),    // cyan[70] #0072c3
                    Color::srgb(0.071, 0.573, 0.906),  // cyan[60] #1192e8 (hover)
                    Color::srgb(0.0, 0.447, 0.765),    // cyan[70] (selected)
                ],
                // RamanFiber - Default (Gray)
                [
                    Color::srgb(0.553, 0.553, 0.553),  // gray[50] #8d8d8d
                    Color::srgb(0.435, 0.435, 0.435),  // gray[60] #6f6f6f (hover)
                    Color::srgb(0.553, 0.553, 0.553),  // gray[50] (selected)
                ],
                // Fused - Gray
                [
                    Color::srgb(0.776, 0.776, 0.776),  // gray[30] #c6c6c6
                    Color::srgb(0.624, 0.624, 0.624),  // gray[40] #a8a8a8 (hover)
                    Color::srgb(0.776, 0.776, 0.776),  // gray[30] (selected)
                ],
            ],
            grid_small: Color::srgb(0.957, 0.957, 0.957),  // gray[10] #f4f4f4
            grid_large: Color::srgb(0.875, 0.875, 0.875),  // gray[20] #e0e0e0
            connection_normal: Color::srgb(0.435, 0.435, 0.435),  // gray[60] #6f6f6f
            connection_selected: Color::srgb(0.059, 0.392, 0.996), // blue[60] #0f62fe
            text_primary: Color::srgb(0.149, 0.149, 0.149),       // gray[90] #262626
            text_secondary: Color::srgb(0.435, 0.435, 0.435),     // gray[60] #6f6f6f
            background: Color::srgb(1.0, 1.0, 1.0),               // white #ffffff
        }
    }

    fn dark_theme() -> Self {
        Self {
            theme: Theme::Dark,
            node_colors: [
                // Transceiver - Blue
                [
                    Color::srgb(0.271, 0.537, 1.0),   // blue[50] #4589ff
                    Color::srgb(0.122, 0.533, 1.0),   // blue[50] #4589ff (hover)
                    Color::srgb(0.271, 0.537, 1.0),   // blue[50] (selected)
                ],
                // Roadm - Teal
                [
                    Color::srgb(0.0, 0.616, 0.604),    // teal[50] #009d9a
                    Color::srgb(0.0, 0.616, 0.604),    // teal[50] #009d9a (hover)
                    Color::srgb(0.0, 0.616, 0.604),    // teal[50] (selected)
                ],
                // Edfa - Magenta
                [
                    Color::srgb(0.624, 0.094, 0.325),  // magenta[70] #9f1853
                    Color::srgb(0.624, 0.094, 0.325),  // magenta[70] #9f1853 (hover)
                    Color::srgb(0.624, 0.094, 0.325),  // magenta[70] (selected)
                ],
                // Fiber - Cyan
                [
                    Color::srgb(0.071, 0.573, 0.906),  // cyan[60] #1192e8
                    Color::srgb(0.071, 0.573, 0.906),  // cyan[60] #1192e8 (hover)
                    Color::srgb(0.071, 0.573, 0.906),  // cyan[60] #1192e8 (selected)
                ],
                // RamanFiber - Default (Gray)
                [
                    Color::srgb(0.435, 0.435, 0.435),  // gray[50] #7a7a7a
                    Color::srgb(0.369, 0.369, 0.369),  // gray[60] #5e5e5e (hover)
                    Color::srgb(0.435, 0.435, 0.435),  // gray[50] (7a7a7a)
                ],
                // Fused - Gray
                [
                    Color::srgb(0.322, 0.322, 0.322),  // gray[70] #525252
                    Color::srgb(0.396, 0.396, 0.396),  // gray[60] #6f6f6f (hover)
                    Color::srgb(0.322, 0.322, 0.322),  // gray[70] (selected)
                ],
            ],
            grid_small: Color::srgb(0.322, 0.322, 0.322),  // gray[70] #525252
            grid_large: Color::srgb(0.435, 0.435, 0.435),  // gray[60] #6f6f6f
            connection_normal: Color::srgb(0.776, 0.776, 0.776),  // gray[30] #c6c6c6
            connection_selected: Color::srgb(0.271, 0.537, 1.0),   // blue[50] #4589ff
            text_primary: Color::srgb(0.957, 0.957, 0.957),       // gray[10] #f4f4f4
            text_secondary: Color::srgb(0.776, 0.776, 0.776),     // gray[30] #c6c6c6
            background: Color::srgb(0.086, 0.086, 0.086),         // gray[100] #161616
        }
    }

    pub fn get_node_color(&self, node_type: NodeType, state: NodeState) -> Color {
        let type_idx = match node_type {
            NodeType::Transceiver => 0,
            NodeType::Roadm => 1,
            NodeType::Edfa => 2,
            NodeType::Fiber => 3,
            NodeType::RamanFiber => 4,
            NodeType::Fused => 5,
        };

        let state_idx = match state {
            NodeState::Normal => 0,
            NodeState::Hover => 1,
            NodeState::Selected => 2,
        };

        self.node_colors[type_idx][state_idx]
    }

    pub fn node_type_from_string(s: &str) -> NodeType {
        match s {
            "Transceiver" => NodeType::Transceiver,
            "Roadm" => NodeType::Roadm,
            "Edfa" => NodeType::Edfa,
            "Fiber" => NodeType::Fiber,
            "RamanFiber" => NodeType::RamanFiber,
            "Fused" => NodeType::Fused,
            _ => NodeType::RamanFiber, // Default fallback
        }
    }

    pub fn get_node_size(node_type: NodeType) -> (f32, f32) {
        match node_type {
            NodeType::Transceiver => (36.0, 36.0),    // Radius 18px
            NodeType::Roadm => (48.0, 48.0),         // Radius 24px
            NodeType::Edfa => (32.0, 24.0),          // 32×24px
            NodeType::Fiber => (28.0, 18.0),         // 28×18px
            NodeType::RamanFiber => (30.0, 30.0),    // Default size
            NodeType::Fused => (24.0, 24.0),         // Radius 12px
        }
    }

    pub fn get_node_z_index(node_type: NodeType) -> u32 {
        match node_type {
            NodeType::Roadm => 2, // Roadm has zIndex: 2
            _ => 1,               // Default zIndex
        }
    }

    pub fn get_text_size(node_type: NodeType) -> f32 {
        match node_type {
            NodeType::Fiber => 10.0,  // Fiber has font size 10px
            _ => 12.0,                // Default font size
        }
    }

    pub fn get_fiber_color() -> Color {
        // Special color for fiber connections
        Color::srgb(0.071, 0.573, 0.906) // cyan[60] #1192e8
    }
}

// Utility functions for color manipulation
pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let a: Srgba = a.into();
    let b: Srgba = b.into();
    let result = Srgba::new(
        a.red + (b.red - a.red) * t,
        a.green + (b.green - a.green) * t,
        a.blue + (b.blue - a.blue) * t,
        a.alpha + (b.alpha - a.alpha) * t,
    );
    result.into()
}

pub fn adjust_brightness(color: Color, factor: f32) -> Color {
    let hsla: Hsla = color.into();
    let result = Hsla::hsl(hsla.hue, hsla.saturation, (hsla.lightness * factor).clamp(0.0, 1.0));
    result.into()
}