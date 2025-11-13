# OptiEdit Project Structure

## Overview

OptiEdit is a WebGPU-based network topology visualization system written in Rust, supporting both native desktop and WebAssembly (WASM) targets.

## Directory Structure

```
src/
├── lib.rs                    # Public API interface and WASM bindings
├── main.rs                   # Native application entry point
├── app_state.rs              # Central state management (State struct)
├── camera.rs                 # 2D camera system with pan/zoom
├── commands.rs               # User command system for WASM-JS communication
├── config.rs                 # ✅ Unified configuration management (grid, themes, colors)
├── texture.rs                # Texture loading and depth texture creation
├── render_main.rs            # Main render loop implementation
├── models.rs                 # Placeholder for fundamental model definitions
│
├── scene/                    # Network topology visualization core
│   ├── mod.rs               # Module exports
│   ├── network.rs           # ✅ Topology data structures
│   ├── element.rs           # ✅ Network element definitions
│   ├── connection.rs        # ✅ Connection data structures
│   ├── topology.rs          # 🆕 Topology state manager
│   ├── renderer.rs          # ✅ WebGPU topology rendering
│   ├── interaction.rs       # 🆕 Mouse/keyboard interactions
│   ├── styles.rs            # 🆕 Visual styling and themes
│   └── layout.rs            # 🆕 Auto-layout algorithms
│
├── render/                   # ✅ Rendering system
│   ├── mod.rs               # Module exports
│   ├── pipelines.rs         # ✅ WebGPU render pipelines with theme-aware grid colors
│   ├── vertex_types.rs      # ✅ Vertex data structures
│   ├── shaders.rs           # ✅ Shader management
│   └── text_system.rs       # ✅ Text rendering integration
│
├── interaction/              # 🆕 Interaction handling
│   ├── mod.rs               # Module exports
│   ├── mouse_handler.rs     # Mouse event processing
│   ├── keyboard_handler.rs  # Keyboard event processing
│   ├── selection.rs         # Element selection system
│   └── drag_drop.rs         # Drag and drop handling
│
└── utils/                    # ✅ Utility modules
    ├── mod.rs               # Module exports (colors moved to config.rs)
    ├── math.rs              # 🆕 Mathematical utilities
    └── performance.rs       # 🆕 Performance monitoring
```

## Module Status

### ✅ Implemented
- **Core WebGPU infrastructure**: Surface, device, queue management
- **Camera system**: 2D orthographic camera with pan/zoom
- **Text rendering**: Integration with glyphon
- **Data structures**: Topology data definitions
- **WASM bindings**: Basic JavaScript API
- **Unified Configuration System**: Centralized config management in `src/config.rs`
  - **GridConfig**: Configurable grid geometry (step sizes, range)
  - **ColorTheme**: Complete theming system with Light/Dark modes
  - **Theme-aware Grid Colors**: Grid colors automatically adapt to theme
  - **Global Configuration**: Thread-safe configuration using `OnceLock`
- **Rendering System**: Complete WebGPU pipeline with theme integration
  - **Grid rendering**: Theme-aware color generation
  - **Node rendering**: Instance-based rendering with configurable colors
  - **Connection rendering**: Full topology visualization
  - **Shader management**: WGSL shader compilation and usage

