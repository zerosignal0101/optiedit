// src/commands.rs
use crate::app_state::State;

// Import the helper function from lib.rs
#[cfg(target_arch = "wasm32")]
use crate::call_js_node_selected_callback;



#[allow(unused)]
#[derive(Debug, Clone, PartialEq)]
pub enum UserCommand {
    AttachCanvas(String),
    StateInitialized, // Notifies App that State setup is complete
    DestroyView,

    // Simulation commands
    SimulateNodeSelection(String),

    // Interaction commands
    MouseClick { screen_pos: [f32; 2], world_pos: [f32; 2], ctrl_pressed: bool },
    MouseRelease { screen_pos: [f32; 2], world_pos: [f32; 2] },
    MouseMove { screen_pos: [f32; 2], world_pos: [f32; 2] },
    MouseRightClick { screen_pos: [f32; 2], world_pos: [f32; 2] },

    // Selection commands
    SelectElement(String),
    DeselectElement(String),
    ClearSelection,

    // Context menu commands
    RequestContextMenu {
        menu_type: String,              // "empty_space", "node", "connection", "multiple"
        position: [f32; 2],             // 屏幕坐标
        world_position: [f32; 2],       // 世界坐标
        target_element_id: Option<String>, // 目标元素ID
        selected_elements: Vec<String>, // 当前选中的元素
    },

    // Node addition commands
    CreateNode {
        position_screen: cgmath::Vector2<f32>, // 屏幕坐标位置
        node_type: crate::config::NodeType,    // 节点类型
        element_data: crate::scene::element::ElementData, // 节点数据
        request_id: Option<String>,             // 请求ID
    },
    AddNodeAtPosition {
        position: [f32; 2],       // 世界坐标位置
        node_type: String,        // 节点类型
        temporary_id: String,      // 临时ID，用于标识预览节点
    },
    ConfirmNodeCreation {
        position: [f32; 2],       // 确认创建位置
        node_type: String,        // 节点类型
        request_id: String,       // 请求ID
    },

    // Keyboard shortcuts
    Undo,
    Redo,
    Save,
    Open,
    ZoomIn,
    ZoomOut,
    ZoomReset,
    ToggleTheme,

    // Connection mode
    SetConnectionMode { enabled: bool },

    // Connection creation
    CreateConnection {
        from_node_id: String,
        to_node_id: String,
        connection_type: crate::config::ConnectionType,
        request_id: Option<String>,
    },

    // Drag and drop
    DragStart { element_id: String, start_pos: [f32; 2] },
    DragUpdate { delta: [f32; 2] },
    DragEnd,

    // View commands
    PanCamera { delta: [f32; 2] },

    // Node deletion commands
    RequestNodeDeletion,                          // Delete键触发删除请求
    ConfirmNodeDeletion {
        request_id: String,
        success: bool,
        deleted_node_ids: Vec<String>,
        failed_node_ids: Vec<String>,
        error_message: Option<String>,
    },

    // Connection deletion commands
    RequestConnectionDeletion,                    // Delete键触发连接删除请求
    ConfirmConnectionDeletion {
        request_id: String,
        success: bool,
        deleted_connection_ids: Vec<String>,
        failed_connection_ids: Vec<String>,
        error_message: Option<String>,
    },

    // Connection creation commands
    ConfirmConnectionCreation {
        request_id: String,
        success: bool,
        created_connection_id: Option<String>,
        from_node_id: Option<String>,
        to_node_id: Option<String>,
        connection_type: Option<String>,
        error_message: Option<String>,
    },

    // Topology import commands
    ImportTopology {
        topology_json: String,
    },

    // Theme switch command
    SetTheme {
        theme: crate::config::Theme,
    },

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

            // Handle the simulation command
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

            // Interaction commands will be handled by the interaction manager
            UserCommand::MouseClick { .. } => {
                // TODO: Delegate to interaction manager
                log::info!("Mouse click command received");
            }
            UserCommand::MouseRelease { .. } => {
                // TODO: Delegate to interaction manager
                log::info!("Mouse release command received");
            }
            UserCommand::MouseMove { .. } => {
                // TODO: Delegate to interaction manager
            }
            UserCommand::MouseRightClick { .. } => {
                // TODO: Delegate to interaction manager
                log::info!("Mouse right click command received");
            }

