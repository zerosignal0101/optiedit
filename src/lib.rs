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
use serde::{Serialize, Deserialize};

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
    static NODES_MOVED_CALLBACK: RefCell<Option<Function>> = RefCell::new(None);
    static NODE_DELETE_REQUEST_CALLBACK: RefCell<Option<Function>> = RefCell::new(None);
    static NODE_CREATE_REQUEST_CALLBACK: RefCell<Option<Function>> = RefCell::new(None);
    static CONNECTION_DELETE_REQUEST_CALLBACK: RefCell<Option<Function>> = RefCell::new(None);
    static CONNECTION_CREATE_REQUEST_CALLBACK: RefCell<Option<Function>> = RefCell::new(None);
    static CONTEXT_MENU_REQUEST_CALLBACK: RefCell<Option<Function>> = RefCell::new(None);
}


// 节点移动数据结构
#[cfg(target_arch = "wasm32")]
#[derive(Serialize, Clone, Debug)]
pub struct NodeMovedData {
    pub node_id: String,
    pub new_position: Location,
    pub old_position: Location,
}

// 位置数据结构
#[cfg(target_arch = "wasm32")]
#[derive(Serialize, Clone, Debug)]
pub struct Location {
    pub x: f32,
    pub y: f32,
}

// 节点移动批量数据结构
#[cfg(target_arch = "wasm32")]
#[derive(Serialize, Clone, Debug)]
pub struct NodesMovedBatch {
    pub moved_nodes: Vec<NodeMovedData>,
    pub timestamp: f64, // 移动完成时间戳
}

// 节点删除请求数据结构
#[cfg(target_arch = "wasm32")]
#[derive(Serialize, Clone, Debug)]
pub struct NodeDeleteRequest {
    pub node_ids: Vec<String>, // 要删除的节点ID列表
    pub timestamp: f64,        // 请求时间戳
    pub request_id: String,    // 请求唯一标识
}

// 节点删除确认数据结构
#[cfg(target_arch = "wasm32")]
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NodeDeleteConfirmation {
    pub request_id: String,           // 对应的请求ID
    pub success: bool,                // 删除是否成功
    pub deleted_node_ids: Vec<String>, // 实际删除成功的节点ID
    pub failed_node_ids: Vec<String>, // 删除失败的节点ID
    pub error_message: Option<String>, // 错误信息（如果失败）
    pub timestamp: f64,               // 确认时间戳
}

// 节点创建请求数据结构
#[cfg(target_arch = "wasm32")]
#[derive(Serialize, Clone, Debug)]
pub struct NodeCreateRequest {
    pub position: [f32; 2],       // 节点创建位置（世界坐标）
    pub node_type: String,        // 节点类型（如 "Transceiver", "Roadm" 等）
    pub timestamp: f64,           // 请求时间戳
    pub request_id: String,       // 请求唯一标识
}

// 节点创建确认数据结构
#[cfg(target_arch = "wasm32")]
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct NodeCreateConfirmation {
    pub request_id: String,        // 对应的请求ID
    pub success: bool,             // 创建是否成功
    pub created_node_id: Option<String>, // 创建成功的节点ID
    pub node_type: Option<String>, // 创建的节点类型
    pub position: Option<[f32; 2]>, // 实际创建位置
    pub error_message: Option<String>, // 错误信息（如果失败）
    pub timestamp: f64,            // 确认时间戳
}

// 连接删除请求数据结构
#[cfg(target_arch = "wasm32")]
#[derive(Serialize, Clone, Debug)]
pub struct ConnectionDeleteRequest {
    pub connection_ids: Vec<String>, // 要删除的连接ID列表
    pub timestamp: f64,             // 请求时间戳
    pub request_id: String,         // 请求唯一标识
}

// 连接删除确认数据结构
#[cfg(target_arch = "wasm32")]
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ConnectionDeleteConfirmation {
    pub request_id: String,              // 对应的请求ID
    pub success: bool,                   // 删除是否成功
    pub deleted_connection_ids: Vec<String>, // 实际删除成功的连接ID
    pub failed_connection_ids: Vec<String>, // 删除失败的连接ID
    pub error_message: Option<String>,   // 错误信息（如果失败）
    pub timestamp: f64,                  // 确认时间戳
}

// 连接创建请求数据结构
#[cfg(target_arch = "wasm32")]
#[derive(Serialize, Clone, Debug)]
pub struct ConnectionCreateRequest {
    pub from_node_id: String,      // 起始节点ID
    pub to_node_id: String,        // 目标节点ID
    pub connection_type: String,   // 连接类型
    pub timestamp: f64,            // 请求时间戳
    pub request_id: String,        // 请求唯一标识
}

