use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{
    CableType, PortId, RackId, RackSlot, WorldState,
    network::Transceiver,
    world::{FanModule, PowerState, RamModule, StorageDrive},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SparePart {
    Ram(RamModule),
    Drive(StorageDrive),
    Fan(FanModule),
    Transceiver(Transceiver),
    BlankingPanel,
    Cable {
        cable_type: CableType,
        contamination: f32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerGear {
    pub esd_wrist_strap_equipped: bool,
    pub one_click_cleaners: u32,
    pub optical_power_meter: bool,
    pub spare_parts: Vec<SparePart>,
}

impl PlayerGear {
    pub fn demo() -> Self {
        let mut spare_parts = Vec::new();
        for _ in 0..4 {
            spare_parts.push(SparePart::Ram(RamModule { capacity_gb: 16 }));
            spare_parts.push(SparePart::Fan(FanModule {
                rpm: 0,
                health: 1.0,
            }));
            spare_parts.push(SparePart::BlankingPanel);
        }
        for _ in 0..3 {
            spare_parts.push(SparePart::Drive(StorageDrive {
                capacity_gb: 1000,
                health_percent: 100,
            }));
        }
        for cable in [
            CableType::Cat6A,
            CableType::DacTwinax,
            CableType::MmfOm4,
            CableType::SmfOs2,
            CableType::MpoTrunk,
        ] {
            spare_parts.push(SparePart::Cable {
                cable_type: cable,
                contamination: 0.0,
            });
        }
        spare_parts.push(SparePart::Transceiver(Transceiver {
            model: "25G-SR".into(),
            media_support: super::network::FiberMode::MultiMode,
            wavelength_nm: 850,
            tx_power_dbm: -1.5,
            speed_gbps: 25,
        }));
        Self {
            esd_wrist_strap_equipped: false,
            one_click_cleaners: 5,
            optical_power_meter: true,
            spare_parts,
        }
    }

    pub fn count(&self, predicate: impl Fn(&SparePart) -> bool) -> usize {
        self.spare_parts
            .iter()
            .filter(|part| predicate(part))
            .count()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepairAction {
    Ram(usize),
    Drive(usize),
    Fan(usize),
    BlankingPanel(usize),
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RepairError {
    #[error("racket eller servern finns inte")]
    MissingDevice,
    #[error("platsen finns inte eller är inte tom")]
    InvalidSlot,
    #[error("rätt reservdel saknas")]
    NoSpare,
    #[error("RAM skadat: servern måste vara avstängd och ESD-armbandet på")]
    DamagedRam,
    #[error("stäng av servern helt innan RAM byts")]
    ServerNotOff,
    #[error("porten stöder inte denna transceiver")]
    IncompatibleTransceiver,
}

impl WorldState {
    pub fn repair_options(&self, rack_id: RackId, selected: usize) -> Vec<RepairAction> {
        let mut actions = Vec::new();
        if let Some(node) = self.rack_nodes(rack_id).get(selected) {
            actions.extend((0..node.dimm_slots.len()).map(RepairAction::Ram));
            actions.extend((0..node.storage_bays.len()).map(RepairAction::Drive));
            actions.extend((0..node.fans.len()).map(RepairAction::Fan));
        }
        if let Some(rack) = self.racks.iter().find(|rack| rack.id == rack_id) {
            actions.extend(rack.slots.iter().enumerate().filter_map(|(index, slot)| {
                matches!(slot, RackSlot::Empty).then_some(RepairAction::BlankingPanel(index))
            }));
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{CableError, LinkState, PortKind, world::NodeId};

    fn nic(id: usize) -> PortId {
        PortId {
            owner: super::super::DeviceId::Server(NodeId(id)),
            kind: PortKind::Nic(0),
        }
    }

    #[test]
    fn unsafe_ram_damages_module_without_consuming_spare_and_safe_repair_restores_it() {
        let mut world = WorldState::demo();
        world.toggle_server_power(RackId(0), 0);
        let before = world
            .player_gear
            .count(|part| matches!(part, SparePart::Ram(_)));
        assert_eq!(
            world.repair(RackId(0), 0, RepairAction::Ram(0)),
            Err(RepairError::DamagedRam)
        );
        assert_eq!(world.nodes[0].power_state, PowerState::Fault);
        assert!(world.nodes[0].dimm_slots[0].is_none());
        assert_eq!(
            world
                .player_gear
                .count(|part| matches!(part, SparePart::Ram(_))),
            before
        );
        world.toggle_server_power(RackId(0), 0);
        world.toggle_server_power(RackId(0), 0);
        assert_eq!(world.nodes[0].power_state, PowerState::Off);
        world.player_gear.esd_wrist_strap_equipped = true;
        world.repair(RackId(0), 0, RepairAction::Ram(0)).unwrap();
        assert_eq!(world.ram_channels(RackId(0), 0), Some((32, 32)));
        assert_eq!(
            world
                .player_gear
                .count(|part| matches!(part, SparePart::Ram(_))),
            before - 1
        );
        world.toggle_server_power(RackId(0), 0);
        assert!(matches!(
            world.nodes[0].power_state,
            PowerState::BootingPost(_)
        ));
    }

    #[test]
    fn powered_ram_with_esd_is_also_damaged_and_hot_swap_works() {
        let mut world = WorldState::demo();
        world.player_gear.esd_wrist_strap_equipped = true;
        world.nodes[0].fans[0].health = 0.1;
        world.repair(RackId(0), 0, RepairAction::Fan(0)).unwrap();
        world.repair(RackId(0), 0, RepairAction::Drive(1)).unwrap();
        assert_eq!(world.nodes[0].power_state, PowerState::Running);
        assert_eq!(world.nodes[0].fans[0].health, 1.0);
        assert!(world.nodes[0].storage_bays[1].is_some());
        assert_eq!(
            world.repair(RackId(0), 0, RepairAction::Ram(0)),
            Err(RepairError::DamagedRam)
        );
        assert_eq!(world.nodes[0].power_state, PowerState::Fault);
    }

    #[test]
    fn panel_and_spares_are_validated_before_changes() {
        let mut world = WorldState::demo();
        world.racks[0].exhaust_temp_c = 50.0;
        world.tick();
        let before = world.racks[0].intake_temp_c;
        let index = 1;
        world
            .repair(RackId(0), 0, RepairAction::BlankingPanel(index))
            .unwrap();
        assert!(matches!(
            world.racks[0].slots[index],
            RackSlot::BlankingPanel
        ));
        assert!(world.racks[0].intake_temp_c < before);
        let remaining = world
            .player_gear
            .count(|part| matches!(part, SparePart::BlankingPanel));
        assert_eq!(
            world.repair(RackId(0), 0, RepairAction::BlankingPanel(index)),
            Err(RepairError::InvalidSlot)
        );
        assert_eq!(
            world
                .player_gear
                .count(|part| matches!(part, SparePart::BlankingPanel)),
            remaining
        );
        world
            .player_gear
            .spare_parts
            .retain(|part| !matches!(part, SparePart::Fan(_)));
        let health = world.nodes[0].fans[0].health;
        assert_eq!(
            world.repair(RackId(0), 0, RepairAction::Fan(0)),
            Err(RepairError::NoSpare)
        );
        assert_eq!(world.nodes[0].fans[0].health, health);
    }

    #[test]
    fn dirty_fiber_reuse_meter_and_cleaner_are_consistent() {
        let mut world = WorldState::demo();
        let (a, b) = (nic(0), nic(1));
        let (rx, loss) = world.measure_optical_power(a).unwrap();
        assert!((rx - (-1.5 - loss)).abs() < 0.0001);
        assert!(loss > 3.5);
        world.player_gear.spare_parts.retain(|part| {
            !matches!(
                part,
                SparePart::Cable {
                    cable_type: CableType::MmfOm4,
                    ..
                }
            )
        });
        world.disconnect_port(a).unwrap();
        world
            .connect_with_spare(a, b, CableType::MmfOm4, true)
            .unwrap();
        assert_eq!(world.port(a).unwrap().link_state, LinkState::DownDirtyFiber);
        world.player_gear.one_click_cleaners = 1;
        world.clean_fiber(a).unwrap();
        assert_eq!(world.player_gear.one_click_cleaners, 0);
        assert_eq!(
            world.port(a).unwrap().link_state,
            LinkState::Up { speed_gbps: 25 }
        );
        assert_eq!(world.clean_fiber(a), Err(CableError::NoCleaner));
        world.player_gear.optical_power_meter = false;
        assert_eq!(
            world.measure_optical_power(a),
            Err(CableError::NoOpticalMeter)
        );
    }

    #[test]
    fn transceiver_replacement_and_missing_cable_spare_are_checked() {
        let mut world = WorldState::demo();
        let a = nic(0);
        world.clean_fiber(a).unwrap();
        world.nodes[0].nics[0].transceiver = None;
        world.update_network();
        assert!(matches!(
            world.port(a).unwrap().link_state,
            LinkState::DownMismatch(_)
        ));
        world.replace_transceiver(a).unwrap();
        assert_eq!(
            world.port(a).unwrap().link_state,
            LinkState::Up { speed_gbps: 25 }
        );
        assert_eq!(world.replace_transceiver(a), Err(RepairError::NoSpare));
        world.disconnect_port(a).unwrap();
        world.player_gear.spare_parts.retain(|part| {
            !matches!(
                part,
                SparePart::Cable {
                    cable_type: CableType::MmfOm4,
                    ..
                }
            )
        });
        let count = world.cables.len();
        assert_eq!(
            world.connect_with_spare(a, nic(1), CableType::MmfOm4, true),
            Err(CableError::NoSpareCable)
        );
        assert_eq!(world.cables.len(), count);
        assert!(world.port(a).unwrap().connected_cable.is_none());
    }
}

impl WorldState {
    pub fn ram_channels(&self, rack_id: RackId, selected: usize) -> Option<(u64, u64)> {
        let nodes = self.rack_nodes(rack_id);
        let node = nodes.get(selected)?;
        let mut channels = (0, 0);
        for (index, module) in node.dimm_slots.iter().enumerate() {
            if let Some(module) = module {
                if index % 2 == 0 {
                    channels.0 += u64::from(module.capacity_gb);
                } else {
                    channels.1 += u64::from(module.capacity_gb);
                }
            }
        }
        Some(channels)
    }

    pub fn repair(
        &mut self,
        rack_id: RackId,
        selected: usize,
        action: RepairAction,
    ) -> Result<(), RepairError> {
        if let RepairAction::BlankingPanel(index) = action {
            let rack = self
                .racks
                .iter_mut()
                .find(|rack| rack.id == rack_id)
                .ok_or(RepairError::MissingDevice)?;
            let slot = rack.slots.get_mut(index).ok_or(RepairError::InvalidSlot)?;
            if !matches!(slot, RackSlot::Empty) {
                return Err(RepairError::InvalidSlot);
            }
            let spare = self
                .player_gear
                .spare_parts
                .iter()
                .position(|part| matches!(part, SparePart::BlankingPanel))
                .ok_or(RepairError::NoSpare)?;
            self.player_gear.spare_parts.remove(spare);
            *slot = RackSlot::BlankingPanel;
            rack.intake_temp_c = super::thermal::rack_intake_temperature(
                self.thermal.cold_aisle_temp_c,
                rack.exhaust_temp_c,
                &rack.slots,
                rack.airflow_blockage,
            );
            return Ok(());
        }
        let id = self
            .rack_nodes(rack_id)
            .get(selected)
            .map(|node| node.id)
            .ok_or(RepairError::MissingDevice)?;
        let node_index = self
            .nodes
            .iter()
            .position(|node| node.id == id)
            .ok_or(RepairError::MissingDevice)?;
        let node = &self.nodes[node_index];
        let valid = match action {
            RepairAction::Ram(index) => index < node.dimm_slots.len(),
            RepairAction::Drive(index) => index < node.storage_bays.len(),
            RepairAction::Fan(index) => index < node.fans.len(),
            RepairAction::BlankingPanel(_) => unreachable!(),
        };
        if !valid {
            return Err(RepairError::InvalidSlot);
        }
        let spare = self
            .player_gear
            .spare_parts
            .iter()
            .position(|part| {
                matches!(
                    (action, part),
                    (RepairAction::Ram(_), SparePart::Ram(_))
                        | (RepairAction::Drive(_), SparePart::Drive(_))
                        | (RepairAction::Fan(_), SparePart::Fan(_))
                )
            })
            .ok_or(RepairError::NoSpare)?;
        if let RepairAction::Ram(index) = action {
            let state = self.nodes[node_index].power_state;
            if !self.player_gear.esd_wrist_strap_equipped || state.is_powered() {
                let node = &mut self.nodes[node_index];
                node.dimm_slots[index] = None;
                node.power_state = PowerState::Fault;
                node.power_w = 0.0;
                node.cpu_load = 0.0;
                node.throttled = false;
                for fan in &mut node.fans {
                    fan.rpm = 0;
                }
                node.log(self.tick, "CRITICAL: DIMM damaged by unsafe maintenance");
                self.update_network();
                return Err(RepairError::DamagedRam);
            }
            if state != PowerState::Off {
                return Err(RepairError::ServerNotOff);
            }
        }
        let part = self.player_gear.spare_parts.remove(spare);
        let node = &mut self.nodes[node_index];
        match (action, part) {
            (RepairAction::Ram(index), SparePart::Ram(module)) => {
                node.dimm_slots[index] = Some(module);
                node.log(self.tick, "INFO: RAM replaced");
            }
            (RepairAction::Drive(index), SparePart::Drive(drive)) => {
                node.storage_bays[index] = Some(drive);
                node.log(self.tick, "INFO: drive replaced");
            }
            (RepairAction::Fan(index), SparePart::Fan(fan)) => {
                node.fans[index] = fan;
                node.log(self.tick, "INFO: fan replaced");
            }
            _ => unreachable!("spare type validated before removal"),
        }
        if matches!(action, RepairAction::Ram(_)) {
            if let Some((a, b)) = self.ram_channels(rack_id, selected) {
                if a != b {
                    self.nodes[node_index]
                        .log(self.tick, "WARN: RAM channel capacity is unbalanced");
                }
            }
        }
        Ok(())
    }

    pub fn replace_transceiver(&mut self, id: PortId) -> Result<(), RepairError> {
        let port = self.port(id).ok_or(RepairError::MissingDevice)?;
        if port.form_factor != super::PortFormFactor::Sfp28 {
            return Err(RepairError::IncompatibleTransceiver);
        }
        if port
            .connected_cable
            .and_then(|id| self.cables.iter().find(|cable| cable.id == id))
            .is_some_and(|cable| cable.cable_type == CableType::DacTwinax)
        {
            return Err(RepairError::IncompatibleTransceiver);
        }
        let index = self
            .player_gear
            .spare_parts
            .iter()
            .position(|part| matches!(part, SparePart::Transceiver(_)))
            .ok_or(RepairError::NoSpare)?;
        let SparePart::Transceiver(optic) = self.player_gear.spare_parts.remove(index) else {
            unreachable!()
        };
        self.port_mut(id).expect("port validated").transceiver = Some(optic);
        self.update_network();
        Ok(())
    }

    pub fn connect_with_spare(
        &mut self,
        a: PortId,
        b: PortId,
        cable: CableType,
        neat: bool,
    ) -> Result<(), super::CableError> {
        let spare = self
            .player_gear
            .spare_parts
            .iter()
            .position(
                |part| matches!(part, SparePart::Cable { cable_type, .. } if *cable_type == cable),
            )
            .ok_or(super::CableError::NoSpareCable)?;
        let SparePart::Cable { contamination, .. } = self.player_gear.spare_parts[spare] else {
            unreachable!()
        };
        if !contamination.is_finite() || !(0.0..=1.0).contains(&contamination) {
            return Err(super::CableError::InvalidContamination);
        }
        let id = self.connect_ports(a, b, cable, neat)?;
        self.cables
            .iter_mut()
            .find(|item| item.id == id)
            .expect("newly connected cable")
            .contamination = contamination;
        self.player_gear.spare_parts.remove(spare);
        self.update_network();
        Ok(())
    }
}
