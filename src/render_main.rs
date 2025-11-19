
use instant::Instant;
use bevy_color::ColorToComponents;

use crate::app_state::State;

impl State {
    pub fn render(&mut self) -> Result<(), wgpu::SurfaceError> {
        if !self.is_surface_configured {
            return Ok(());
        }

        let width = self.config.width;
        let height = self.config.height;

        if width == 0 || height == 0 {
            log::warn!("Attempting to render with zero width or height, skipping.");
            return Ok(());
        }

        // --- FPS Calculation ---
        self.frame_count_in_second += 1;
        let now = Instant::now();
        let elapsed = (now - self.last_frame_instant).as_secs_f32();

        if elapsed >= 1.0 {
            self.current_fps = self.frame_count_in_second;
            self.frame_count_in_second = 0;
            self.last_frame_instant = now;
        }
        // --- End FPS Calculation ---

        // --- Prepare Topology Renderer ---
        // Update topology renderer with separated camera matrices and time
        let projection_matrix = self.camera.build_projection_matrix();
        let view_matrix = self.camera.build_view_matrix();
        self.topology_renderer.update_camera(projection_matrix, view_matrix);
        // Use correct time calculation from application start
        let elapsed_since_start = now.duration_since(self.start_time).as_secs_f32();
        self.topology_renderer.update_time(elapsed_since_start);

        // Update connection vertices with current selection state
        self.topology_renderer.update_connection_selection(&self.selection_state.selected_connections);

        // Update buffers
        self.topology_renderer.update_buffers(&self.queue);

        // Prepare text system with current camera state
        if let Err(e) = self.topology_renderer.prepare_text(&self.device, &self.queue, &self.camera) {
            log::error!("Failed to prepare text rendering: {:?}", e);
        }

        let output = self.surface.get_current_texture()?;
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("Render Encoder"),
            });

        {
            // Get background color from current theme
            let color_theme = crate::config::get_color_theme();
            let background_rgba: [f32; 4] = bevy_color::LinearRgba::from(color_theme.background).to_f32_array();

            let mut render_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: background_rgba[0] as f64,
                            g: background_rgba[1] as f64,
                            b: background_rgba[2] as f64,
                            a: background_rgba[3] as f64,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_texture.view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });

            // Render topology elements (grid, connections, arrows, nodes)
            self.topology_renderer.render(&mut render_pass);
        }

        // Submit topology rendering first
        self.queue.submit(std::iter::once(encoder.finish()));

        // Render text in a separate pass without depth buffer
        if let Err(e) = self.topology_renderer.render_text(&self.device, &self.queue, &view) {
            log::error!("Failed to render text: {:?}", e);
        }

        output.present();

        // Trim text atlas to manage memory
        self.topology_renderer.trim_text_atlas();

        Ok(())
    }
}