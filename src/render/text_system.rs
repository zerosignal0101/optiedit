// Text rendering system for network topology node labels
// This module handles rendering of element name labels using glyphon

use std::sync::Arc;
use wgpu::*;
use glyphon;
use glam::Vec2;
use crate::config::{ColorTheme, NodeType, get_color_theme};
use crate::scene::network::FullTopologyData;
use crate::camera::Camera;

/// Text label instance data for each network element
#[derive(Debug, Clone)]
pub struct TextLabel {
    pub element_id: String,
    pub element_name: String,
    pub world_position: Vec2,
    pub node_type: NodeType,
    pub screen_radius: f32,
}

pub struct TopologyTextSystem {
    // Glyphon rendering components
    pub glyphon_font_system: glyphon::FontSystem,
    pub glyphon_viewport: glyphon::Viewport,
    pub glyphon_swash_cache: glyphon::SwashCache,
    pub glyphon_atlas: glyphon::TextAtlas,
    pub glyphon_renderer: glyphon::TextRenderer,

    // Text buffers for each element
    text_buffers: Vec<glyphon::Buffer>,
    text_labels: Vec<TextLabel>,

    // Configuration
    resolution: (u32, u32),
    theme: ColorTheme,

    // Rendering state
    last_camera_zoom: f32,
    last_camera_position: Vec2,
}

impl TopologyTextSystem {
    pub fn new(device: &Device, queue: &Queue, config: &SurfaceConfiguration, texture_format: wgpu::TextureFormat, needs_srgb_conversion: bool) -> Self {
        // Initialize glyphon font system with embedded fonts
        let glyphon_font_system = glyphon::FontSystem::new_with_fonts([
            glyphon::fontdb::Source::Binary(Arc::new(include_bytes!(
                "../../assets/fonts/Iced-Icons.ttf"
            ))),
            glyphon::fontdb::Source::Binary(Arc::new(include_bytes!(
                "../../assets/fonts/Roboto-Regular.ttf"
            ))),
            glyphon::fontdb::Source::Binary(Arc::new(include_bytes!(
                "../../assets/fonts/bootstrap-icons.ttf"
            ))),
        ]);

        let glyphon_swash_cache = glyphon::SwashCache::new();
        let glyphon_cache = glyphon::Cache::new(device);
        let glyphon_viewport = glyphon::Viewport::new(device, &glyphon_cache);

        let color_mode = if needs_srgb_conversion {
            glyphon::ColorMode::Web
        } else {
            glyphon::ColorMode::Accurate
        };

        let mut glyphon_atlas = glyphon::TextAtlas::with_color_mode(
            device,
            queue,
            &glyphon_cache,
            texture_format,
            color_mode
        );

        let glyphon_renderer = glyphon::TextRenderer::new(
            &mut glyphon_atlas,
            device,
            wgpu::MultisampleState::default(),
            None
        );

        let theme = crate::config::get_color_theme();

        Self {
            glyphon_font_system,
            glyphon_viewport,
            glyphon_swash_cache,
            glyphon_atlas,
            glyphon_renderer,
            text_buffers: Vec::new(),
            text_labels: Vec::new(),
            resolution: (config.width, config.height),
            theme,
            last_camera_zoom: 1.0,
            last_camera_position: Vec2::ZERO,
        }
    }

    pub fn update_topology_labels(&mut self, topology: &FullTopologyData, theme: &ColorTheme) {
        self.theme = theme.clone();
        self.text_labels.clear();
        self.text_buffers.clear();

        // Reset camera cache to force immediate font size recalculation
        // This prevents text labels from appearing with default size after topology changes
        self.last_camera_zoom = 0.0; // Force update on next prepare call
        self.last_camera_position = Vec2::ZERO;

        // Create text label for each element
        for element in &topology.elements {
            let node_type = ColorTheme::node_type_from_string(&element.node_type);
            let size = ColorTheme::get_node_size(node_type);

            // Use the larger of width/height for radius calculations
            let radius = size.0.max(size.1) / 2.0;

            let text_label = TextLabel {
                element_id: element.element_id.clone(),
                element_name: element.name.clone(),
                world_position: Vec2::new(element.metadata.location.x, element.metadata.location.y),
                node_type,
                screen_radius: radius,
            };

            self.text_labels.push(text_label);

            // Create corresponding glyphon buffer and immediately set text
            let mut buffer = glyphon::Buffer::new(
                &mut self.glyphon_font_system,
                glyphon::Metrics::relative(10.0, 16.0)
            );

            // Immediately set the text to avoid empty buffers
            buffer.set_text(
                &mut self.glyphon_font_system,
                &element.name,
                &glyphon::Attrs::new().family(glyphon::Family::SansSerif),
                glyphon::Shaping::Advanced,
            );
            buffer.shape_until_scroll(&mut self.glyphon_font_system, false);

            self.text_buffers.push(buffer);
        }
    }

