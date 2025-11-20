use serde::Deserialize;
use glam::Vec2;

use super::element::ElementData;
use super::connection::ConnectionData;

#[derive(Deserialize, Debug, Clone)]
pub struct FullTopologyData {
    pub elements: Vec<ElementData>,
    pub connections: Vec<ConnectionData>,
}

impl FullTopologyData {
    /// 计算拓扑的边界框
    /// 返回 (min_pos, max_pos) 表示边界框的对角顶点
    pub fn calculate_bounds(&self) -> Option<(Vec2, Vec2)> {
        if self.elements.is_empty() {
            return None;
        }

        // 初始化边界为第一个节点的位置
        let first_pos = &self.elements[0].metadata.location;
        let mut min_x = first_pos.x;
        let mut max_x = first_pos.x;
        let mut min_y = first_pos.y;
        let mut max_y = first_pos.y;

        // 遍历所有节点，更新边界
        for element in &self.elements {
            let pos = &element.metadata.location;
            min_x = min_x.min(pos.x);
            max_x = max_x.max(pos.x);
            min_y = min_y.min(pos.y);
            max_y = max_y.max(pos.y);
        }

        Some((Vec2::new(min_x, min_y), Vec2::new(max_x, max_y)))
    }
}