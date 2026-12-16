use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{
    CableType, PortId, RackId, RackSlot, WorldState,
    network::{NetworkSwitch, SwitchTier, Transceiver},
    world::{FanModule, PowerState, RamModule, ServerNode, ServerRole, StorageDrive, SwitchId},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemCategory {
    ToolsAndSafety,
    RackHardware,
    ServerComponents,
    OpticsAndCables,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InventoryItemKind {
    EsdWristStrap,
    OpticalPowerMeter,
    OneClickCleaner,
    LooseSwitch,
    LooseServer,
    RackCabinet,
    Ram,
    Drive,
    Fan,
    BlankingPanel,
    Transceiver,
    Cable(CableType),
}

#[derive(Debug, Clone)]
pub struct InventoryEntry {
    pub category: ItemCategory,
    pub kind: InventoryItemKind,
    pub name: String,
    pub details: String,
    pub count: u64,
}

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
    #[serde(default)]
    pub loose_switches: Vec<NetworkSwitch>,
    #[serde(default)]
    pub loose_servers: Vec<ServerNode>,
    #[serde(default)]
    pub racks_in_inventory: u32,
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
        for _ in 0..2 {
            spare_parts.push(SparePart::Ram(RamModule { capacity_gb: 32 }));
        }
        for _ in 0..3 {
            spare_parts.push(SparePart::Transceiver(Transceiver {
                model: "25G-SR".into(),
                media_support: super::network::FiberMode::MultiMode,
                wavelength_nm: 850,
                tx_power_dbm: -1.5,
                speed_gbps: 25,
            }));
        }
        let mut server = ServerNode::demo(4, ServerRole::Compute, PowerState::Off, 22.0);
        server.hostname = "NODE-05-APP".into();
        server.u_height = 1;
        Self {
            esd_wrist_strap_equipped: false,
            one_click_cleaners: 5,
            optical_power_meter: true,
            spare_parts,
            loose_switches: vec![NetworkSwitch::demo(
                SwitchId(6),
                SwitchTier::LeafToR,
                "LEAF-SW-04".into(),
                4,
            )],
            loose_servers: vec![server],
            racks_in_inventory: 3,
        }
    }

    pub fn count(&self, predicate: impl Fn(&SparePart) -> bool) -> usize {
        self.spare_parts
            .iter()
            .filter(|part| predicate(part))
            .count()
    }

    pub fn toggle_esd(&mut self) {
        self.esd_wrist_strap_equipped = !self.esd_wrist_strap_equipped;
    }

    pub fn count_blanking_panels(&self) -> usize {
        self.count(|part| matches!(part, SparePart::BlankingPanel))
    }

    pub fn count_cables(&self, cable_type: CableType) -> usize {
        self.count(
            |part| matches!(part, SparePart::Cable { cable_type: kind, .. } if *kind == cable_type),
        )
    }

    pub fn count_transceivers(&self, model: &str) -> usize {
        self.count(|part| matches!(part, SparePart::Transceiver(optic) if optic.model == model))
    }

    pub fn loose_device_for_entry(&self, entry: &InventoryEntry) -> Option<super::DeviceId> {
        match entry.kind {
            InventoryItemKind::LooseServer => self
                .loose_servers
                .iter()
                .find(|node| entry.name == format!("[{}U SRV] {}", node.u_height, node.hostname))
                .map(|node| super::DeviceId::Server(node.id)),
            InventoryItemKind::LooseSwitch => self
                .loose_switches
                .iter()
                .find(|switch| entry.name == format!("[1U SW] {}", switch.hostname))
                .map(|switch| super::DeviceId::Switch(switch.id)),
            _ => None,
        }
    }

    pub fn grouped_items(&self) -> Vec<(ItemCategory, Vec<InventoryEntry>)> {
        use ItemCategory::*;
        let mut groups = vec![
            (ToolsAndSafety, Vec::new()),
            (RackHardware, Vec::new()),
            (ServerComponents, Vec::new()),
            (OpticsAndCables, Vec::new()),
        ];
        let mut add = |category, kind, name: String, details: String, count| {
            let entries = &mut groups
                .iter_mut()
                .find(|(kind, _)| *kind == category)
                .expect("known category")
                .1;
            if let Some(entry) = entries.iter_mut().find(|entry: &&mut InventoryEntry| {
                entry.kind == kind && entry.name == name && entry.details == details
            }) {
                entry.count += count;
            } else {
                entries.push(InventoryEntry {
                    category,
                    kind,
                    name,
                    details,
                    count,
                });
            }
        };
        add(
            ToolsAndSafety,
            InventoryItemKind::EsdWristStrap,
            "[TOOL] ESD-armband".into(),
            format!(
                "Skyddar vid arbete med komponenter.\nStatus: {}",
                if self.esd_wrist_strap_equipped {
                    "PÅ"
                } else {
                    "AV"
                }
            ),
            1,
        );
        if self.optical_power_meter {
            add(
                ToolsAndSafety,
                InventoryItemKind::OpticalPowerMeter,
                "[TOOL] Optisk effektmätare".into(),
                "Mäter optisk effekt och dämpning.".into(),
                1,
            );
        }
        add(
            ToolsAndSafety,
            InventoryItemKind::OneClickCleaner,
            "[TOOL] One-Click Cleaner".into(),
            "Engångsrengörare för fiberkontakter.".into(),
            u64::from(self.one_click_cleaners),
        );
        for switch in &self.loose_switches {
            let mut ports = Vec::new();
            for form in [
                super::PortFormFactor::Rj45,
                super::PortFormFactor::Sfp28,
                super::PortFormFactor::Qsfp28,
                super::PortFormFactor::QsfpDd,
            ] {
                let count = switch
                    .ports
                    .iter()
                    .filter(|port| port.form_factor == form)
                    .count();
                if count > 0 {
                    ports.push(format!("{count}× {form}"));
                }
            }
            add(
                RackHardware,
                InventoryItemKind::LooseSwitch,
                format!("[1U SW] {}", switch.hostname),
                format!(
                    "Modell: ej angiven\nRoll: {:?}\nPortar: {}\nEffekt: {:.0} W\nHöjd: 1U",
                    switch.tier,
                    ports.join(", "),
                    switch.power_draw_watts
                ),
                1,
            );
        }
        for node in &self.loose_servers {
            let ram: u32 = node
                .dimm_slots
                .iter()
                .flatten()
                .map(|ram| ram.capacity_gb)
                .sum();
            let storage: u32 = node
                .storage_bays
                .iter()
                .flatten()
                .map(|drive| drive.capacity_gb)
                .sum();
            add(
                RackHardware,
                InventoryItemKind::LooseServer,
                format!("[{}U SRV] {}", node.u_height, node.hostname),
                format!(
                    "Roll: {}\nHöjd: {}U\nCPU: modell ej angiven\nRAM: {ram} GB\nDisk: {storage} GB",
                    node.role, node.u_height
                ),
                1,
            );
        }
        add(
            RackHardware,
            InventoryItemKind::RackCabinet,
            "[42U] Rackskåp".into(),
            "Tomt 42U-rack med dubbla PDU:er.\nPlaceras på valfri tom golvruta med [P] i golvläget.".into(),
            u64::from(self.racks_in_inventory),
        );
        for part in &self.spare_parts {
            let (category, kind, name, details) = match part {
                SparePart::Ram(ram) => (
                    ServerComponents,
                    InventoryItemKind::Ram,
                    format!("[RAM] {} GB", ram.capacity_gb),
                    "RAM-modul för server.\nKräver avstängd server och ESD-armband.".into(),
                ),
                SparePart::Drive(drive) => (
                    ServerComponents,
                    InventoryItemKind::Drive,
                    format!("[DISK] {} GB", drive.capacity_gb),
                    format!("Modell: ej angiven\nHälsa: {}%", drive.health_percent),
                ),
                SparePart::Fan(fan) => (
                    ServerComponents,
                    InventoryItemKind::Fan,
                    "[FAN] Fläktmodul".into(),
                    format!(
                        "Hälsa: {:.0}%\nVarvtal: {} RPM",
                        fan.health * 100.0,
                        fan.rpm
                    ),
                ),
                SparePart::BlankingPanel => (
                    RackHardware,
                    InventoryItemKind::BlankingPanel,
                    "[1U] Blanking panel".into(),
                    format!(
                        "Täcker en tom U-plats och förbättrar luftflödet.\nTotalt: {}",
                        self.count_blanking_panels()
                    ),
                ),
                SparePart::Transceiver(optic) => (
                    OpticsAndCables,
                    InventoryItemKind::Transceiver,
                    format!("[OPT] {}", optic.model),
                    format!(
                        "Media: {:?}\nVåglängd: {} nm\nHastighet: {} Gb/s\nSändare: {} dBm\nKompatibilitet: SFP28\nTotalt av modellen: {}",
                        optic.media_support,
                        optic.wavelength_nm,
                        optic.speed_gbps,
                        optic.tx_power_dbm,
                        self.count_transceivers(&optic.model)
                    ),
                ),
                SparePart::Cable {
                    cable_type,
                    contamination,
                } => (
                    OpticsAndCables,
                    InventoryItemKind::Cable(*cable_type),
                    format!("[CBL] {cable_type}"),
                    format!(
                        "Kontakt: {:?}\nMaxlängd: {} m\nPortar: {}\n{}\nSmuts: {:.1}%\nTotalt av typen: {}",
                        cable_type.connector(),
                        cable_type.max_length(),
                        [
                            super::PortFormFactor::Rj45,
                            super::PortFormFactor::Sfp28,
                            super::PortFormFactor::Qsfp28,
                            super::PortFormFactor::QsfpDd
                        ]
                        .iter()
                        .filter(|form| cable_type.connector().fits(**form))
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                        .join(", "),
                        if *cable_type == CableType::DacTwinax {
                            "Endast samma rack"
                        } else if cable_type.is_fiber() {
                            "Kräver matchande optik"
                        } else {
                            "Koppar"
                        },
                        contamination * 100.0,
                        self.count_cables(*cable_type)
                    ),
                ),
            };
            add(category, kind, name, details, 1);
        }
        groups
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepairAction {
    Ram(usize),
    Drive(usize),
    Fan(usize),
    BlankingPanel(usize),
    Device(usize),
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
            actions.extend(rack.slots.iter().enumerate().filter_map(|(index, slot)| {
                matches!(
                    slot,
                    RackSlot::Occupied {
                        is_bottom_u: true,
                        ..
                    }
                )
                .then_some(RepairAction::Device(index))
            }));
        }
        actions
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{CableError, LinkState, PortKind, world::NodeId};

    #[test]
    fn inventory_groups_live_spares_and_keeps_distinct_cables() {
        let mut world = WorldState::demo();
        let gear = &mut world.player_gear;
        assert_eq!(gear.count_blanking_panels(), 4);
        assert_eq!(gear.count_transceivers("25G-SR"), 4);
        let groups = gear.grouped_items();
        assert_eq!(groups[1].0, ItemCategory::RackHardware);
        assert!(
            groups[1]
                .1
                .iter()
                .any(|entry| entry.name.contains("NODE-05-APP"))
        );
        assert!(
            groups[1]
                .1
                .iter()
                .any(|entry| entry.name.contains("LEAF-SW-04"))
        );
        assert!(
            groups[2]
                .1
                .iter()
                .any(|entry| entry.name.contains("32 GB") && entry.count == 2)
        );
        gear.spare_parts.push(SparePart::Cable {
            cable_type: CableType::MmfOm4,
            contamination: 0.5,
        });
        assert_eq!(gear.count_cables(CableType::MmfOm4), 2);
        let optics = &gear.grouped_items()[3].1;
        assert_eq!(
            optics
                .iter()
                .filter(|entry| entry.name.contains("MMF OM4"))
                .count(),
            2
        );
        world
            .repair(RackId(0), 0, RepairAction::BlankingPanel(1))
            .unwrap();
        assert_eq!(world.player_gear.count_blanking_panels(), 3);
        assert!(
            world.player_gear.grouped_items()[1]
                .1
                .iter()
                .any(|entry| entry.name.contains("Blanking") && entry.count == 3)
        );
    }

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
        world
            .player_gear
            .spare_parts
            .retain(|part| !matches!(part, SparePart::Transceiver(_)));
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
        if matches!(action, RepairAction::Device(_)) {
            return Err(RepairError::InvalidSlot);
        }
        if let RepairAction::BlankingPanel(index) = action {
            let fixed_ambient = self
                .rack_position(rack_id)
                .and_then(|(x, y)| self.floor.zone_at(x, y))
                .filter(|zone| zone.kind != super::RoomKind::ServerHall)
                .map(|zone| zone.ambient_temp_c);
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
            rack.intake_temp_c = fixed_ambient.unwrap_or_else(|| {
                super::thermal::rack_intake_temperature(
                    self.thermal.cold_aisle_temp_c,
                    rack.exhaust_temp_c,
                    &rack.slots,
                    rack.airflow_blockage,
                )
            });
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
            RepairAction::BlankingPanel(_) | RepairAction::Device(_) => unreachable!(),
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