    pub fn update_resolution(&mut self, width: u32, height: u32, queue: &Queue) {
        self.resolution = (width, height);

        // Update glyphon viewport resolution
        self.glyphon_viewport.update(queue, glyphon::Resolution { width, height });

        // Update all text buffer sizes
        for buffer in self.text_buffers.iter_mut() {
            buffer.set_size(
                &mut self.glyphon_font_system,
                Some(width as f32),
                Some(height as f32),
            );
            buffer.shape_until_scroll(&mut self.glyphon_font_system, false);
        }
    }

    pub fn prepare(&mut self, device: &Device, queue: &Queue, camera: &Camera) -> Result<(), Box<dyn std::error::Error>> {
        // Update viewport resolution
        self.glyphon_viewport.update(queue, glyphon::Resolution {
            width: self.resolution.0,
            height: self.resolution.1
        });

        let mut text_areas = Vec::new();

        // Check if we need significant updates
        // Use relative change instead of absolute difference for better responsiveness at high zoom levels
        let zoom_change_ratio = if self.last_camera_zoom != 0.0 {
            (camera.zoom - self.last_camera_zoom).abs() / self.last_camera_zoom.abs()
        } else {
            (camera.zoom - self.last_camera_zoom).abs()
        };
        let zoom_changed_significantly = zoom_change_ratio > 0.02; // 2% relative change threshold
        let position_changed_significantly = camera.position.distance(self.last_camera_position) > 20.0;
        let needs_update = zoom_changed_significantly || position_changed_significantly;

        // Get world visible bounds for viewport culling
        let (world_visible_min, world_visible_max) = camera.get_world_clip_bounds();

        // First pass: Find visible elements and collect their indices
        let mut visible_indices = Vec::new();
        for (i, label) in self.text_labels.iter().enumerate() {
            // 1. Viewport culling - skip if outside visible world bounds
            let margin = label.screen_radius * 2.0;
            if label.world_position.x < world_visible_min.x - margin ||
               label.world_position.x > world_visible_max.x + margin ||
               label.world_position.y < world_visible_min.y - margin ||
               label.world_position.y > world_visible_max.y + margin {
                continue;
            }

            // Convert world position to screen coordinates
            let screen_pos = camera.world_to_screen(label.world_position);
            let screen_radius = camera.world_radius_to_screen_pixels(label.screen_radius);

            // 2. LOD culling - skip if node is too small
            const MIN_DISPLAY_SCREEN_RADIUS: f32 = 30.0;
            if screen_radius < MIN_DISPLAY_SCREEN_RADIUS {
                continue;
            }

            visible_indices.push((i, screen_pos, screen_radius));
        }

        // Only update text buffers when significant changes occur
        if needs_update {
            // Calculate font size once for all visible elements (since it only depends on zoom)
            let target_base_font_size_world = 6.0;
            let actual_font_size_screen = target_base_font_size_world * camera.zoom * (self.resolution.1 as f32 / 2.0);
            let clamped_font_size = actual_font_size_screen.clamp(8.0, 24.0);

            // Update text buffers for visible labels only - this is much faster now
            for &(i, _screen_pos, _screen_radius) in &visible_indices {
                if let Some(buffer) = self.text_buffers.get_mut(i) {
                    let metrics = glyphon::Metrics::new(clamped_font_size, clamped_font_size * 1.2);
                    buffer.set_metrics(&mut self.glyphon_font_system, metrics);
                    // No need to set text or reshape - it was done during initialization
                }
            }

            // Update cached camera state
            self.last_camera_zoom = camera.zoom;
            self.last_camera_position = camera.position;
        }

        // Second pass: Create text areas (this is cheap, can be done every frame)
        for &(i, screen_pos, screen_radius) in &visible_indices {
            let label = &self.text_labels[i];

            // Calculate text dimensions (cache this calculation if buffer unchanged)
            let mut text_width = 0.0;
            let mut text_height = 0.0;
            if let Some(buffer) = self.text_buffers.get(i) {
                if let Some(run) = buffer.layout_runs().next() {
                    text_width = run.line_w;
                    text_height = run.line_height * buffer.layout_runs().count() as f32;
                }
            }

            // Position text to the left of the node
            let label_offset_x = screen_radius + 10.0; // 10 pixels padding
            let label_left = screen_pos.x - label_offset_x - text_width;
            let label_top = screen_pos.y - text_height / 2.0; // Vertically center with node

            // Get text color based on theme (cache this)
            let text_color = match self.theme.theme {
                crate::config::Theme::Dark => glyphon::Color::rgb(230, 230, 230),
                crate::config::Theme::Light => glyphon::Color::rgb(50, 50, 50),
            };

            // Add text area for rendering
            if let Some(buffer) = self.text_buffers.get(i) {
                text_areas.push(glyphon::TextArea {
                    buffer: buffer,
                    left: label_left,
                    top: label_top,
                    scale: 1.0,
                    bounds: glyphon::TextBounds::default(),
                    default_color: text_color,
                    custom_glyphs: &[]
                });
            }
        }

        // Prepare glyphon text for rendering
        self.glyphon_renderer.prepare(
            device,
            queue,
            &mut self.glyphon_font_system,
            &mut self.glyphon_atlas,
            &self.glyphon_viewport,
            text_areas,
            &mut self.glyphon_swash_cache,
        )?;

        Ok(())
    }