            UserCommand::CreateNode {
                position_screen,
                node_type,
                element_data,
                request_id
            } => {
                log::info!("Creating node at screen position ({:.1}, {:.1}) with type: {:?}, request_id: {:?}",
                    position_screen.x, position_screen.y, node_type, request_id);

                // 将屏幕坐标转换为世界坐标
                let position_world = self.camera.screen_to_world(glam::Vec2::new(position_screen.x, position_screen.y));

                // 创建新的节点数据，更新位置信息
                let mut new_element_data = element_data;
                new_element_data.metadata.location.x = position_world.x;
                new_element_data.metadata.location.y = position_world.y;

                // 将节点添加到拓扑数据中
                if let Some(topology) = self.topology_renderer.get_topology_mut() {
                    topology.elements.push(new_element_data.clone());

                    log::info!("Node added to topology: {} at ({:.1}, {:.1})",
                        new_element_data.element_id, position_world.x, position_world.y);

                    // 创建拓扑数据的克隆以重新加载
                    let updated_topology = topology.clone();

                    // 重新加载拓扑到渲染器
                    self.topology_renderer.load_topology(updated_topology, &self.device);
                    self.topology_renderer.update_gpu_buffers(&self.queue);

                    // 立即更新文本标签字体大小，防止添加后文本大小闪烁
                    self.topology_renderer.force_update_text_font_sizes(&self.camera);

                    // 可选：自动选择新创建的节点
                    self.selection_state.clear_all();
                    self.selection_state.select_node(
                        new_element_data.element_id.clone(),
                        crate::interaction::selection::SelectionMode::Single
                    );

                    #[cfg(target_arch = "wasm32")]
                    {
                        use crate::call_js_node_selected_callback;
                        call_js_node_selected_callback(new_element_data.element_id.clone());
                    }

                    log::info!("Node creation completed and topology updated");
                } else {
                    log::error!("Cannot access topology data for node creation");
                }
            }

            UserCommand::RequestContextMenu {
                menu_type,
                position,
                world_position,
                target_element_id,
                selected_elements
            } => {
                log::info!("Requesting context menu: type={}, position=({:.1}, {:.1}), world=({:.1}, {:.1}), target={:?}, selected_count={}",
                    menu_type, position[0], position[1], world_position[0], world_position[1], target_element_id, selected_elements.len());

                #[cfg(target_arch = "wasm32")]
                {
                    use crate::{ContextMenuRequest, call_js_context_menu_request_callback};

                    let menu_request = ContextMenuRequest {
                        menu_type,
                        position,
                        world_position,
                        target_element_id,
                        selected_elements,
                        timestamp: js_sys::Date::now(),
                    };

                    // 调用 JS 回调通知 Vue 显示右键菜单
                    call_js_context_menu_request_callback(menu_request);
                }
            }

            UserCommand::AddNodeAtPosition {
                position,
                node_type,
                temporary_id
            } => {
                log::info!("Adding temporary node at position ({:.1}, {:.1}) with type: {}",
                    position[0], position[1], node_type);

                // TODO: 实现临时节点的添加和预览逻辑
                // 这里可以在拓扑中添加一个临时节点，等待确认
            }

            UserCommand::ConfirmNodeCreation {
                position,
                node_type,
                request_id
            } => {
                log::info!("Confirming node creation at position ({:.1}, {:.1}) with type: {}, request_id: {}",
                    position[0], position[1], node_type, request_id);

                // TODO: 实现节点创建确认逻辑
                // 1. 创建节点创建请求
                // 2. 发送给Vue确认
                // 3. Vue确认后创建正式节点
            }

            UserCommand::SelectElement(element_id) => {
                log::info!("Element selected: {}", element_id);

                // 更新选择状态
                let _changes = self.selection_state.select_node(
                    element_id.clone(),
                    crate::interaction::selection::SelectionMode::Single
                );

                #[cfg(target_arch = "wasm32")]
                {
                    // 调用简化的节点选择回调
                    call_js_node_selected_callback(element_id.clone());
                }
            }

            UserCommand::DeselectElement(element_id) => {
                log::info!("Element deselected: {}", element_id);

                // 从选择状态中移除元素
                if self.selection_state.is_node_selected(&element_id) {
                    self.selection_state.selected_nodes.remove(&element_id);

                    #[cfg(target_arch = "wasm32")]
                    {
                        // 调用取消选择回调，传递空值表示取消选择
                        call_js_node_selected_callback("".to_string());
                    }
                }
            }

