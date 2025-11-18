use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use log::{info, debug, error};
use winit::{
    application::ApplicationHandler,
    event::*,
    event_loop::{ActiveEventLoop, EventLoop, EventLoopProxy},
    keyboard::{KeyCode, PhysicalKey},
    window::Window,
};
use glam::Vec2;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;
#[cfg(target_arch = "wasm32")]
use once_cell::sync::OnceCell;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_futures::{future_to_promise};
#[cfg(target_arch = "wasm32")]
use js_sys::Promise;
#[cfg(target_arch = "wasm32")]
use js_sys::Function; // 用于接受 JS 函数并存储它们
#[cfg(target_arch = "wasm32")]
use std::cell::RefCell;


mod texture;
mod camera;
mod commands;
mod app_state;
mod render_main;
mod render;
mod scene;
mod utils;
mod config;
mod interaction;

use commands::UserCommand;
use app_state::State;

#[cfg(target_arch = "wasm32")]
static WASM_API_INSTANCE: OnceCell<WasmApi> = OnceCell::new();

#[cfg(target_arch = "wasm32")]
static ALREADY_SETUP_FLAG: AtomicBool = AtomicBool::new(false);

#[cfg(target_arch = "wasm32")]
static WASM_READY_FLUME_CHANNEL: OnceCell<(flume::Sender<()>, flume::Receiver<()>)> = OnceCell::new();
#[cfg(target_arch = "wasm32")]
static CANVAS_READY_FLUME_CHANNEL: OnceCell<(flume::Sender<()>, flume::Receiver<()>)> = OnceCell::new();

// 使用 thread_local! 存储 JS 回调，更适合 WASM 单线程环境
#[cfg(target_arch = "wasm32")]
thread_local! {
    static NODE_SELECTED_CALLBACK: RefCell<Option<Function>> = RefCell::new(None);
}

// 从 Rust 触发 JS 回调的辅助函数
#[cfg(target_arch = "wasm32")]
pub fn call_js_node_selected_callback(node_id: String) {
    NODE_SELECTED_CALLBACK.with(|callback_cell| {
        if let Some(js_function) = callback_cell.borrow().as_ref() {
            // 直接调用存储的 JS 函数
            if let Err(e) = js_function.call1(&JsValue::NULL, &JsValue::from_str(&node_id)) {
                log::error!("WASM: 调用 node selected 回调失败: {:?}", e);
            }
        } else {
            log::warn!("WASM: Node selected 回调尚未注册。");
        }
    });
}


struct App {
    window: Option<Arc<Window>>,
    state: Arc<Mutex<Option<State>>>, // Wrapped in Arc<Mutex> for interior mutability and potential Send (if State itself were Send)
    last_render_time: instant::Instant,
    #[cfg(target_arch = "wasm32")]
    proxy: Option<EventLoopProxy<UserCommand>>,
}

