use serde::{Deserialize, Serialize};
use std::collections::HashSet;

use super::world::{Rack, RackId, RackSlot};

pub const WARNING_TEMP_C: f32 = 65.0;
pub const THROTTLE_TEMP_C: f32 = 70.0;
pub const SHUTDOWN_TEMP_C: f32 = 80.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CoolingId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CoolingType {
    CracCompressor,
    CrahChilledWater,
    RearDoorHx { rack_id: RackId },
}

impl std::fmt::Display for CoolingType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::CracCompressor => "CRAC (kompressor)",
            Self::CrahChilledWater => "CRAH (kylvatten)",
            Self::RearDoorHx { .. } => "Rear-door HX",
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoolingUnit {
    pub id: CoolingId,
    pub unit_type: CoolingType,
    pub target_supply_temp_c: f32,
    pub fan_speed_pct: f32,
    pub rated_capacity_kw: f32,
    pub cooling_capacity_kw: f32,
    pub power_draw_kw: f32,
    pub filter_clog_pct: f32,
    pub fault: Option<String>,
}

impl CoolingUnit {
    pub fn demo(id: CoolingId, unit_type: CoolingType) -> Self {
        Self {
            id,
            unit_type,
            target_supply_temp_c: 20.0,
            fan_speed_pct: 75.0,
            rated_capacity_kw: 2.0,
            cooling_capacity_kw: 0.0,
            power_draw_kw: 0.0,
            filter_clog_pct: 0.0,
            fault: None,
        }
    }

