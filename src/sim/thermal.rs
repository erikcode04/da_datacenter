use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ThermalGrid {
    pub ambient_celsius: u8,
    pub crac_units: u8,
}
