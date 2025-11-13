use serde::Deserialize;

use super::element::ElementData;
use super::connection::ConnectionData;

#[derive(Deserialize, Debug, Clone)]
pub struct FullTopologyData {
    pub elements: Vec<ElementData>,
    pub connections: Vec<ConnectionData>,
}