            UserCommand::ClearSelection => {
                log::info!("Selection cleared");

                // 清空所有选择
                let _changes = self.selection_state.clear_all();

                #[cfg(target_arch = "wasm32")]
                {
                    // 调用清空选择回调，传递空值表示清空选择
                    call_js_node_selected_callback("".to_string());
                }
            }

            UserCommand::ZoomIn => {
                self.camera.zoom_by(1.2, self.camera.screen_to_world(self.mouse_current_pos_screen));
                self.camera_needs_update = true;
            }

            UserCommand::ZoomOut => {
                self.camera.zoom_by(0.8, self.camera.screen_to_world(self.mouse_current_pos_screen));
                self.camera_needs_update = true;
            }

            UserCommand::ZoomReset => {
                self.camera.reset_zoom();
                self.camera_needs_update = true;
            }

            UserCommand::ToggleTheme => {
                log::info!("Theme toggle requested");
                // TODO: Implement theme toggle
            }

            UserCommand::SetConnectionMode { enabled } => {
                log::info!("Setting connection mode: {}", enabled);
                self.interaction_manager.set_connection_mode(enabled);

                #[cfg(target_arch = "wasm32")]
                {
                    // 可以在这里添加回调通知 Vue 连接模式状态变化
                    // 目前先记录日志
                    log::info!("WASM: Connection mode set to {}", enabled);
                }
            }

            UserCommand::CreateConnection {
                from_node_id,
                to_node_id,
                connection_type,
                request_id
            } => {
                log::info!("Creating connection: {} -> {} with type {:?}, request_id: {:?}",
                    from_node_id, to_node_id, connection_type, request_id);

                // 创建连接数据
                let connection_id = format!("conn_{}", uuid::Uuid::new_v4().to_string());
                let connection_data = crate::scene::connection::ConnectionData {
                    from_node: from_node_id.clone(),
                    to_node: to_node_id.clone(),
                    connection_id: connection_id.clone(),
                };

                // 将连接添加到拓扑数据中
                if let Some(topology) = self.topology_renderer.get_topology_mut() {
                    topology.connections.push(connection_data.clone());

                    log::info!("Connection added to topology: {} from {} to {}",
                        connection_data.connection_id, from_node_id, to_node_id);

                    // 创建拓扑数据的克隆以重新加载
                    let updated_topology = topology.clone();

                    // 重新加载拓扑到渲染器
                    self.topology_renderer.load_topology(updated_topology, &self.device);
                    self.topology_renderer.update_gpu_buffers(&self.queue);

                    log::info!("Connection creation completed and topology updated");
                } else {
                    log::error!("Cannot access topology data for connection creation");
                }
            }

            // Camera panning
            UserCommand::PanCamera { delta } => {
                let delta_vec = glam::Vec2::new(delta[0], delta[1]);
                self.camera.pan_by(delta_vec);
                self.camera_needs_update = true;
            }

            // Drag and drop commands
            UserCommand::DragStart { element_id, start_pos } => {
                log::info!("Drag started for element: {} at {:?}", element_id, start_pos);
                // TODO: Implement drag start logic
            }

            UserCommand::DragUpdate { delta } => {
                log::debug!("Drag update delta: {:?}", delta);
                // TODO: Implement drag update logic
            }

            UserCommand::DragEnd => {
                log::info!("Drag ended");
                // TODO: Implement drag end logic
            }

            // Other commands
            UserCommand::Undo => {
                log::info!("Undo requested");
                // TODO: Implement undo
            }

            UserCommand::Redo => {
                log::info!("Redo requested");
                // TODO: Implement redo
            }

            UserCommand::Save => {
                log::info!("Save requested");
                // TODO: Implement save
            }