    pub fn render<'a>(&'a mut self, render_pass: &mut RenderPass<'a>) -> Result<(), Box<dyn std::error::Error>> {
        self.glyphon_renderer.render(&self.glyphon_atlas, &self.glyphon_viewport, render_pass)?;
        Ok(())
    }

    pub fn trim_atlas(&mut self) {
        self.glyphon_atlas.trim();
    }

    /// Force update all text buffer font sizes based on current camera zoom
    /// Call this after topology changes to prevent text size flickering
    pub fn force_update_all_font_sizes(&mut self, camera: &Camera) {
        // Calculate font size based on current camera zoom
        let target_base_font_size_world = 6.0;
        let actual_font_size_screen = target_base_font_size_world * camera.zoom * (self.resolution.1 as f32 / 2.0);
        let clamped_font_size = actual_font_size_screen.clamp(8.0, 24.0);

        // Update all text buffers with correct font size
        for buffer in &mut self.text_buffers {
            let metrics = glyphon::Metrics::new(clamped_font_size, clamped_font_size * 1.2);
            buffer.set_metrics(&mut self.glyphon_font_system, metrics);
            buffer.shape_until_scroll(&mut self.glyphon_font_system, false);
        }

        // Update cached camera state to prevent immediate re-update
        self.last_camera_zoom = camera.zoom;
        self.last_camera_position = camera.position;
    }

    /// Update text label positions for specific nodes (called during node dragging)
    pub fn update_node_label_positions(&mut self, node_positions: &[(String, Vec2)]) {
        for (node_id, new_position) in node_positions {
            // Find the text label for this node and update its position
            for text_label in &mut self.text_labels {
                if text_label.element_id == *node_id {
                    text_label.world_position = *new_position;
                    break; // Found the matching label, move to next node
                }
            }
        }
    }

    /// Check if camera state has changed significantly to require text buffer updates
    fn needs_camera_update(&self, camera: &Camera) -> bool {
        let zoom_changed = (camera.zoom - self.last_camera_zoom).abs() > 0.01;
        let position_changed = camera.position.distance(self.last_camera_position) > 1.0;

        zoom_changed || position_changed
    }

    /// Update cached camera state
    fn update_camera_cache(&mut self, camera: &Camera) {
        self.last_camera_zoom = camera.zoom;
        self.last_camera_position = camera.position;
    }
}