use serde::{Deserialize, Serialize};

use super::world::{CableId, NodeId};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cable {
    pub id: CableId,
    pub from: NodeId,
    pub to: NodeId,
    pub cable_type: CableType,
    pub length_meters: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum CableType {
    Cat6A,
    DirectAttachCopper,
    SingleModeFiber,
    MultiModeFiber,
}