            // Node deletion commands
            UserCommand::RequestNodeDeletion => {
                log::info!("Delete key pressed - requesting node deletion");

                // 获取当前选中的节点
                let selected_nodes: Vec<String> = self.selection_state.selected_nodes.iter().cloned().collect();

                if selected_nodes.is_empty() {
                    log::info!("No nodes selected for deletion");
                    // TODO: 可能需要显示用户提示
                    return;
                }

                log::info!("Requesting deletion of {} selected nodes: {:?}", selected_nodes.len(), selected_nodes);

                // 生成唯一的请求ID
                #[cfg(target_arch = "wasm32")]
                let request_id = if cfg!(target_arch = "wasm32") {
                    format!("delete_{}_{}", js_sys::Date::now() as u64, selected_nodes.len())
                } else {
                    format!("delete{}_{}",
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_millis(),
                        selected_nodes.len()
                    )
                };

                // 创建删除请求
                #[cfg(target_arch = "wasm32")]
                {
                    use crate::{NodeDeleteRequest, call_js_node_delete_request_callback};

                    let delete_request = NodeDeleteRequest {
                        node_ids: selected_nodes.clone(),
                        timestamp: js_sys::Date::now(),
                        request_id: request_id.clone(),
                    };

                    // 调用 JS 回调通知 Vue 删除请求
                    call_js_node_delete_request_callback(delete_request);
                }

                // 将删除请求保存到状态中，等待确认
                // TODO: 添加删除请求状态管理
            }

            UserCommand::ConfirmNodeDeletion {
                request_id,
                success,
                deleted_node_ids,
                failed_node_ids,
                error_message
            } => {
                log::info!("Received node deletion confirmation for request {}: success={}",
                    request_id, success);

                if success {
                    log::info!("Successfully deleted {} nodes: {:?}",
                        deleted_node_ids.len(), deleted_node_ids);

                    // 从拓扑数据中删除节点
                    if let Some(topology) = self.topology_renderer.get_topology_mut() {
                        // 记录删除前的连接数量
                        let initial_connection_count = topology.connections.len();

                        // 从连接列表中删除相关的连接
                        let deleted_connections: Vec<String> = topology.connections.iter()
                            .filter(|connection| {
                                deleted_node_ids.contains(&connection.from_node) ||
                                deleted_node_ids.contains(&connection.to_node)
                            })
                            .map(|connection| connection.connection_id.clone())
                            .collect();

                        // 从节点列表中删除
                        topology.elements.retain(|element| !deleted_node_ids.contains(&element.element_id));

                        // 从连接列表中删除相关的连接
                        topology.connections.retain(|connection| {
                            !deleted_node_ids.contains(&connection.from_node) &&
                            !deleted_node_ids.contains(&connection.to_node)
                        });

                        let final_connection_count = topology.connections.len();
                        let deleted_count = deleted_connections.len();

                        if deleted_count > 0 {
                            log::info!("自动删除了 {} 个相关连接: {:?}", deleted_count, deleted_connections);
                        }

                        // 创建拓扑数据的克隆以重新加载
                        let updated_topology = topology.clone();

                        // 重新加载拓扑到渲染器
                        self.topology_renderer.load_topology(updated_topology, &self.device);
                        self.topology_renderer.update_gpu_buffers(&self.queue);

                        // 立即更新文本标签字体大小，防止删除后文本大小闪烁
                        self.topology_renderer.force_update_text_font_sizes(&self.camera);

                        log::info!("拓扑更新完成: 节点 {} -> 连接 {} -> {}",
                            initial_connection_count, final_connection_count,
                            if deleted_count > 0 { format!("(删除了 {} 个连接)", deleted_count) } else { "无连接删除".to_string() });
                    }

                    // 从选择状态中移除已删除的节点
                    for node_id in &deleted_node_ids {
                        self.selection_state.selected_nodes.remove(node_id);
                    }

                    // 触发选择变更回调
                    #[cfg(target_arch = "wasm32")]
                    {
                        use crate::call_js_node_selected_callback;
                        call_js_node_selected_callback("".to_string()); // 清空选择
                    }

                    log::info!("Node deletion completed and topology updated");
                } else {
                    log::warn!("Node deletion failed for request {}: {:?}", request_id, error_message);
                    // TODO: 显示错误信息给用户
                }
            }

