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
│   ├── renderer.rs          # 🆕 WebGPU topology rendering
│   ├── interaction.rs       # 🆕 Mouse/keyboard interactions
│   ├── styles.rs            # 🆕 Visual styling and themes
│   └── layout.rs            # 🆕 Auto-layout algorithms
│
├── render/                   # 🆕 Rendering system
│   ├── mod.rs               # Module exports
│   ├── pipelines.rs         # WebGPU render pipelines
│   ├── vertex_types.rs      # Vertex data structures
│   ├── shaders.rs           # Shader management
│   └── text_system.rs       # Text rendering integration
│
├── interaction/              # 🆕 Interaction handling
│   ├── mod.rs               # Module exports
│   ├── mouse_handler.rs     # Mouse event processing
│   ├── keyboard_handler.rs  # Keyboard event processing
│   ├── selection.rs         # Element selection system
│   └── drag_drop.rs         # Drag and drop handling
│
└── utils/                    # 🆕 Utility modules
    ├── mod.rs               # Module exports
    ├── colors.rs            # Color management (Carbon Design)
    ├── math.rs              # Mathematical utilities
    └── performance.rs       # Performance monitoring
```

## Module Status

### ✅ Implemented
- **Core WebGPU infrastructure**: Surface, device, queue management
- **Camera system**: 2D orthographic camera with pan/zoom
- **Text rendering**: Integration with glyphon
- **Data structures**: Topology data definitions
- **WASM bindings**: Basic JavaScript API

### 🆕 Placeholder (Ready for Development)
- **render/**: WebGPU rendering pipelines and shaders
- **interaction/**: Mouse, keyboard, selection, drag-drop
- **utils/**: Colors, math, performance utilities
- **scene/topology.rs**: Topology state management
- **scene/renderer.rs**: Topology-specific rendering
- **scene/interaction.rs**: Scene interaction handling
- **scene/styles.rs**: Styling and theming
- **scene/layout.rs**: Layout algorithms

## Build Commands

### Native Development
```bash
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

## Development Roadmap

### Phase 1: Core Rendering System (Priority: High)
- Node rendering (circles, rectangles)
- Connection rendering (lines with styles)
- Grid background system
- Text integration for labels

### Phase 2: Interaction System (Priority: High)
- Mouse interactions (click, hover, drag-drop)
- Selection system (single/multi)
- Keyboard shortcuts
- Context menus

### Phase 3: Data Integration (Priority: Medium)
- Topology loading from FullTopologyData
- Position synchronization with JavaScript
- Selection callbacks
- Viewport controls

### Phase 4: Advanced Features (Priority: Low)
- Performance optimization
- Layout algorithms
- Animation system
- Export capabilities

## Notes

- All new modules are ready for development with proper structure
- The project compiles successfully for both native and WASM targets
- Module exports are properly configured in `mod.rs` files
- The codebase follows Rust best practices and WebGPU patterns