impl App {
    fn new(#[cfg(target_arch = "wasm32")] event_loop: &EventLoop<UserCommand>) -> Self {
        #[cfg(target_arch = "wasm32")]
        let app_proxy = event_loop.create_proxy();

        #[cfg(target_arch = "wasm32")]
        {
            let wasm_api_instance = WasmApi { proxy: app_proxy.clone() };
            if WASM_API_INSTANCE.set(wasm_api_instance).is_err() {
                log::warn!("WASM_API_INSTANCE was already set. This should only happen once.");
            }
        }

        Self {
            window: None,
            state: Arc::new(Mutex::new(None)),
            last_render_time: instant::Instant::now(),
            #[cfg(target_arch = "wasm32")]
            proxy: Some(app_proxy),
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn get_window_size(&self) -> Option<winit::dpi::PhysicalSize<u32>> {
        self.window.as_ref().map(|w| w.inner_size())
    }

    // Helper function to create window and state
    #[cfg(target_arch = "wasm32")]
    fn create_window_and_state(&mut self, event_loop: &ActiveEventLoop, canvas_id: String) {
        log::info!("Attempting to create window and state for canvas: {}", canvas_id);
        let mut window_attributes = Window::default_attributes()
            .with_title("WGPU WASM");

        use wasm_bindgen::JsCast;
        use winit::platform::web::WindowAttributesExtWebSys;

        let window = wgpu::web_sys::window().unwrap_throw();
        let document = window.document().unwrap_throw();
        let canvas = match document.get_element_by_id(canvas_id.as_str()) {
            Some(c) => c,
            None => {
                log::error!("Failed to find canvas with id: {}", canvas_id);
                // Optionally, you could send an error back to JS here.
                return;
            }
        };
        let html_canvas_element = canvas.unchecked_into();
        window_attributes = window_attributes.with_canvas(Some(html_canvas_element));

        let window = Arc::new(event_loop.create_window(window_attributes).unwrap());
        self.window = Some(window.clone());

        let state_arc_for_spawn = self.state.clone();
        let proxy_for_init_notification = self.proxy.as_ref().expect("App proxy not set").clone();

        wasm_bindgen_futures::spawn_local(async move {
            match State::new(window.clone()).await {
                Ok(mut state_instance) => {
                    log::info!("WASM State created for canvas: {}", canvas_id);
                    let initial_size = window.inner_size();
                    state_instance.resize(initial_size.width, initial_size.height);

                    {
                        let mut app_state_guard = state_arc_for_spawn.lock().unwrap();
                        app_state_guard.replace(state_instance);
                    }
                    log::info!("WASM State assigned to App. Sending initialization notification.");
                    if proxy_for_init_notification.send_event(UserCommand::StateInitialized).is_err() {
                        log::error!("Failed to send StateInitialized event.");
                    }
                },
                Err(e) => log::error!("Failed to create State in WASM: {:?}", e),
            }
        });
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn create_window_and_state(&mut self, event_loop: &ActiveEventLoop) {
        log::info!("Attempting to create window and state.");
        let mut window_attributes = Window::default_attributes()
            .with_title("WGPU Native");

        let window = Arc::new(event_loop.create_window(window_attributes).unwrap());

        window.request_redraw();
        self.window = Some(window.clone());
        let state = pollster::block_on(State::new(window)).unwrap();
        self.state.lock().unwrap().replace(state); // Set state within the Mutex
    }
}

impl ApplicationHandler<UserCommand> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        log::info!("Winit event loop resumed and is active. Waiting for commands.");

        // We can signal that the API is ready now, even without a view.
        #[cfg(target_arch = "wasm32")]
        if let Some((sender, _)) = WASM_READY_FLUME_CHANNEL.get() {
            if let Err(e) = sender.send(()) {
                log::error!("Failed to send WASM ready signal: {:?}", e);
            }
        }

        #[cfg(not(target_arch = "wasm32"))]
        {
            self.create_window_and_state(event_loop)
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: UserCommand) {
        match event {
            UserCommand::AttachCanvas(canvas_id) => {
                if self.window.is_some() {
                    log::warn!("AttachCanvas called, but a window already exists. Ignoring.");
                    return;
                }
                log::info!("Received AttachCanvas command for id: {}", canvas_id);
                #[cfg(target_arch = "wasm32")]
                self.create_window_and_state(event_loop, canvas_id);
            }

            UserCommand::StateInitialized => {
                log::info!("State initialized and ready for rendering.");

                #[cfg(target_arch = "wasm32")]
                if let Some((sender, _)) = CANVAS_READY_FLUME_CHANNEL.get() {
                    if let Err(e) = sender.send(()) {
                        log::error!("Failed to send CANVAS attach ready signal: {:?}", e);
                    }
                }

                if let Some(w_handle) = self.window.as_ref() {
                    w_handle.request_redraw();
                }
            }

            UserCommand::DestroyView => {
                log::info!("Received DestroyView command.");

                if self.window.is_none() {
                    log::warn!("DestroyView called, but no window exists. Ignoring.");
                    return;
                }

                log::info!("Destroying window and state.");
                if let Ok(mut state_guard) = self.state.try_lock() {
                    *state_guard = None;
                } else {
                    log::error!("Could not lock state to destroy it.");
                }

                self.window = None;
            }

            other_command => {
                if let Some(state) = &mut *self.state.lock().unwrap() {
                    state.process_command(other_command);
                    if let Some(w_handle) = self.window.as_ref() {
                        w_handle.request_redraw();
                    }
                } else {
                    log::warn!("Received a command {:?} but state is not initialized (no view attached). Ignoring.", other_command);
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: winit::window::WindowId,
        event: WindowEvent,
    ) {
        let Some(state) = &mut *self.state.lock().unwrap() else {
            log::warn!("Window event received before State was initialized, ignoring.");
            return;
        };

        let Some(window_handle) = self.window.as_ref() else {
            log::warn!("Window event received before window was initialized, ignoring.");
            return;
        };

        let mut needs_redraw = false;

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                state.resize(size.width, size.height);
                needs_redraw = true;
            }
            WindowEvent::RedrawRequested => {
                let now = instant::Instant::now();
                let dt = now - self.last_render_time;
                self.last_render_time = now;
                if state.update(dt) {
                    needs_redraw = true;
                }
                match state.render() {
                    Ok(_) => {}
                    Err(wgpu::SurfaceError::Lost) => state.resize(state.config.width, state.config.height),
                    Err(wgpu::SurfaceError::OutOfMemory) => event_loop.exit(),
                    Err(e) => log::error!("{:?}", e),
                }

                // Always request next frame for continuous animations
                needs_redraw = true;
            }
            WindowEvent::MouseInput { state: mouse_button_state, button, .. } => {
                // First update hover state before handling mouse input
                let elements = state.get_current_elements();
                let connections = state.get_current_connections();
                let hit_result = state.interaction_manager.hit_test(&elements, &connections);
                state.interaction_manager.hovered_element = hit_result.as_ref().map(|h| h.element_type.clone());

                debug!("Mouse input: button={:?}, state={:?}, current_mode={:?}",
                    button, mouse_button_state, state.interaction_manager.mode);

                // Handle mouse input through the interaction system FIRST
                let events = state.handle_mouse_input(button, mouse_button_state);

                debug!("After processing interaction: mode is now {:?}", state.interaction_manager.mode);

                // Update legacy mouse state for compatibility
                if let MouseButton::Left = button {
                    state.is_mouse_left_pressed = mouse_button_state.is_pressed();
                    if mouse_button_state.is_pressed() {
                        debug!("Left mouse button PRESSED");
                        // Check interaction manager mode AFTER processing interaction system
                        // If we're not in dragging mode, we can pan the camera
                        let should_start_panning = state.interaction_manager.mode != crate::interaction::InteractionMode::Dragging;

                        if should_start_panning {
                            debug!("Starting camera PAN");
                            state.camera.start_panning(state.mouse_current_pos_screen);
                            state.camera_needs_update = true;
                            needs_redraw = true;
                        } else {
                            debug!("NOT starting pan - we're in dragging mode");
                        }

                        if let Some(hit_result) = hit_result {
                            log::info!("Hit element: {:?}", hit_result.element_type);
                        }
                    } else {
                        debug!("Left mouse button RELEASED - ending panning");
                        state.camera.end_panning();
                    }
                }

                needs_redraw = true; // Interaction always needs redraw
            },
            WindowEvent::CursorMoved { position, .. } => {
                let screen_pos = Vec2::new(position.x as f32, position.y as f32);
                state.mouse_current_pos_screen = screen_pos;

                // Skip expensive hover updates during dragging operations for better performance
                let should_skip_hover = state.is_mouse_left_pressed &&
                    (state.interaction_manager.mode == crate::interaction::InteractionMode::Dragging ||
                     state.interaction_manager.mode == crate::interaction::InteractionMode::Normal);

                // Skip cursor debug logging during dragging for better performance
                if !should_skip_hover {
                    debug!("Cursor moved to: ({:.1}, {:.1}), left_pressed: {}, mode: {:?}",
                        screen_pos.x, screen_pos.y, state.is_mouse_left_pressed, state.interaction_manager.mode);
                }

                if should_skip_hover {
                    // Only handle dragging/camera panning, skip hover detection
                    if state.interaction_manager.mode == crate::interaction::InteractionMode::Dragging {
                        // Node dragging - update positions without hover testing
                        let events = state.handle_mouse_move_no_hover(screen_pos);
                        debug!("Dragging elements - skipped hover detection for performance");
                    } else {
                        // Camera panning - update camera position without hover testing

                        // First, update mouse handler drag detection BEFORE camera pan
                        // This ensures drag distance is calculated correctly before camera changes
                        let world_pos = state.camera.screen_to_world(screen_pos);
                        state.interaction_manager.update_mouse_position(screen_pos, world_pos);

                        // Call mouse_handler.handle_mouse_move to update drag detection state
                        let topology = state.topology_renderer.get_topology();
                        if let Some(topology) = topology {
                            let _pan_events = state.mouse_handler.handle_mouse_move(
                                &mut state.interaction_manager,
                                &state.camera,
                                &topology.elements,
                                &topology.connections,
                            );
                        }

                        // Then update camera position
                        state.camera.pan(screen_pos);
                        state.camera_needs_update = true;

                        debug!("Camera panning - skipped hover detection for performance");
                    }
                } else {
                    // Normal operation with full hover detection
                    let events = state.handle_mouse_move(screen_pos);
                    // Update hover visual feedback
                    state.update_hover_visual_feedback();
                    debug!("Normal operation - full hover detection enabled");
                }

                needs_redraw = true; // Always need redraw for cursor movement
            },
            WindowEvent::MouseWheel { delta, .. } => {
                let y_scroll_delta = match delta {
                    MouseScrollDelta::LineDelta(x, y) => y * 10.0,
                    MouseScrollDelta::PixelDelta(pos) => pos.y as f32,
                };

                let zoom_factor = if y_scroll_delta > 0.0 { 1.1 } else { 1.0 / 1.1 };
                let mouse_world_pos = state.camera.screen_to_world(state.mouse_current_pos_screen);
                state.camera.zoom_by(zoom_factor, mouse_world_pos);
                state.camera_needs_update = true;
                needs_redraw = true;
            },
            WindowEvent::KeyboardInput { event, .. } => {
                // Handle special keys first
                if event.state == ElementState::Pressed && !event.repeat {
                    if let PhysicalKey::Code(code) = event.physical_key {
                        match code {
                            KeyCode::KeyT => {
                                // Load topology on 'T' key press
                                info!("Loading topology from JSON...");
                                if let Err(e) = state.load_sample_topology() {
                                    error!("Failed to load topology: {}", e);
                                } else {
                                    info!("Topology loaded successfully!");
                                    needs_redraw = true;
                                }
                            }
                            _ => {
                                // Handle all other keys through interaction system
                                // This includes shortcuts like Ctrl+A, Delete, etc.
                            }
                        }
                    }
                }

                // Always pass keyboard events to interaction system for shortcuts
                state.handle_keyboard_input(&event);
                needs_redraw = true; // Keyboard interaction may need redraw
            },
            _ => {}
        }

        if needs_redraw {
            window_handle.request_redraw();
        }
    }
}

pub fn run() -> anyhow::Result<()> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        env_logger::init();
    }
    #[cfg(target_arch = "wasm32")]
    {
        console_error_panic_hook::set_once();
        console_log::init_with_level(log::Level::Info).unwrap_throw();
        log::info!("Starting WGPU application.");
        let (sender_wasm, receiver_wasm) = flume::unbounded();
        WASM_READY_FLUME_CHANNEL.set((sender_wasm, receiver_wasm))
            .expect("Failed to initialize WASM_READY_CHANNEL. This should not happen.");
        let (sender_canvas, receiver_canvas) = flume::unbounded();
        CANVAS_READY_FLUME_CHANNEL.set((sender_canvas, receiver_canvas))
            .expect("Failed to initialize CANVAS_READY_FLUME_CHANNEL. This should not happen.");
        log::info!("WASM ready channel created and stored.");
    }

    let event_loop = EventLoop::with_user_event().build()?;
    let mut app = App::new(
        #[cfg(target_arch = "wasm32")]
        &event_loop,
    );
    event_loop.run_app(&mut app)?;

    Ok(())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub fn run_web() -> Result<(), wasm_bindgen::JsValue> {
    log::info!("WASM started: Calling run() to start event loop.");
    if ALREADY_SETUP_FLAG.load(Ordering::Acquire) {
        log::warn!("Already setup eventloop and wasmapi, just go next.");
        if let Some((sender, _)) = WASM_READY_FLUME_CHANNEL.get() {
            if let Err(e) = sender.send(()) {
                log::error!("Failed to send WASM ready signal: {:?}", e);
            }
        }
        return Ok(());
    }
    let is_setup_flag = ALREADY_SETUP_FLAG
        .compare_exchange_weak(
            false,    // 当前期望值
            true,     // 要设置的新值
            Ordering::AcqRel, // 内存顺序
            Ordering::Relaxed,
        )
        .unwrap_or_else(|_| true);

    if !is_setup_flag {
        run().unwrap_throw();
    }
    Ok(())
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
#[derive(Clone, Debug)]
pub struct WasmApi {
    proxy: EventLoopProxy<UserCommand>,
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
impl WasmApi {
    #[wasm_bindgen(js_name = attachCanvasToDom)]
    pub fn attach_canvas_to_dom(&self, canvas_id: &str) -> Result<Promise, JsValue> {
        self.proxy.send_event(UserCommand::AttachCanvas(canvas_id.to_string()))
            .map_err(|e| JsValue::from_str(&format!("Failed to send AttachCanvas: {}", e)))?;

        let (_, receiver) = CANVAS_READY_FLUME_CHANNEL.get()
        .ok_or_else(|| JsValue::from_str("CANVAS ready channel already taken or not initialized. Make sure getWasmApi() is called only once."))?;

        let ready_promise = future_to_promise(async move {
            receiver.recv_async().await.unwrap_throw();
            Ok(JsValue::NULL)
        });

        Ok(ready_promise)
    }

    #[wasm_bindgen(js_name = destroyView)]
    pub fn destroy_view(&self) -> Result<(), JsValue> {
        log::info!("JS called destroy_view");
        if self.proxy.send_event(UserCommand::DestroyView).is_err() {
            return Err(JsValue::from_str("Failed to send DestroyView command."));
        }
        Ok(())
    }

    // Function to register the JavaScript callback from Vue
    // Uses thread_local! storage for simpler, more efficient WASM code
    #[wasm_bindgen(js_name = registerNodeSelectedCallback)]
    pub fn register_node_selected_callback(&self, callback: Function) -> Result<(), JsValue> {
        NODE_SELECTED_CALLBACK.with(|callback_cell| {
            *callback_cell.borrow_mut() = Some(callback);
        });

        log::info!("WASM: Node selected callback registered successfully.");
        Ok(())
    }
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen(js_name = getWasmApiAsync)]
pub async fn get_wasm_api_async() -> Result<WasmApi, JsValue> {
    let (_, receiver) = WASM_READY_FLUME_CHANNEL.get()
        .ok_or_else(|| JsValue::from_str("WASM ready channel not initialized. Call `run_web()` first."))?;

    receiver.recv_async()
        .await
        .map_err(|e| JsValue::from_str(&format!("Failed to wait for WASM to be ready: {}", e)))?;

    WASM_API_INSTANCE.get()
        .cloned()
        .ok_or_else(|| JsValue::from_str("WasmApi instance not found after WASM was ready. This is a bug."))
}

