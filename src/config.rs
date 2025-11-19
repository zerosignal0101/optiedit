// Unified configuration management for OptiEdit
// This module contains centralized configuration parameters for various subsystems

use std::sync::OnceLock;
use bevy_color::{Color, Hsla, LinearRgba};

/// Application theme variants
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

/// Network node types
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeType {
    Transceiver,
    Roadm,
    Edfa,
    Fiber,
    RamanFiber,
    Fused,
}

/// Node interaction states
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeState {
    Normal,
    Hover,
    Selected,
}

/// Connection types for directional visualization
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectionType {
    Undirected = 0,    // Simple line without direction
    Directed = 1,      // Line with arrow showing direction
    Bidirectional = 2, // Line with arrows on both ends
}

/// Context menu types for different interaction scenarios
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextMenuType {
    EmptySpace,     // Right-click on empty canvas area
    Node,           // Right-click on a node
    Connection,     // Right-click on a connection
    Multiple,       // Right-click with multiple selections
}

/// Available actions in context menus
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextMenuAction {
    // Node actions
    AddNode(NodeType),
    DeleteNode,
    EditNodeProperties,
    CopyNode,
    CutNode,
    PasteNode,

    // Connection actions
    DeleteConnection,
    EditConnectionProperties,

    // General actions
    SelectAll,
    ClearSelection,
    Paste,           // For general pasting

    // Separator (visual divider in menu)
    Separator,

    // Sub-menu headers
    Header(String),
}

impl ConnectionType {
    pub fn from_u32(value: u32) -> Self {
        match value {
            0 => ConnectionType::Undirected,
            1 => ConnectionType::Directed,
            2 => ConnectionType::Bidirectional,
            _ => ConnectionType::Directed, // Default fallback
        }
    }
}

/// Grid configuration parameters
#[derive(Debug, Clone)]
pub struct GridConfig {
    /// Distance between small grid lines
    pub small_step: f32,
    /// Distance between large grid lines (major grid)
    pub large_step: f32,
    /// Grid extends from -range to +range in both X and Y directions
    pub range: f32,
}

impl Default for GridConfig {
    fn default() -> Self {
        Self {
            small_step: 50.0,
            large_step: 200.0,
            range: 4000.0,
        }
    }
}

impl GridConfig {
    /// Create a new grid configuration
    pub fn new(small_step: f32, large_step: f32, range: f32) -> Self {
        Self {
            small_step,
            large_step,
            range,
        }
    }

    /// Get the number of lines per direction
    pub fn lines_per_direction(&self) -> u32 {
        (2.0 * self.range / self.small_step) as u32 + 1
    }

    /// Get the total number of lines (vertical + horizontal)
    pub fn total_lines(&self) -> u32 {
        self.lines_per_direction() * 2
    }

    /// Get the total number of indices for drawing
    pub fn total_indices(&self) -> u32 {
        self.total_lines() * 2 // Each line has 2 vertices
    }
}

/// Color theme configuration for network topology visualization
#[derive(Debug, Clone)]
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

    /// Get the grid color based on grid type (small vs large lines)
    pub fn get_grid_color(&self, grid_type: u32) -> Color {
        if grid_type == 1 {
            self.grid_large // Large grid lines
        } else {
            self.grid_small // Small grid lines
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
        match s.to_lowercase().as_str() {
            "transceiver" => NodeType::Transceiver,
            "roadm" => NodeType::Roadm,
            "edfa" => NodeType::Edfa,
            "fiber" => NodeType::Fiber,
            "ramanfiber" => NodeType::RamanFiber,
            "raman_fiber" => NodeType::RamanFiber,
            "fused" => NodeType::Fused,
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

    /// Get minimum screen radius required for text label display based on node type
    /// Smaller nodes like Fiber and Fused require higher zoom levels to show labels
    pub fn get_min_label_display_radius(node_type: NodeType) -> f32 {
        match node_type {
            // Large nodes - show labels earlier (at lower zoom)
            NodeType::Roadm => 20.0,       // Large rectangular nodes
            NodeType::Transceiver => 25.0, // Medium circular nodes

            // Medium nodes - moderate zoom required
            NodeType::Edfa => 50.0,        // Medium rectangular nodes
            NodeType::RamanFiber => 50.0,  // Medium circular nodes

            // Small nodes - require high zoom to show labels
            NodeType::Fiber => 50.0,       // Small rectangular nodes (like "Fiber Fused Edfa")
            NodeType::Fused => 50.0,       // Small circular nodes
        }
    }

    /// Check if a node type should display its label based on current screen radius
    /// This provides fine-grained control over label visibility
    pub fn should_display_label(node_type: NodeType, screen_radius: f32) -> bool {
        let min_radius = Self::get_min_label_display_radius(node_type);
        screen_radius >= min_radius
    }
}

// Utility functions for color manipulation
pub fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let a: LinearRgba = a.into();
    let b: LinearRgba = b.into();
    let result = LinearRgba::new(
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

// Implement TryFrom for NodeType to support conversion from u32
impl std::convert::TryFrom<u32> for NodeType {
    type Error = ();

    fn try_from(value: u32) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(NodeType::Transceiver),
            1 => Ok(NodeType::Roadm),
            2 => Ok(NodeType::Edfa),
            3 => Ok(NodeType::Fiber),
            4 => Ok(NodeType::RamanFiber),
            5 => Ok(NodeType::Fused),
            _ => Err(()),
        }
    }
}

/// Application-wide configuration
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub grid: GridConfig,
    pub theme: Theme,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            grid: GridConfig::default(),
            theme: Theme::Dark,
        }
    }
}

impl AppConfig {
    /// Create a new application configuration
    pub fn new() -> Self {
        Self::default()
    }

    /// Create a configuration with custom grid settings
    pub fn with_grid(grid_config: GridConfig) -> Self {
        Self {
            grid: grid_config,
            theme: Theme::Dark,
        }
    }

    /// Create a configuration with custom theme
    pub fn with_theme(theme: Theme) -> Self {
        Self {
            grid: GridConfig::default(),
            theme,
        }
    }

    /// Create a configuration with both custom grid and theme
    pub fn with_grid_and_theme(grid_config: GridConfig, theme: Theme) -> Self {
        Self {
            grid: grid_config,
            theme,
        }
    }

    /// Get the color theme based on the current theme setting
    pub fn get_color_theme(&self) -> ColorTheme {
        ColorTheme::new(self.theme)
    }
}

use std::sync::Mutex;

/// Global configuration instance with Mutex for dynamic updates
static GLOBAL_CONFIG: Mutex<Option<AppConfig>> = Mutex::new(None);

/// Initialize the global configuration
pub fn init_config(config: AppConfig) {
    // Update the global config with new values
    if let Ok(mut global_config) = GLOBAL_CONFIG.lock() {
        *global_config = Some(config);
    }
}

/// Get the global configuration
pub fn get_config() -> AppConfig {
    GLOBAL_CONFIG.lock().unwrap().clone().unwrap_or_else(AppConfig::default)
}

/// Get the grid configuration from the global config
pub fn get_grid_config() -> GridConfig {
    get_config().grid
}

/// Get the color theme from the global config
pub fn get_color_theme() -> ColorTheme {
    get_config().get_color_theme()
}