// 连接创建确认数据结构
#[cfg(target_arch = "wasm32")]
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ConnectionCreateConfirmation {
    pub request_id: String,              // 对应的请求ID
    pub success: bool,                   // 创建是否成功
    pub created_connection_id: Option<String>, // 创建成功的连接ID
    pub from_node_id: Option<String>,    // 起始节点ID
    pub to_node_id: Option<String>,      // 目标节点ID
    pub connection_type: Option<String>, // 连接类型
    pub error_message: Option<String>,   // 错误信息（如果失败）
    pub timestamp: f64,                  // 确认时间戳
}

// 右键菜单请求数据结构
#[cfg(target_arch = "wasm32")]
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ContextMenuRequest {
    pub menu_type: String,              // 菜单类型: "empty_space", "node", "connection", "multiple"
    pub position: [f32; 2],             // 右键位置（屏幕坐标）
    pub world_position: [f32; 2],       // 右键位置（世界坐标）
    pub target_element_id: Option<String>, // 目标元素ID（如果右键点击的是元素）
    pub selected_elements: Vec<String>, // 当前选中的元素ID列表
    pub timestamp: f64,                 // 请求时间戳
}

// 菜单项选择数据结构
#[cfg(target_arch = "wasm32")]
#[derive(Deserialize, Clone, Debug)]
pub struct MenuActionSelection {
    pub action: String,                 // 选择的动作: "add_node", "delete_node", "edit_properties" 等
    pub action_data: Option<serde_json::Value>, // 动作相关数据（如节点类型等）
    pub context_info: ContextMenuRequest, // 原始上下文信息
    pub timestamp: f64,                 // 选择时间戳
}

// 从 Rust 触发 JS 回调的辅助函数 - 增强版本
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


// 节点移动回调函数
#[cfg(target_arch = "wasm32")]
pub fn call_js_nodes_moved_callback(moved_batch: NodesMovedBatch) {
    NODES_MOVED_CALLBACK.with(|callback_cell| {
        if let Some(js_function) = callback_cell.borrow().as_ref() {
            // 将节点移动数据转换为 JsValue
            let js_value = match serde_wasm_bindgen::to_value(&moved_batch) {
                Ok(val) => val,
                Err(e) => {
                    log::error!("WASM: 节点移动数据序列化失败: {:?}", e);
                    return;
                }
            };

            if let Err(e) = js_function.call1(&JsValue::NULL, &js_value) {
                log::error!("WASM: 调用 nodes moved 回调失败: {:?}", e);
            } else {
                log::info!("WASM: 成功发送节点移动回调，移动了 {} 个节点", moved_batch.moved_nodes.len());
            }
        } else {
            log::warn!("WASM: Nodes moved 回调尚未注册。");
        }
    });
}

// 节点删除请求回调函数
#[cfg(target_arch = "wasm32")]
pub fn call_js_node_delete_request_callback(delete_request: NodeDeleteRequest) {
    NODE_DELETE_REQUEST_CALLBACK.with(|callback_cell| {
        if let Some(js_function) = callback_cell.borrow().as_ref() {
            // 将删除请求数据转换为 JsValue
            let js_value = match serde_wasm_bindgen::to_value(&delete_request) {
                Ok(val) => val,
                Err(e) => {
                    log::error!("WASM: 节点删除请求数据序列化失败: {:?}", e);
                    return;
                }
            };

            if let Err(e) = js_function.call1(&JsValue::NULL, &js_value) {
                log::error!("WASM: 调用 node delete request 回调失败: {:?}", e);
            } else {
                log::info!("WASM: 成功发送节点删除请求回调，请求删除 {} 个节点，请求ID: {}",
                    delete_request.node_ids.len(), delete_request.request_id);
            }
        } else {
            log::warn!("WASM: Node delete request 回调尚未注册。");
        }
    });
}

