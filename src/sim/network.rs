use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkPort {
    pub name: String,
    pub state: PortState,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PortState {
    Down,
    LinkUp { speed_gbps: u32, rx_bps: u64 },
}