### 🆕 Placeholder (Ready for Development)
- **interaction/**: Mouse, keyboard, selection, drag-drop
- **utils/**: Math, performance utilities (colors moved to config.rs)
- **scene/topology.rs**: Topology state management
- **scene/interaction.rs**: Scene interaction handling
- **scene/layout.rs**: Layout algorithms

## Build Commands

### Native Development
```bash
export RUST_LOG='info'
cargo run
cargo build --release
```

### WebAssembly Development
```bash
wasm-pack build --target bundler --out-dir pkg
```

### Testing
```bash
cargo test
wasm-pack test --headless --firefox
```

## Architecture Principles

1. **Separation of Concerns**
   - WASM (Rust): High-performance rendering, interactions, viewport management
   - Vue 3 (JavaScript): UI components, data management, authentication, CRUD

2. **Callback-Based Operations**
   - All CRUD operations trigger JavaScript callbacks
   - Authentication handled in Vue 3 layer
   - WASM focuses purely on visualization and interaction

3. **Unified Configuration Management**
   - **Centralized**: All configuration in `src/config.rs` - no hardcoded values
   - **Theme-Driven**: Colors adapt to Light/Dark themes automatically
   - **Type-Safe**: Strongly typed configuration with Rust's type system
   - **Thread-Safe**: Uses `OnceLock` for WASM-compatible global state
   - **Extensible**: Easy to add new configuration parameters

## Configuration System

### Design Philosophy
The configuration system follows these principles:
- **No Hardcoded Values**: All visual parameters are configurable
- **Theme Consistency**: Colors automatically adapt to theme changes
- **Global Access**: Thread-safe global configuration access
- **Ease of Use**: Simple API for common configuration tasks

### Key Components

#### GridConfig
```rust
pub struct GridConfig {
    pub small_step: f32,    // Distance between small grid lines (default: 50.0)
    pub large_step: f32,    // Distance between large grid lines (default: 200.0)
    pub range: f32,         // Grid extends from -range to +range (default: 4000.0)
}
```

#### ColorTheme
- **Light Mode**: Light colors optimized for bright environments
- **Dark Mode**: Dark colors optimized for low-light environments
- **Automatic Grid Colors**: Grid colors change with theme
  - Light: Small (#f4f4f4), Large (#e0e0e0)
  - Dark: Small (#525252), Large (#6f6f6f)

#### Global API
```rust
// Initialize custom configuration
init_config(AppConfig::with_theme(Theme::Light));

// Get current configuration
let grid_config = get_grid_config();
let color_theme = get_color_theme();
```

### Benefits
1. **Maintainability**: Single source of truth for all configuration
2. **Consistency**: Theme changes automatically update all visual elements
3. **Flexibility**: Easy to customize grid density, colors, and themes
4. **Performance**: Configuration loaded once at startup
5. **WASM Compatibility**: Thread-safe design works in browser environment

## Development Roadmap

### ✅ Phase 1: Core Rendering System (Completed)
- ✅ Node rendering (circles, rectangles) with theme-aware colors
- ✅ Connection rendering (lines with styles)
- ✅ Grid background system with theme-aware colors
- ✅ Text integration for labels
- ✅ Unified configuration system with theme support

### Phase 2: Interaction System (Priority: High)
- 🆕 Mouse interactions (click, hover, drag-drop)
- 🆕 Selection system (single/multi)
- 🆕 Keyboard shortcuts
- 🆕 Context menus

### Phase 3: Data Integration (Priority: Medium)
- ✅ Topology loading from FullTopologyData
- 🆕 Position synchronization with JavaScript
- 🆕 Selection callbacks
- ✅ Viewport controls (pan/zoom implemented)

### Phase 4: Advanced Features (Priority: Low)
- 🆕 Performance optimization
- 🆕 Layout algorithms
- 🆕 Animation system
- 🆕 Export capabilities

### Recent Architectural Changes

**Configuration System Migration (Latest):**
- ✅ Moved from `src/utils/colors.rs` to unified `src/config.rs`
- ✅ Grid colors now theme-dependent (Light/Dark modes)
- ✅ Removed hardcoded values from rendering pipeline
- ✅ Thread-safe global configuration using `OnceLock`
- ✅ Simplified API for configuration management

**Benefits of New Architecture:**
- **Single Source of Truth**: All configuration in one place
- **Theme Consistency**: Automatic color adaptation
- **Easy Customization**: Simple API for grid and theme changes
- **Maintainability**: Centralized configuration management

## Notes

- All new modules are ready for development with proper structure
- The project compiles successfully for both native and WASM targets
- Module exports are properly configured in `mod.rs` files
- The codebase follows Rust best practices and WebGPU patterns
- **Configuration System**: All visual parameters are now configurable through `src/config.rs`
- **Theme Support**: Full Light/Dark theme support with automatic color adaptation
- **No Hardcoded Values**: Grid colors, sizes, and all visual parameters are configurable
- **WASM Compatibility**: Thread-safe configuration system works in browser environments