// 连接删除请求回调函数
#[cfg(target_arch = "wasm32")]
pub fn call_js_connection_delete_request_callback(delete_request: ConnectionDeleteRequest) {
    CONNECTION_DELETE_REQUEST_CALLBACK.with(|callback_cell| {
        if let Some(js_function) = callback_cell.borrow().as_ref() {
            // 将连接删除请求数据转换为 JsValue
            let js_value = match serde_wasm_bindgen::to_value(&delete_request) {
                Ok(val) => val,
                Err(e) => {
                    log::error!("WASM: 连接删除请求数据序列化失败: {:?}", e);
                    return;
                }
            };

            if let Err(e) = js_function.call1(&JsValue::NULL, &js_value) {
                log::error!("WASM: 调用 connection delete request 回调失败: {:?}", e);
            } else {
                log::info!("WASM: 成功发送连接删除请求回调，请求删除 {} 个连接，请求ID: {}",
                    delete_request.connection_ids.len(), delete_request.request_id);
            }
        } else {
            log::warn!("WASM: Connection delete request 回调尚未注册。");
        }
    });
}

// 连接创建请求回调函数
#[cfg(target_arch = "wasm32")]
pub fn call_js_connection_create_request_callback(create_request: ConnectionCreateRequest) {
    CONNECTION_CREATE_REQUEST_CALLBACK.with(|callback_cell| {
        if let Some(js_function) = callback_cell.borrow().as_ref() {
            // 将连接创建请求数据转换为 JsValue
            let js_value = match serde_wasm_bindgen::to_value(&create_request) {
                Ok(val) => val,
                Err(e) => {
                    log::error!("WASM: 连接创建请求数据序列化失败: {:?}", e);
                    return;
                }
            };

            if let Err(e) = js_function.call1(&JsValue::NULL, &js_value) {
                log::error!("WASM: 调用 connection create request 回调失败: {:?}", e);
            } else {
                log::info!("WASM: 成功发送连接创建请求回调，从节点 {} 到节点 {}，类型: {}",
                    create_request.from_node_id, create_request.to_node_id, create_request.connection_type);
            }
        } else {
            log::warn!("WASM: Connection create request 回调尚未注册。");
        }
    });
}