            // Connection deletion commands
            UserCommand::RequestConnectionDeletion => {
                log::info!("Delete key pressed - requesting connection deletion");

                // 获取当前选中的连接
                let selected_connections: Vec<String> = self.selection_state.selected_connections.iter().cloned().collect();

                if selected_connections.is_empty() {
                    log::info!("No connections selected for deletion");
                    // TODO: 可能需要显示用户提示
                    return;
                }

                log::info!("Requesting deletion of {} selected connections: {:?}", selected_connections.len(), selected_connections);

                // 将选中的连接ID转换为标准的connection_id格式
                // 对于双向连接，需要将canonical_id转换为实际的connection_id列表
                let mut standard_connection_ids = Vec::new();

                if let Some(topology) = self.topology_renderer.get_topology() {
                    for selected_id in &selected_connections {
                        if selected_id.starts_with("bidirectional_") {
                            // 这是双向连接的canonical_id，需要找到对应的实际连接
                            for connection in &topology.connections {
                                let canonical_id = crate::scene::connection::InteractionConnectionData::create_canonical_id(
                                    &connection.from_node,
                                    &connection.to_node
                                );
                                if canonical_id == *selected_id {
                                    standard_connection_ids.push(connection.connection_id.clone());
                                }
                            }
                        } else {
                            // 这是标准的connection_id，直接添加
                            standard_connection_ids.push(selected_id.clone());
                        }
                    }
                } else {
                    // 如果无法获取拓扑数据，直接使用原始ID
                    standard_connection_ids = selected_connections.clone();
                }

                log::info!("Converted to standard connection IDs: {:?}", standard_connection_ids);

                // 生成唯一的请求ID
                #[cfg(target_arch = "wasm32")]
                let request_id = if cfg!(target_arch = "wasm32") {
                    format!("conn_delete_{}_{}", js_sys::Date::now() as u64, standard_connection_ids.len())
                } else {
                    format!("conn_delete{}_{}",
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_millis(),
                        standard_connection_ids.len()
                    )
                };

                // 创建连接删除请求
                #[cfg(target_arch = "wasm32")]
                {
                    use crate::{ConnectionDeleteRequest, call_js_connection_delete_request_callback};

                    let delete_request = ConnectionDeleteRequest {
                        connection_ids: standard_connection_ids.clone(),
                        timestamp: js_sys::Date::now(),
                        request_id: request_id.clone(),
                    };

                    // 调用 JS 回调通知 Vue 连接删除请求
                    call_js_connection_delete_request_callback(delete_request);
                }

                // 将删除请求保存到状态中，等待确认
                // TODO: 添加连接删除请求状态管理
            }

            UserCommand::ConfirmConnectionDeletion {
                request_id,
                success,
                deleted_connection_ids,
                failed_connection_ids,
                error_message
            } => {
                // 记录删除前的连接模式状态
                let was_in_connection_mode = self.interaction_manager.is_in_connection_mode();
                log::info!("Before connection deletion - connection mode: {}", was_in_connection_mode);
                log::info!("Received connection deletion confirmation for request {}: success={}",
                    request_id, success);

                if success {
                    log::info!("Successfully deleted {} connections: {:?}",
                        deleted_connection_ids.len(), deleted_connection_ids);

                    // 从拓扑数据中删除连接
                    if let Some(topology) = self.topology_renderer.get_topology_mut() {
                        // 从连接列表中删除 - 现在只需要匹配标准的 connection_id
                        let initial_count = topology.connections.len();
                        topology.connections.retain(|connection| !deleted_connection_ids.contains(&connection.connection_id));
                        let final_count = topology.connections.len();

                        log::info!("从拓扑中删除了 {} 个连接: {} -> {}",
                            initial_count - final_count, initial_count, final_count);

                        // 创建拓扑数据的克隆以重新加载
                        let updated_topology = topology.clone();

                        // 重新加载拓扑到渲染器
                        self.topology_renderer.load_topology(updated_topology, &self.device);
                        self.topology_renderer.update_gpu_buffers(&self.queue);

                        // 立即更新文本标签字体大小，防止删除后文本大小闪烁
                        self.topology_renderer.force_update_text_font_sizes(&self.camera);
                    }

                    // 从选择状态中移除已删除的连接
                    for connection_id in &deleted_connection_ids {
                        self.selection_state.selected_connections.remove(connection_id);
                    }

                    // 对于双向连接，还需要清除可能存在的 canonical_id 选择状态
                    // 重新计算当前选择状态中哪些是双向连接的canonical_id，并清理它们
                    if let Some(topology) = self.topology_renderer.get_topology() {
                        let canonical_ids_to_remove: Vec<String> = self.selection_state.selected_connections
                            .iter()
                            .filter(|&selected_id| selected_id.starts_with("bidirectional_"))
                            .filter(|canonical_id| {
                                // 检查这个canonical_id对应的实际连接是否已被删除
                                topology.connections.iter().any(|conn| {
                                    let conn_canonical_id = crate::scene::connection::InteractionConnectionData::create_canonical_id(
                                        &conn.from_node,
                                        &conn.to_node
                                    );
                                    conn_canonical_id == **canonical_id && deleted_connection_ids.contains(&conn.connection_id)
                                })
                            })
                            .cloned()
                            .collect();

                        for canonical_id in canonical_ids_to_remove {
                            self.selection_state.selected_connections.remove(&canonical_id);
                        }
                    }

                    // 触发选择变更回调
                    #[cfg(target_arch = "wasm32")]
                    {
                        use crate::call_js_node_selected_callback;
                        call_js_node_selected_callback("".to_string()); // 清空选择
                    }

                    // 如果删除前处于连接模式，重新启用连接模式
                    if was_in_connection_mode {
                        log::info!("Restoring connection mode after deletion");
                        self.interaction_manager.set_connection_mode(true);
                    }

                    log::info!("Connection deletion completed and topology updated");
                } else {
                    log::warn!("Connection deletion failed for request {}: {:?}", request_id, error_message);
                    // TODO: 显示错误信息给用户
                }
            }