    fn update(&mut self, hot_aisle_temp_c: f32) {
        let fan = (self.fan_speed_pct / 100.0).clamp(0.0, 1.0);
        let filter_efficiency = 1.0 - 0.8 * (self.filter_clog_pct / 100.0).clamp(0.0, 1.0);
        let demand = ((hot_aisle_temp_c - self.target_supply_temp_c) / 12.0).clamp(0.0, 1.0);
        self.cooling_capacity_kw =
            self.rated_capacity_kw.max(0.0) * fan * filter_efficiency * demand;
        let cop = match self.unit_type {
            CoolingType::CracCompressor => 3.0,
            CoolingType::CrahChilledWater => 6.0,
            CoolingType::RearDoorHx { .. } => 8.0,
        };
        self.power_draw_kw = 0.03 * fan.powi(3) + self.cooling_capacity_kw / cop;
        self.filter_clog_pct = (self.filter_clog_pct + 0.002 * fan).min(100.0);
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThermalGrid {
    pub room_temp_c: f32,
    pub cold_aisle_temp_c: f32,
    pub hot_aisle_temp_c: f32,
    pub it_power_kw: f32,
    pub cooling_power_kw: f32,
}

impl Default for ThermalGrid {
    fn default() -> Self {
        Self {
            room_temp_c: 22.0,
            cold_aisle_temp_c: 22.0,
            hot_aisle_temp_c: 22.0,
            it_power_kw: 0.0,
            cooling_power_kw: 0.0,
        }
    }
}

impl ThermalGrid {
    pub fn pue(&self) -> Option<f32> {
        (self.it_power_kw > 0.0)
            .then(|| (self.it_power_kw + self.cooling_power_kw) / self.it_power_kw)
    }

    pub fn update(
        &mut self,
        cooling_units: &mut [CoolingUnit],
        racks: &mut [Rack],
        hall_racks: &HashSet<RackId>,
        hall_cooling: &HashSet<CoolingId>,
        located_cooling: &HashSet<CoolingId>,
    ) {
        let active: Vec<bool> = cooling_units
            .iter()
            .map(|unit| match unit.unit_type {
                CoolingType::RearDoorHx { rack_id } => hall_racks.contains(&rack_id),
                _ => hall_cooling.contains(&unit.id),
            })
            .collect();
        let total_w: f32 = racks
            .iter()
            .filter(|rack| hall_racks.contains(&rack.id))
            .map(|rack| rack.pdu_a.load_w + rack.pdu_b.load_w)
            .sum();
        self.it_power_kw = total_w / 1000.0;
        let exhaust_rise = if total_w > 0.0 {
            racks
                .iter()
                .filter(|rack| hall_racks.contains(&rack.id))
                .map(|rack| {
                    (rack.exhaust_temp_c - rack.intake_temp_c).max(0.0)
                        * (rack.pdu_a.load_w + rack.pdu_b.load_w)
                        / total_w
                })
                .sum()
        } else {
            0.0
        };
        let return_air_temp = self.room_temp_c + exhaust_rise;
        let mut rear_removed = vec![0.0_f32; racks.len()];
        for (unit, active) in cooling_units.iter_mut().zip(&active) {
            unit.fault = None;
            if !active {
                unit.cooling_capacity_kw = 0.0;
                unit.power_draw_kw = 0.0;
                if let CoolingType::RearDoorHx { rack_id } = unit.unit_type {
                    if !racks.iter().any(|rack| rack.id == rack_id) {
                        unit.fault = Some(format!("Rack {:?} saknas", rack_id));
                    }
                } else if !located_cooling.contains(&unit.id) {
                    unit.fault = Some("Kylenheten saknar golvposition".into());
                }
                continue;
            }
            if let CoolingType::RearDoorHx { rack_id } = unit.unit_type {
                if let Some(index) = racks.iter().position(|rack| rack.id == rack_id) {
                    let rack = &racks[index];
                    unit.update(rack.exhaust_temp_c);
                    let rack_kw = (rack.pdu_a.load_w + rack.pdu_b.load_w) / 1000.0;
                    unit.cooling_capacity_kw = unit
                        .cooling_capacity_kw
                        .min((rack_kw - rear_removed[index]).max(0.0));
                    unit.power_draw_kw = 0.03
                        * (unit.fan_speed_pct / 100.0).clamp(0.0, 1.0).powi(3)
                        + unit.cooling_capacity_kw / 8.0;
                    rear_removed[index] += unit.cooling_capacity_kw;
                } else {
                    unit.cooling_capacity_kw = 0.0;
                    unit.power_draw_kw = 0.0;
                    unit.fault = Some(format!("Rack {:?} saknas", rack_id));
                }
            } else {
                unit.update(return_air_temp);
            }
        }
        for (index, rack) in racks.iter_mut().enumerate() {
            let rack_kw = (rack.pdu_a.load_w + rack.pdu_b.load_w) / 1000.0;
            if rack_kw > 0.0 {
                let remaining_fraction = (1.0 - rear_removed[index] / rack_kw).max(0.0);
                rack.exhaust_temp_c = rack.intake_temp_c
                    + (rack.exhaust_temp_c - rack.intake_temp_c).max(0.0) * remaining_fraction;
            }
        }
        let remaining_rise: f32 = if total_w > 0.0 {
            racks
                .iter()
                .filter(|rack| hall_racks.contains(&rack.id))
                .map(|rack| {
                    (rack.exhaust_temp_c - rack.intake_temp_c).max(0.0)
                        * (rack.pdu_a.load_w + rack.pdu_b.load_w)
                        / total_w
                })
                .sum()
        } else {
            0.0
        };
        self.hot_aisle_temp_c = self.room_temp_c + remaining_rise;
        let cooling_kw: f32 = cooling_units
            .iter()
            .map(|unit| unit.cooling_capacity_kw)
            .sum();
        self.cooling_power_kw = cooling_units.iter().map(|unit| unit.power_draw_kw).sum();
        // One tick is one second; the room's effective thermal mass is 300 kJ/°C.
        self.room_temp_c += (self.it_power_kw - cooling_kw) / 300.0;
        let airflow: f32 = cooling_units
            .iter()
            .zip(&active)
            .filter(|(unit, active)| {
                **active && !matches!(unit.unit_type, CoolingType::RearDoorHx { .. })
            })
            .map(|(unit, _)| {
                (unit.fan_speed_pct / 100.0).clamp(0.0, 1.0)
                    * (1.0 - 0.8 * (unit.filter_clog_pct / 100.0).clamp(0.0, 1.0))
            })
            .sum();
        let min_target = cooling_units
            .iter()
            .zip(&active)
            .filter(|(unit, active)| {
                **active
                    && unit.fan_speed_pct > 0.0
                    && !matches!(unit.unit_type, CoolingType::RearDoorHx { .. })
            })
            .map(|(unit, _)| unit.target_supply_temp_c)
            .reduce(f32::min);
        let max_drop = min_target
            .map(|target| (self.room_temp_c - target).max(0.0))
            .unwrap_or(0.0);
        let room_cooling_kw: f32 = cooling_units
            .iter()
            .filter(|unit| !matches!(unit.unit_type, CoolingType::RearDoorHx { .. }))
            .map(|unit| unit.cooling_capacity_kw)
            .sum();
        let drop = if airflow > 0.0 {
            (room_cooling_kw * 3.0 / airflow).min(max_drop)
        } else {
            0.0
        };
        self.cold_aisle_temp_c = self.room_temp_c - drop;
    }
}

pub fn rack_intake_temperature(
    cold_c: f32,
    exhaust_c: f32,
    slots: &[RackSlot],
    blockage: f32,
) -> f32 {
    let empty_fraction = if slots.is_empty() {
        0.0
    } else {
        slots
            .iter()
            .filter(|slot| matches!(slot, RackSlot::Empty))
            .count() as f32
            / slots.len() as f32
    };
    cold_c
        + (exhaust_c - cold_c).max(0.0) * (0.25 * empty_fraction + 0.2 * blockage.clamp(0.0, 1.0))
}

pub fn cpu_temperature(current: f32, intake: f32, power_w: f32, fan_health: f32) -> f32 {
    let cooling = fan_health.clamp(0.15, 1.0);
    let target = intake + power_w * 0.18 / cooling;
    current + (target - current) * 0.12
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blanking_and_clear_airflow_reduce_recirculation() {
        let empty = vec![RackSlot::Empty; 4];
        let blanked = vec![RackSlot::BlankingPanel; 4];
        let open_temp = rack_intake_temperature(20.0, 40.0, &empty, 0.0);
        assert!(open_temp > rack_intake_temperature(20.0, 40.0, &blanked, 0.0));
        assert!(rack_intake_temperature(20.0, 40.0, &empty, 0.8) > open_temp);
    }

    #[test]
    fn office_and_loading_dock_are_isolated_from_hall_and_pue() {
        use crate::sim::{
            DeviceId, NetworkSwitch, RoomKind, SwitchId, SwitchTier, Tile, WorldState, ZoneId,
            ZoneInfo,
        };
        let mut baseline = WorldState::demo();
        let zones = [
            ZoneInfo {
                id: ZoneId(1),
                name: "Kontor".into(),
                kind: RoomKind::Office,
                ambient_temp_c: 21.0,
            },
            ZoneInfo {
                id: ZoneId(2),
                name: "Lastkaj".into(),
                kind: RoomKind::LoadingDock,
                ambient_temp_c: 19.0,
            },
        ];
        baseline.floor.zone_defs.extend(zones);
        for (x, y, id) in [
            (3, 7, ZoneId(1)),
            (4, 7, ZoneId(1)),
            (6, 7, ZoneId(2)),
            (7, 7, ZoneId(2)),
        ] {
            baseline.floor.zones[y * usize::from(baseline.floor.width) + x] = id;
        }
        let mut isolated = baseline.clone();
        for (index, x) in [(0, 3), (1, 6)] {
            let rack_id = RackId(10 + index);
            let switch_id = SwitchId(20 + index);
            let mut rack = baseline.racks[0].clone();
            rack.id = rack_id;
            rack.label = format!("EXT-{index}");
            rack.slots.fill(RackSlot::Empty);
            rack.mount(DeviceId::Switch(switch_id), 1, 1).unwrap();
            isolated.racks.push(rack);
            isolated.switches.push(NetworkSwitch::demo(
                switch_id,
                SwitchTier::LeafToR,
                format!("EXT-SW-{index}"),
                0,
            ));
            isolated.floor.set_tile(x, 7, Tile::Rack(rack_id)).unwrap();
            let cooling_id = CoolingId(20 + index);
            isolated
                .cooling_units
                .push(CoolingUnit::demo(cooling_id, CoolingType::CracCompressor));
            isolated
                .floor
                .set_tile(x + 1, 7, Tile::CracUnit(cooling_id))
                .unwrap();
        }
        isolated.cooling_units.push(CoolingUnit::demo(
            CoolingId(30),
            CoolingType::RearDoorHx {
                rack_id: RackId(10),
            },
        ));
        for _ in 0..10 {
            baseline.tick();
            isolated.tick();
        }
        assert_eq!(isolated.racks[3].intake_temp_c, 21.0);
        assert_eq!(isolated.racks[4].intake_temp_c, 19.0);
        assert!(isolated.racks[3].pdu_a.load_w > 0.0 && isolated.racks[4].pdu_a.load_w > 0.0);
        assert_eq!(isolated.thermal.room_temp_c, baseline.thermal.room_temp_c);
        assert_eq!(isolated.thermal.it_power_kw, baseline.thermal.it_power_kw);
        assert_eq!(
            isolated.thermal.cooling_power_kw,
            baseline.thermal.cooling_power_kw
        );
        assert_eq!(isolated.thermal.pue(), baseline.thermal.pue());
        assert!(isolated.last_power_cost_per_tick > baseline.last_power_cost_per_tick);
        for unit in &isolated.cooling_units[2..] {
            assert_eq!(unit.cooling_capacity_kw, 0.0);
            assert_eq!(unit.power_draw_kw, 0.0);
        }
    }

    #[test]
    fn dirty_filter_reduces_cooling_and_maintenance_restores_it() {
        let mut unit = CoolingUnit::demo(CoolingId(0), CoolingType::CracCompressor);
        unit.update(30.0);
        let clean = unit.cooling_capacity_kw;
        unit.filter_clog_pct = 80.0;
        unit.update(30.0);
        assert!(unit.cooling_capacity_kw < clean);
        unit.filter_clog_pct = 0.0;
        unit.update(30.0);
        assert!((unit.cooling_capacity_kw - clean).abs() < 0.0001);
        assert!(unit.filter_clog_pct > 0.0);
    }

    #[test]
    fn controls_change_cooling_and_power_and_pue_handles_zero_it() {
        let mut unit = CoolingUnit::demo(CoolingId(0), CoolingType::CracCompressor);
        unit.update(27.0);
        let (cooling, power) = (unit.cooling_capacity_kw, unit.power_draw_kw);
        unit.target_supply_temp_c = 16.0;
        unit.update(27.0);
        assert!(unit.cooling_capacity_kw > cooling && unit.power_draw_kw > power);
        let (cooling, power) = (unit.cooling_capacity_kw, unit.power_draw_kw);
        unit.fan_speed_pct = 100.0;
        unit.update(27.0);
        assert!(unit.cooling_capacity_kw > cooling && unit.power_draw_kw > power);
        let mut grid = ThermalGrid::default();
        assert_eq!(grid.pue(), None);
        grid.it_power_kw = 1.0;
        grid.cooling_power_kw = power;
        let baseline = grid.pue().unwrap();
        grid.cooling_power_kw = unit.power_draw_kw;
        assert!(grid.pue().unwrap() > baseline);
        unit.fan_speed_pct = 0.0;
        unit.update(27.0);
        assert_eq!(unit.cooling_capacity_kw, 0.0);
        assert_eq!(unit.power_draw_kw, 0.0);
    }

    #[test]
    fn world_tick_couples_room_rack_and_cooling_power() {
        let mut cooled = crate::sim::WorldState::demo();
        let mut uncooled = cooled.clone();
        for unit in &mut uncooled.cooling_units {
            unit.fan_speed_pct = 0.0;
        }
        for _ in 0..600 {
            cooled.tick();
            uncooled.tick();
        }
        assert!(uncooled.thermal.room_temp_c > cooled.thermal.room_temp_c);
        assert!(uncooled.racks[0].intake_temp_c > cooled.racks[0].intake_temp_c);
        assert!(cooled.thermal.cooling_power_kw > 0.0);
        assert_eq!(uncooled.thermal.cooling_power_kw, 0.0);
        let pue = cooled.thermal.pue().unwrap();
        assert!(
            (pue - (cooled.thermal.it_power_kw + cooled.thermal.cooling_power_kw)
                / cooled.thermal.it_power_kw)
                .abs()
                < 0.0001
        );
        for node in &mut cooled.nodes {
            node.power_state = crate::sim::PowerState::Off;
        }
        for rack in &mut cooled.racks {
            rack.pdu_a.active = false;
            rack.pdu_b.active = false;
        }
        cooled.tick();
        assert_eq!(cooled.thermal.it_power_kw, 0.0);
        assert!(cooled.thermal.cooling_power_kw > 0.0);
        assert_eq!(cooled.thermal.pue(), None);
    }

    #[test]
    fn world_tick_reflects_blanking_and_blockage() {
        let mut open = crate::sim::WorldState::demo();
        let mut blanked = open.clone();
        for slot in &mut blanked.racks[0].slots {
            if matches!(slot, RackSlot::Empty) {
                *slot = RackSlot::BlankingPanel;
            }
        }
        let mut blocked = open.clone();
        blocked.racks[0].base_airflow_blockage = 0.9;
        for _ in 0..10 {
            open.tick();
            blanked.tick();
            blocked.tick();
        }
        assert!(open.racks[0].intake_temp_c > blanked.racks[0].intake_temp_c);
        assert!(blocked.racks[0].intake_temp_c > open.racks[0].intake_temp_c);
        assert!(blocked.racks[0].exhaust_temp_c > open.racks[0].exhaust_temp_c);
    }

    #[test]
    fn rear_door_cools_its_rack_and_reports_missing_rack() {
        let mut baseline = crate::sim::WorldState::demo();
        baseline.cooling_units.clear();
        let mut cooled = baseline.clone();
        cooled.cooling_units.push(CoolingUnit::demo(
            CoolingId(2),
            CoolingType::RearDoorHx { rack_id: RackId(0) },
        ));
        baseline.tick();
        cooled.tick();
        assert!(cooled.racks[0].exhaust_temp_c < baseline.racks[0].exhaust_temp_c);
        assert_eq!(
            cooled.racks[1].exhaust_temp_c,
            baseline.racks[1].exhaust_temp_c
        );
        assert!(cooled.cooling_units[0].cooling_capacity_kw > 0.0);
        assert_eq!(cooled.thermal.cold_aisle_temp_c, cooled.thermal.room_temp_c);
        assert!(cooled.thermal.pue().unwrap() > 1.0);

        cooled.cooling_units[0].unit_type = CoolingType::RearDoorHx {
            rack_id: RackId(99),
        };
        cooled.tick();
        assert_eq!(cooled.cooling_units[0].cooling_capacity_kw, 0.0);
        assert_eq!(cooled.cooling_units[0].power_draw_kw, 0.0);
        assert!(cooled.cooling_units[0].fault.is_some());
    }

    #[test]
    fn multiple_rear_doors_cannot_remove_more_than_rack_heat() {
        let mut world = crate::sim::WorldState::demo();
        world.cooling_units = (0..2)
            .map(|id| {
                CoolingUnit::demo(
                    CoolingId(id),
                    CoolingType::RearDoorHx { rack_id: RackId(0) },
                )
            })
            .collect();
        world.tick();
        let heat_kw = (world.racks[0].pdu_a.load_w + world.racks[0].pdu_b.load_w) / 1000.0;
        let removed_kw: f32 = world
            .cooling_units
            .iter()
            .map(|unit| unit.cooling_capacity_kw)
            .sum();
        assert!(removed_kw <= heat_kw + 0.0001);
        assert!(world.racks[0].exhaust_temp_c >= world.racks[0].intake_temp_c);
    }
}