// 右键菜单请求回调函数
#[cfg(target_arch = "wasm32")]
pub fn call_js_context_menu_request_callback(menu_request: ContextMenuRequest) {
    CONTEXT_MENU_REQUEST_CALLBACK.with(|callback_cell| {
        if let Some(js_function) = callback_cell.borrow().as_ref() {
            // 将右键菜单请求数据转换为 JsValue
            let js_value = match serde_wasm_bindgen::to_value(&menu_request) {
                Ok(val) => val,
                Err(e) => {
                    log::error!("WASM: 右键菜单请求数据序列化失败: {:?}", e);
                    return;
                }
            };

            if let Err(e) = js_function.call1(&JsValue::NULL, &js_value) {
                log::error!("WASM: 调用 context menu request 回调失败: {:?}", e);
            } else {
                log::info!("WASM: 成功发送右键菜单请求回调，菜单类型: {}, 位置: ({:.1}, {:.1})",
                    menu_request.menu_type, menu_request.position[0], menu_request.position[1]);
            }
        } else {
            log::warn!("WASM: Context menu request 回调尚未注册。");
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
                        // If we're not in node dragging mode, we can pan the camera
                        // Canvas dragging should work in both Normal mode and ConnectionMode
                        let should_start_panning = state.interaction_manager.mode != crate::interaction::InteractionMode::Dragging;

                        if should_start_panning {
                            debug!("Starting camera PAN (current_mode: {:?})", state.interaction_manager.mode);
                            state.camera.start_panning(state.mouse_current_pos_screen);
                            state.camera_needs_update = true;
                            needs_redraw = true;
                        } else {
                            debug!("NOT starting pan - we're in node dragging mode");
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
                // Allow hover updates in ConnectionMode since we need to detect nodes for connection creation
                let should_skip_hover = state.is_mouse_left_pressed &&
                    state.interaction_manager.mode == crate::interaction::InteractionMode::Dragging;

                // Skip cursor debug logging during dragging for better performance
                if !should_skip_hover {
                    debug!("Cursor moved to: ({:.1}, {:.1}), left_pressed: {}, mode: {:?}",
                        screen_pos.x, screen_pos.y, state.is_mouse_left_pressed, state.interaction_manager.mode);
                }

                // Unified mouse handling - the interaction system now handles both node and canvas dragging
                let events = state.handle_mouse_move(screen_pos);

                // Handle canvas dragging through interaction manager
                if state.interaction_manager.is_canvas_dragging() {
                    state.interaction_manager.update_canvas_drag(screen_pos, &mut state.camera);
                    state.camera_needs_update = true;
                    debug!("Canvas dragging - camera updated through interaction system");
                }

                // Update hover visual feedback if not dragging
                if !state.mouse_handler.is_dragging() && !state.interaction_manager.is_canvas_dragging() {
                    state.update_hover_visual_feedback();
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

    // Function to register the JavaScript callback from Vue (original simple version)
    // Uses thread_local! storage for simpler, more efficient WASM code
    #[wasm_bindgen(js_name = registerNodeSelectedCallback)]
    pub fn register_node_selected_callback(&self, callback: Function) -> Result<(), JsValue> {
        NODE_SELECTED_CALLBACK.with(|callback_cell| {
            *callback_cell.borrow_mut() = Some(callback);
        });

        log::info!("WASM: Node selected callback registered successfully.");
        Ok(())
    }

  
    
    // Register nodes moved callback
    #[wasm_bindgen(js_name = registerNodesMovedCallback)]
    pub fn register_nodes_moved_callback(&self, callback: Function) -> Result<(), JsValue> {
        NODES_MOVED_CALLBACK.with(|callback_cell| {
            *callback_cell.borrow_mut() = Some(callback);
        });

        log::info!("WASM: Nodes moved callback registered successfully.");
        Ok(())
    }

    // Register node delete request callback
    #[wasm_bindgen(js_name = registerNodeDeleteRequestCallback)]
    pub fn register_node_delete_request_callback(&self, callback: Function) -> Result<(), JsValue> {
        NODE_DELETE_REQUEST_CALLBACK.with(|callback_cell| {
            *callback_cell.borrow_mut() = Some(callback);
        });

        log::info!("WASM: Node delete request callback registered successfully.");
        Ok(())
    }

    // Handle delete confirmation from Vue (simulating backend response)
    #[wasm_bindgen(js_name = confirmNodeDeletion)]
    pub fn confirm_node_deletion(&self, confirmation: JsValue) -> Result<(), JsValue> {
        // 将 JsValue 转换为 NodeDeleteConfirmation
        let delete_confirmation: NodeDeleteConfirmation = match serde_wasm_bindgen::from_value(confirmation) {
            Ok(conf) => conf,
            Err(e) => {
                return Err(JsValue::from_str(&format!("Failed to parse delete confirmation: {:?}", e)));
            }
        };

        // 记录请求ID用于日志
        let request_id_for_log = delete_confirmation.request_id.clone();

        // 发送删除确认命令到应用状态
        let command = UserCommand::ConfirmNodeDeletion {
            request_id: delete_confirmation.request_id,
            success: delete_confirmation.success,
            deleted_node_ids: delete_confirmation.deleted_node_ids,
            failed_node_ids: delete_confirmation.failed_node_ids,
            error_message: delete_confirmation.error_message,
        };

        if self.proxy.send_event(command).is_err() {
            return Err(JsValue::from_str("Failed to send ConfirmNodeDeletion command."));
        }

        log::info!("WASM: Node deletion confirmation processed for request {}", request_id_for_log);
        Ok(())
    }

    // Register connection delete request callback
    #[wasm_bindgen(js_name = registerConnectionDeleteRequestCallback)]
    pub fn register_connection_delete_request_callback(&self, callback: Function) -> Result<(), JsValue> {
        CONNECTION_DELETE_REQUEST_CALLBACK.with(|callback_cell| {
            *callback_cell.borrow_mut() = Some(callback);
        });

        log::info!("WASM: Connection delete request callback registered successfully.");
        Ok(())
    }

    // Register connection create request callback
    #[wasm_bindgen(js_name = registerConnectionCreateRequestCallback)]
    pub fn register_connection_create_request_callback(&self, callback: Function) -> Result<(), JsValue> {
        CONNECTION_CREATE_REQUEST_CALLBACK.with(|callback_cell| {
            *callback_cell.borrow_mut() = Some(callback);
        });

        log::info!("WASM: Connection create request callback registered successfully.");
        Ok(())
    }

    // Handle connection delete confirmation from Vue (simulating backend response)
    #[wasm_bindgen(js_name = confirmConnectionDeletion)]
    pub fn confirm_connection_deletion(&self, confirmation: JsValue) -> Result<(), JsValue> {
        // 将 JsValue 转换为 ConnectionDeleteConfirmation
        let delete_confirmation: ConnectionDeleteConfirmation = match serde_wasm_bindgen::from_value(confirmation) {
            Ok(conf) => conf,
            Err(e) => {
                return Err(JsValue::from_str(&format!("Failed to parse connection delete confirmation: {:?}", e)));
            }
        };

        // 记录请求ID用于日志
        let request_id_for_log = delete_confirmation.request_id.clone();

        // 发送连接删除确认命令到应用状态
        let command = UserCommand::ConfirmConnectionDeletion {
            request_id: delete_confirmation.request_id,
            success: delete_confirmation.success,
            deleted_connection_ids: delete_confirmation.deleted_connection_ids,
            failed_connection_ids: delete_confirmation.failed_connection_ids,
            error_message: delete_confirmation.error_message,
        };

        if self.proxy.send_event(command).is_err() {
            return Err(JsValue::from_str("Failed to send ConfirmConnectionDeletion command."));
        }

        log::info!("WASM: Connection deletion confirmation processed for request {}", request_id_for_log);
        Ok(())
    }

    // Handle connection creation confirmation from Vue (simulating backend response)
    #[wasm_bindgen(js_name = confirmConnectionCreation)]
    pub fn confirm_connection_creation(&self, confirmation: JsValue) -> Result<(), JsValue> {
        // 将 JsValue 转换为 ConnectionCreateConfirmation
        let create_confirmation: ConnectionCreateConfirmation = match serde_wasm_bindgen::from_value(confirmation) {
            Ok(conf) => conf,
            Err(e) => {
                return Err(JsValue::from_str(&format!("Failed to parse connection create confirmation: {:?}", e)));
            }
        };

        // 记录请求ID用于日志
        let request_id_for_log = create_confirmation.request_id.clone();

        // 发送连接创建确认命令到应用状态
        let command = UserCommand::ConfirmConnectionCreation {
            request_id: create_confirmation.request_id,
            success: create_confirmation.success,
            created_connection_id: create_confirmation.created_connection_id,
            from_node_id: create_confirmation.from_node_id,
            to_node_id: create_confirmation.to_node_id,
            connection_type: create_confirmation.connection_type,
            error_message: create_confirmation.error_message,
        };

        if self.proxy.send_event(command).is_err() {
            return Err(JsValue::from_str("Failed to send ConfirmConnectionCreation command."));
        }

        log::info!("WASM: Connection creation confirmation processed for request {}", request_id_for_log);
        Ok(())
    }

    // Register context menu request callback
    #[wasm_bindgen(js_name = registerContextMenuRequestCallback)]
    pub fn register_context_menu_request_callback(&self, callback: Function) -> Result<(), JsValue> {
        CONTEXT_MENU_REQUEST_CALLBACK.with(|callback_cell| {
            *callback_cell.borrow_mut() = Some(callback);
        });

        log::info!("WASM: Context menu request callback registered successfully.");
        Ok(())
    }

    // Handle menu action selection from Vue (when user selects a menu item)
    #[wasm_bindgen(js_name = handleMenuActionSelection)]
    pub fn handle_menu_action_selection(&self, selection: JsValue) -> Result<(), JsValue> {
        // 将 JsValue 转换为 MenuActionSelection
        let menu_selection: MenuActionSelection = match serde_wasm_bindgen::from_value(selection) {
            Ok(sel) => sel,
            Err(e) => {
                log::error!("WASM: Failed to parse menu action selection: {:?}", e);
                return Err(JsValue::from_str(&format!("Failed to parse menu action selection: {:?}", e)));
            }
        };

        log::info!("WASM: Received menu action selection: {}", menu_selection.action);

        // TODO: 根据不同的菜单动作执行相应的操作
        // 目前先记录日志，后续会实现具体的处理逻辑
        match menu_selection.action.as_str() {
            "add_node" => {
                log::info!("WASM: Add node action selected with data: {:?}", menu_selection.action_data);
                // TODO: 实现添加节点的逻辑
            }
            "delete_node" => {
                log::info!("WASM: Delete node action selected");
                // TODO: 实现删除节点的逻辑
            }
            "edit_properties" => {
                log::info!("WASM: Edit properties action selected");
                // TODO: 实现编辑属性的逻辑
            }
            "delete_connection" => {
                log::info!("WASM: Delete connection action selected");
                // TODO: 实现删除连接的逻辑
            }
            _ => {
                log::warn!("WASM: Unknown menu action: {}", menu_selection.action);
            }
        }

        Ok(())
    }

    // 切换连接模式的外部接口 - 供 Vue 直接调用
    #[wasm_bindgen(js_name = setConnectionMode)]
    pub fn set_connection_mode(&self, enabled: bool) -> Result<(), JsValue> {
        let command = UserCommand::SetConnectionMode { enabled };

        if self.proxy.send_event(command).is_err() {
            return Err(JsValue::from_str("Failed to send SetConnectionMode command"));
        }

        log::info!("WASM: Connection mode {} request sent", if enabled { "enable" } else { "disable" });
        Ok(())
    }

    // 创建连接的外部接口 - 供 Vue 直接调用
    #[wasm_bindgen(js_name = createConnection)]
    pub fn create_connection(
        &self,
        from_node_id: String,
        to_node_id: String,
        connection_type: u32,
    ) -> Result<JsValue, JsValue> {
        // 将 u32 转换为 ConnectionType
        let connection_type_enum = crate::config::ConnectionType::from_u32(connection_type);
        let request_id = format!("create_connection_{}", uuid::Uuid::new_v4().to_string());

        let command = UserCommand::CreateConnection {
            from_node_id,
            to_node_id,
            connection_type: connection_type_enum,
            request_id: Some(request_id.clone()),
        };

        if self.proxy.send_event(command).is_err() {
            let mut error_map = serde_json::Map::new();
            error_map.insert("success".to_string(), serde_json::Value::Bool(false));
            error_map.insert("error".to_string(), serde_json::Value::String("Failed to send CreateConnection command".to_string()));
            error_map.insert("request_id".to_string(), serde_json::Value::String(request_id.clone()));

            return serde_wasm_bindgen::to_value(&error_map)
                .map_err(|e| JsValue::from_str(&format!("序列化错误: {}", e)));
        }

        // 立即返回成功响应，实际的连接创建将在后台处理
        let mut result_map = serde_json::Map::new();
        result_map.insert("success".to_string(), serde_json::Value::Bool(true));
        result_map.insert("request_id".to_string(), serde_json::Value::String(request_id.clone()));
        result_map.insert("message".to_string(), serde_json::Value::String("Connection creation request sent".to_string()));

        serde_wasm_bindgen::to_value(&result_map)
            .map_err(|e| JsValue::from_str(&format!("序列化错误: {}", e)))
    }

    // 创建节点的外部接口 - 供 Vue 直接调用
    #[wasm_bindgen(js_name = createNodeAtPosition)]
    pub fn create_node_at_position(
        &self,
        x: f32,
        y: f32,
        node_type: String,
        name: Option<String>,
        element_id: Option<String>,
    ) -> Result<JsValue, JsValue> {
        let node_type_enum = config::ColorTheme::node_type_from_string(&node_type);

        // 解析传入的坐标，假设是屏幕坐标
        let position_screen = cgmath::Vector2::new(x, y);

        // 获取或生成节点信息
        let node_name = name.unwrap_or_else(|| format!("{}_{}", node_type, uuid::Uuid::new_v4().to_string()[..8].to_string()));
        let node_id = element_id.unwrap_or_else(|| uuid::Uuid::new_v4().to_string());

        // 创建元数据
        let metadata = scene::element::Metadata {
            location: scene::element::Location { x: 0.0, y: 0.0 }, // 暂时设为0，将由 SceneRenderer 转换
        };

        // 创建元素数据
        let element_data = scene::element::ElementData {
            name: node_name.clone(),
            node_type: node_type.clone(),
            type_variety: "default".to_string(),
            metadata,
            element_id: node_id.clone(),
        };

        // 生成请求ID
        let request_id = format!("create_node_{}", uuid::Uuid::new_v4().to_string());

        // 通过命令系统发送节点创建请求
        let command = UserCommand::CreateNode {
            position_screen,
            node_type: node_type_enum,
            element_data,
            request_id: Some(request_id.clone()),
        };

        if self.proxy.send_event(command).is_err() {
            let mut error_map = serde_json::Map::new();
            error_map.insert("success".to_string(), serde_json::Value::Bool(false));
            error_map.insert("error".to_string(), serde_json::Value::String("Failed to send CreateNode command".to_string()));
            error_map.insert("request_id".to_string(), serde_json::Value::String(request_id.clone()));

            return serde_wasm_bindgen::to_value(&error_map)
                .map_err(|e| JsValue::from_str(&format!("序列化错误: {}", e)));
        }

        // 立即返回成功响应，实际的节点创建将在后台处理
        let mut result_map = serde_json::Map::new();
        result_map.insert("success".to_string(), serde_json::Value::Bool(true));
        result_map.insert("request_id".to_string(), serde_json::Value::String(request_id.clone()));
        result_map.insert("message".to_string(), serde_json::Value::String("Node creation request sent".to_string()));

        serde_wasm_bindgen::to_value(&result_map)
            .map_err(|e| JsValue::from_str(&format!("序列化错误: {}", e)))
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