            UserCommand::ConfirmConnectionCreation {
                request_id,
                success,
                created_connection_id,
                from_node_id,
                to_node_id,
                connection_type,
                error_message
            } => {
                log::info!("Received connection creation confirmation for request {}: success={}",
                    request_id, success);

                if success {
                    if let (Some(conn_id), Some(from_id), Some(to_id), Some(conn_type)) =
                        (&created_connection_id, &from_node_id, &to_node_id, &connection_type) {
                        log::info!("Successfully created connection {} from {} to {} with type {}",
                            conn_id, from_id, to_id, conn_type);

                        // 实际将连接添加到拓扑数据中
                        // Vue 模拟了后端响应，但我们需要在这里真正添加连接
                        let connection_data = crate::scene::connection::ConnectionData {
                            from_node: from_id.clone(),
                            to_node: to_id.clone(),
                            connection_id: conn_id.clone(),
                        };

                        // 将连接添加到拓扑数据中
                        if let Some(topology) = self.topology_renderer.get_topology_mut() {
                            topology.connections.push(connection_data.clone());

                            log::info!("Connection added to topology: {} from {} to {}",
                                connection_data.connection_id, from_id, to_id);

                            // 创建拓扑数据的克隆以重新加载
                            let updated_topology = topology.clone();

                            // 重新加载拓扑到渲染器
                            self.topology_renderer.load_topology(updated_topology, &self.device);
                            self.topology_renderer.update_gpu_buffers(&self.queue);

                            log::info!("Connection creation completed and topology updated");
                        } else {
                            log::error!("Cannot access topology data for connection creation");
                        }
                    } else {
                        log::error!("Connection creation confirmation missing required data: {:?}",
                            (created_connection_id, from_node_id, to_node_id, connection_type));
                    }
                } else {
                    log::warn!("Connection creation failed for request {}: {:?}", request_id, error_message);
                    // TODO: 显示错误信息给用户
                }
            }

            UserCommand::ImportTopology { topology_json } => {
                log::info!("Importing topology from JSON");

                match self.load_topology_data(&topology_json) {
                    Ok(()) => {
                        log::info!("Topology imported successfully!");
                        // 清空当前选择状态
                        self.selection_state.clear_all();

                        // 触发选择变更回调，通知Vue清空选择
                        #[cfg(target_arch = "wasm32")]
                        {
                            use crate::call_js_node_selected_callback;
                            call_js_node_selected_callback("".to_string());
                        }

                        log::info!("Topology import completed and selection cleared");
                    }
                    Err(e) => {
                        log::error!("Failed to import topology: {}", e);
                        #[cfg(target_arch = "wasm32")]
                        {
                            // 可以通过回调通知Vue导入失败
                            log::warn!("Topology import failed: {}", e);
                        }
                    }
                }
            }

            UserCommand::SetTheme { theme } => {
                log::info!("Setting theme to: {:?}", theme);

                // 更新全局配置中的主题设置
                crate::config::init_config(crate::config::AppConfig::with_theme(theme));

                // 重新加载拓扑以应用新的主题颜色
                if let Some(topology) = self.topology_renderer.get_topology().cloned() {
                    self.topology_renderer.load_topology(topology, &self.device);
                    self.topology_renderer.update_gpu_buffers(&self.queue);
                    log::info!("Theme updated and topology reloaded with new colors");
                }
            }

            UserCommand::Open => {
                log::info!("Open requested");
                // TODO: Implement open
            }
        }
    }
}
