use serde::{Deserialize, Serialize};

use super::{
    CableType, FiberMode, InventoryItemKind, NetworkSwitch, PortVlanMode, PowerState, ServerNode,
    ServerRole, SparePart, SwitchId, SwitchTier, Transceiver, WorldState,
    world::{FanModule, RamModule},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CatalogItemKind {
    EmptyRack42U,
    Server1U(ServerRole),
    Server2U(ServerRole),
    SwitchLeafToR,
    SwitchSpine,
    SwitchOob,
    Cable(CableType),
    Transceiver25GSr,
    Transceiver25GLr,
    RamModule32Gb,
    CoolingFan,
    BlankingPanel,
    OneClickCleaner,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcurementCategory {
    Rack,
    Servrar,
    Switchar,
    Kablar,
    Komponenter,
}

impl ProcurementCategory {
    pub const ALL: [Self; 5] = [
        Self::Rack,
        Self::Servrar,
        Self::Switchar,
        Self::Kablar,
        Self::Komponenter,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Rack => "Rack",
            Self::Servrar => "Servrar",
            Self::Switchar => "Switchar",
            Self::Kablar => "Kablar",
            Self::Komponenter => "Komponenter",
        }
    }
}

#[derive(Debug, Clone)]
pub struct CatalogEntry {
    pub id: &'static str,
    pub name: &'static str,
    pub category: ProcurementCategory,
    pub description: &'static str,
    pub item: CatalogItemKind,
    pub unit_price: f64,
    pub delivery_ticks: u32,
}

macro_rules! entry {
    ($id:literal, $name:literal, $cat:ident, $desc:literal, $item:expr, $price:literal, $ticks:literal) => {
        CatalogEntry {
            id: $id,
            name: $name,
            category: ProcurementCategory::$cat,
            description: $desc,
            item: $item,
            unit_price: $price,
            delivery_ticks: $ticks,
        }
    };
}

pub fn catalog() -> &'static [CatalogEntry] {
    use CatalogItemKind::*;
    const ITEMS: &[CatalogEntry] = &[
        entry!(
            "rack42",
            "Rackskåp 42U",
            Rack,
            "Tomt 42U-rack med dubbla PDU:er.",
            EmptyRack42U,
            1500.0,
            15
        ),
        entry!(
            "srv1-compute",
            "1U Compute",
            Servrar,
            "1U compute-server, 64 GB RAM.",
            Server1U(ServerRole::Compute),
            2800.0,
            12
        ),
        entry!(
            "srv1-db",
            "1U Databas",
            Servrar,
            "1U databasserver, 64 GB RAM.",
            Server1U(ServerRole::Database),
            3200.0,
            12
        ),
        entry!(
            "srv1-nas",
            "1U Lagring",
            Servrar,
            "1U lagringsserver, 64 GB RAM.",
            Server1U(ServerRole::StorageNas),
            3000.0,
            12
        ),
        entry!(
            "srv1-gpu",
            "1U GPU",
            Servrar,
            "1U GPU-server, 64 GB RAM.",
            Server1U(ServerRole::GpuAi),
            4500.0,
            15
        ),
        entry!(
            "srv2-compute",
            "2U Compute",
            Servrar,
            "2U compute-server, 64 GB RAM.",
            Server2U(ServerRole::Compute),
            3500.0,
            12
        ),
        entry!(
            "srv2-db",
            "2U Databas",
            Servrar,
            "2U databasserver, 64 GB RAM.",
            Server2U(ServerRole::Database),
            3900.0,
            12
        ),
        entry!(
            "srv2-nas",
            "2U Lagring",
            Servrar,
            "2U lagringsserver, 64 GB RAM.",
            Server2U(ServerRole::StorageNas),
            3700.0,
            12
        ),
        entry!(
            "srv2-gpu",
            "2U GPU",
            Servrar,
            "2U GPU-server, 64 GB RAM.",
            Server2U(ServerRole::GpuAi),
            5500.0,
            15
        ),
        entry!(
            "switch-leaf",
            "Leaf ToR-switch",
            Switchar,
            "4 SFP28-portar, VLAN 10 och 20.",
            SwitchLeafToR,
            1800.0,
            12
        ),
        entry!(
            "switch-spine",
            "Spine-switch",
            Switchar,
            "4 SFP28-portar för stamnätet.",
            SwitchSpine,
            2400.0,
            15
        ),
        entry!(
            "switch-oob",
            "OOB-switch",
            Switchar,
            "4 RJ45-portar för VLAN 99.",
            SwitchOob,
            1200.0,
            10
        ),
        entry!(
            "cat6a",
            "Cat6A",
            Kablar,
            "RJ45-kopparkabel, upp till 100 m.",
            Cable(CableType::Cat6A),
            80.0,
            8
        ),
        entry!(
            "dac",
            "DAC Twinax",
            Kablar,
            "SFP-koppar, endast inom samma rack.",
            Cable(CableType::DacTwinax),
            120.0,
            8
        ),
        entry!(
            "om4",
            "MMF OM4",
            Kablar,
            "Multimodefiber med LC-kontakter.",
            Cable(CableType::MmfOm4),
            160.0,
            8
        ),
        entry!(
            "os2",
            "SMF OS2",
            Kablar,
            "Singlemodefiber med LC-kontakter.",
            Cable(CableType::SmfOs2),
            220.0,
            10
        ),
        entry!(
            "mpo",
            "MPO trunk",
            Kablar,
            "MPO-fiber för QSFP-portar.",
            Cable(CableType::MpoTrunk),
            300.0,
            10
        ),
        entry!(
            "sr",
            "25G-SR transceiver",
            Komponenter,
            "SFP28 multimode, 850 nm.",
            Transceiver25GSr,
            450.0,
            10
        ),
        entry!(
            "lr",
            "25G-LR transceiver",
            Komponenter,
            "SFP28 singlemode, 1310 nm.",
            Transceiver25GLr,
            650.0,
            10
        ),
        entry!(
            "ram32",
            "32 GB RAM",
            Komponenter,
            "32 GB minnesmodul.",
            RamModule32Gb,
            350.0,
            10
        ),
        entry!(
            "fan",
            "Kylfläkt",
            Komponenter,
            "Reservfläkt med full hälsa.",
            CoolingFan,
            200.0,
            8
        ),
        entry!(
            "blank",
            "Blankningspanel",
            Komponenter,
            "1U-panel för bättre luftflöde.",
            BlankingPanel,
            90.0,
            8
        ),
        entry!(
            "cleaner",
            "One-Click Cleaner",
            Komponenter,
            "Engångsrengörare för fiber.",
            OneClickCleaner,
            60.0,
            8
        ),
    ];
    ITEMS
}

impl CatalogItemKind {
    pub fn entry(self) -> &'static CatalogEntry {
        catalog()
            .iter()
            .find(|entry| entry.item == self)
            .expect("all orderable items are in the catalog")
    }

    pub fn sprite(self) -> InventoryItemKind {
        match self {
            Self::EmptyRack42U => InventoryItemKind::RackCabinet,
            Self::Server1U(_) | Self::Server2U(_) => InventoryItemKind::LooseServer,
            Self::SwitchLeafToR | Self::SwitchSpine | Self::SwitchOob => {
                InventoryItemKind::LooseSwitch
            }
            Self::Cable(kind) => InventoryItemKind::Cable(kind),
            Self::Transceiver25GSr | Self::Transceiver25GLr => InventoryItemKind::Transceiver,
            Self::RamModule32Gb => InventoryItemKind::Ram,
            Self::CoolingFan => InventoryItemKind::Fan,
            Self::BlankingPanel => InventoryItemKind::BlankingPanel,
            Self::OneClickCleaner => InventoryItemKind::OneClickCleaner,
        }
    }

    pub fn in_stock(self, world: &WorldState) -> usize {
        let gear = &world.player_gear;
        match self {
            Self::EmptyRack42U => gear.racks_in_inventory as usize,
            Self::Server1U(role) | Self::Server2U(role) => gear
                .loose_servers
                .iter()
                .filter(|node| {
                    node.role == role
                        && node.u_height
                            == if matches!(self, Self::Server1U(_)) {
                                1
                            } else {
                                2
                            }
                })
                .count(),
            Self::SwitchLeafToR | Self::SwitchSpine | Self::SwitchOob => {
                let tier = match self {
                    Self::SwitchLeafToR => SwitchTier::LeafToR,
                    Self::SwitchSpine => SwitchTier::Spine,
                    _ => SwitchTier::OobManagement,
                };
                gear.loose_switches
                    .iter()
                    .filter(|switch| switch.tier == tier)
                    .count()
            }
            Self::Cable(kind) => gear.count_cables(kind),
            Self::Transceiver25GSr => gear.count_transceivers("25G-SR"),
            Self::Transceiver25GLr => gear.count_transceivers("25G-LR"),
            Self::RamModule32Gb => {
                gear.count(|part| matches!(part, SparePart::Ram(ram) if ram.capacity_gb == 32))
            }
            Self::CoolingFan => gear.count(|part| matches!(part, SparePart::Fan(_))),
            Self::BlankingPanel => gear.count_blanking_panels(),
            Self::OneClickCleaner => gear.one_click_cleaners as usize,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OrderStatus {
    InTransit,
    ReadyAtDock,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeliveryOrder {
    pub order_id: u32,
    pub item: CatalogItemKind,
    pub quantity: u32,
    pub total_cost: f64,
    pub ticks_remaining: u32,
    pub status: OrderStatus,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{DeviceId, Direction, RackId, RoomKind, Tile};

    #[test]
    fn office_and_dock_are_reachable_from_the_hall() {
        use std::collections::{HashSet, VecDeque};
        let world = WorldState::demo();
        assert_eq!((world.floor.width, world.floor.height), (28, 12));
        for position in [(19, 3), (19, 8), (23, 6)] {
            assert_eq!(world.floor.tile(position.0, position.1), Some(Tile::Door));
        }
        assert_eq!(world.floor.tile(24, 2), Some(Tile::ProcurementTerminal));
        assert_eq!(world.floor.tile(24, 9), Some(Tile::LoadingPallet));
        assert!(!world.floor.tile(24, 2).unwrap().is_walkable());
        assert!(!world.floor.tile(24, 9).unwrap().is_walkable());
        assert_eq!(world.floor.room_kind_at(24, 2), RoomKind::Office);
        assert_eq!(world.floor.room_kind_at(24, 9), RoomKind::LoadingDock);
        let mut reachable = HashSet::new();
        let mut queue = VecDeque::from([(world.player.x, world.player.y)]);
        while let Some((x, y)) = queue.pop_front() {
            if !reachable.insert((x, y)) {
                continue;
            }
            for direction in [
                Direction::North,
                Direction::South,
                Direction::East,
                Direction::West,
            ] {
                if let Some((nx, ny)) = direction.adjacent(x, y) {
                    if world.floor.tile(nx, ny).is_some_and(Tile::is_walkable)
                        && !reachable.contains(&(nx, ny))
                    {
                        queue.push_back((nx, ny));
                    }
                }
            }
        }
        for target in [(24, 2), (24, 9)] {
            assert!(
                [
                    Direction::North,
                    Direction::South,
                    Direction::East,
                    Direction::West
                ]
                .iter()
                .filter_map(|direction| direction.adjacent(target.0, target.1))
                .any(|position| reachable.contains(&position))
            );
        }
    }

    #[test]
    fn orders_charge_arrive_and_deliver_every_catalog_item() {
        let mut world = WorldState::demo();
        world.balance = 1_000_000.0;
        let original: Vec<_> = catalog()
            .iter()
            .map(|entry| entry.item.in_stock(&world))
            .collect();
        assert!(world.place_order(catalog()[0].item, 0).is_err());
        assert!(world.place_order(catalog()[0].item, 10_000).is_err());
        assert_eq!(world.balance, 1_000_000.0);
        let first = world.place_order(catalog()[0].item, 1).unwrap();
        assert_eq!(world.balance, 1_000_000.0 - catalog()[0].unit_price);
        assert!(world.claim_ready_order(first).is_err());
        for entry in &catalog()[1..] {
            world.place_order(entry.item, 1).unwrap();
        }
        world.tick();
        assert_eq!(
            world.pending_orders[0].ticks_remaining,
            catalog()[0].delivery_ticks - 1
        );
        for _ in 1..15 {
            world.tick();
        }
        assert!(
            world
                .pending_orders
                .iter()
                .all(|order| order.status == OrderStatus::ReadyAtDock)
        );
        assert!(
            world
                .delivery_events
                .iter()
                .any(|event| event.contains(&format!("#{first}")))
        );
        assert_eq!(world.claim_all_ready_orders().unwrap(), catalog().len());
        assert!(world.pending_orders.is_empty());
        for (index, entry) in catalog().iter().enumerate() {
            assert_eq!(
                entry.item.in_stock(&world),
                original[index] + 1,
                "{}",
                entry.name
            );
        }
        let mut ids = std::collections::HashSet::new();
        for server in world.nodes.iter().chain(&world.player_gear.loose_servers) {
            assert!(ids.insert(server.id));
        }
        let mut ids = std::collections::HashSet::new();
        for switch in world
            .switches
            .iter()
            .chain(&world.player_gear.loose_switches)
        {
            assert!(ids.insert(switch.id));
        }
        let server = world
            .player_gear
            .loose_servers
            .iter()
            .find(|node| node.u_height == 1 && node.id.0 > 4)
            .unwrap()
            .id;
        world
            .mount_device_in_rack(RackId(0), DeviceId::Server(server), 20)
            .unwrap();
    }

    #[test]
    fn order_errors_leave_money_and_inventory_unchanged() {
        let mut world = WorldState::demo();
        let id = world.place_order(CatalogItemKind::EmptyRack42U, 1).unwrap();
        for _ in 0..15 {
            world.tick();
        }
        world.player_gear.racks_in_inventory = u32::MAX;
        assert!(world.claim_ready_order(id).is_err());
        assert_eq!(world.player_gear.racks_in_inventory, u32::MAX);
        assert!(
            world
                .pending_orders
                .iter()
                .any(|order| order.order_id == id)
        );
        let balance = world.balance;
        world.next_order_id = u32::MAX;
        assert!(world.place_order(CatalogItemKind::CoolingFan, 1).is_err());
        assert_eq!(world.balance, balance);
    }
}

impl WorldState {
    pub fn place_order(&mut self, item: CatalogItemKind, quantity: u32) -> Result<u32, String> {
        if quantity == 0 {
            return Err("Antalet måste vara minst ett.".into());
        }

        let entry = item.entry();
        let total_cost = entry.unit_price * f64::from(quantity);
        if !self.balance.is_finite() || !total_cost.is_finite() || self.balance < total_cost {
            return Err("Otillräckligt eller ogiltigt saldo.".into());
        }
        let next = self
            .next_order_id
            .checked_add(1)
            .ok_or("Inga fler order-ID är tillgängliga.")?;
        self.pending_orders
            .try_reserve(1)
            .map_err(|error| format!("Orderkön kunde inte utökas: {error}"))?;
        let id = self.next_order_id;
        self.pending_orders.push(DeliveryOrder {
            order_id: id,
            item,
            quantity,
            total_cost,
            ticks_remaining: entry.delivery_ticks,
            status: OrderStatus::InTransit,
        });
        self.next_order_id = next;
        self.balance -= total_cost;
        Ok(id)
    }

    pub(super) fn update_deliveries(&mut self) {
        for order in &mut self.pending_orders {
            if order.status == OrderStatus::InTransit {
                order.ticks_remaining = order.ticks_remaining.saturating_sub(1);
                if order.ticks_remaining == 0 {
                    order.status = OrderStatus::ReadyAtDock;
                    self.delivery_events.push(format!(
                        "Leverans #{} har anlänt till varumottagningen!",
                        order.order_id
                    ));
                }
            }
        }
        if self.delivery_events.len() > 20 {
            self.delivery_events
                .drain(..self.delivery_events.len() - 20);
        }
    }

    pub fn claim_ready_order(&mut self, order_id: u32) -> Result<(), String> {
        let index = self
            .pending_orders
            .iter()
            .position(|order| order.order_id == order_id)
            .ok_or("Beställningen finns inte.")?;
        let order = &self.pending_orders[index];
        if order.quantity == 0 {
            return Err("Leveransen har ogiltigt antal.".into());
        }
        if order.status != OrderStatus::ReadyAtDock {
            return Err("Leveransen har inte anlänt.".into());
        }
        let quantity =
            usize::try_from(order.quantity).map_err(|_| "Antalet ryms inte i lagret.")?;
        let mut gear = self.player_gear.clone();
        match order.item {
            CatalogItemKind::EmptyRack42U => {
                gear.racks_in_inventory = gear
                    .racks_in_inventory
                    .checked_add(order.quantity)
                    .ok_or("Racklagret är fullt.")?;
            }
            CatalogItemKind::OneClickCleaner => {
                gear.one_click_cleaners = gear
                    .one_click_cleaners
                    .checked_add(order.quantity)
                    .ok_or("Lagringsutrymmet för rengörare är fullt.")?;
            }
            CatalogItemKind::Server1U(role) | CatalogItemKind::Server2U(role) => {
                let first = self
                    .nodes
                    .iter()
                    .chain(gear.loose_servers.iter())
                    .map(|node| node.id.0)
                    .max()
                    .map_or(Some(0), |id| id.checked_add(1))
                    .ok_or("Inga fler server-ID är tillgängliga.")?;
                first
                    .checked_add(quantity)
                    .and_then(|id| id.checked_add(10))
                    .ok_or("Inga fler server-ID är tillgängliga.")?;
                gear.loose_servers
                    .try_reserve(quantity)
                    .map_err(|error| format!("Serverlagret kunde inte utökas: {error}"))?;
                for id in first..first + quantity {
                    let mut node = ServerNode::demo(id, role, PowerState::Off, 22.0);
                    node.u_height = if matches!(order.item, CatalogItemKind::Server1U(_)) {
                        1
                    } else {
                        2
                    };
                    node.bmc.ip = format!(
                        "172.{}.{}.{}",
                        16 + (id / (254 * 256)) % 16,
                        (id / 254) % 256,
                        1 + id % 254
                    );
                    gear.loose_servers.push(node);
                }
            }
            CatalogItemKind::SwitchLeafToR
            | CatalogItemKind::SwitchSpine
            | CatalogItemKind::SwitchOob => {
                let first = self
                    .switches
                    .iter()
                    .chain(gear.loose_switches.iter())
                    .map(|switch| switch.id.0)
                    .max()
                    .map_or(Some(0), |id| id.checked_add(1))
                    .ok_or("Inga fler switch-ID är tillgängliga.")?;
                let end = first
                    .checked_add(quantity)
                    .ok_or("Inga fler switch-ID är tillgängliga.")?;
                let tier = match order.item {
                    CatalogItemKind::SwitchLeafToR => SwitchTier::LeafToR,
                    CatalogItemKind::SwitchSpine => SwitchTier::Spine,
                    _ => SwitchTier::OobManagement,
                };
                if tier == SwitchTier::LeafToR
                    && u32::try_from(end - 1)
                        .ok()
                        .and_then(|id| id.checked_add(65001))
                        .is_none()
                {
                    return Err("Inga fler leaf-switch-ID är tillgängliga.".into());
                }
                gear.loose_switches
                    .try_reserve(quantity)
                    .map_err(|error| format!("Switchlagret kunde inte utökas: {error}"))?;
                for id in first..first + quantity {
                    let mut switch =
                        NetworkSwitch::demo(SwitchId(id), tier, format!("SW-{:02}", id + 1), 4);
                    switch.vlans = if tier == SwitchTier::OobManagement {
                        vec![99]
                    } else {
                        vec![10, 20]
                    };
                    for (index, port) in switch.ports.iter_mut().enumerate() {
                        port.vlan_mode = Some(match tier {
                            SwitchTier::OobManagement => PortVlanMode::Access(99),
                            SwitchTier::LeafToR if index < 2 => PortVlanMode::Access(10),
                            _ => PortVlanMode::Trunk(vec![10, 20]),
                        });
                    }
                    gear.loose_switches.push(switch);
                }
            }
            item => {
                gear.spare_parts
                    .try_reserve(quantity)
                    .map_err(|error| format!("Reservdelslagret kunde inte utökas: {error}"))?;
                for _ in 0..quantity {
                    let part = match item {
                        CatalogItemKind::Cable(cable_type) => SparePart::Cable {
                            cable_type,
                            contamination: 0.0,
                        },
                        CatalogItemKind::Transceiver25GSr | CatalogItemKind::Transceiver25GLr => {
                            let sr = item == CatalogItemKind::Transceiver25GSr;
                            SparePart::Transceiver(Transceiver {
                                model: if sr { "25G-SR" } else { "25G-LR" }.into(),
                                media_support: if sr {
                                    FiberMode::MultiMode
                                } else {
                                    FiberMode::SingleMode
                                },
                                wavelength_nm: if sr { 850 } else { 1310 },
                                tx_power_dbm: -1.5,
                                speed_gbps: 25,
                            })
                        }
                        CatalogItemKind::RamModule32Gb => {
                            SparePart::Ram(RamModule { capacity_gb: 32 })
                        }
                        CatalogItemKind::CoolingFan => SparePart::Fan(FanModule {
                            rpm: 0,
                            health: 1.0,
                        }),
                        CatalogItemKind::BlankingPanel => SparePart::BlankingPanel,
                        _ => return Err("Artikeltypen kan inte levereras som reservdel.".into()),
                    };
                    gear.spare_parts.push(part);
                }
            }
        }
        self.player_gear = gear;
        self.pending_orders.remove(index);
        Ok(())
    }

    pub fn claim_all_ready_orders(&mut self) -> Result<usize, String> {
        let ids: Vec<_> = self
            .pending_orders
            .iter()
            .filter(|order| order.status == OrderStatus::ReadyAtDock)
            .map(|order| order.order_id)
            .collect();
        for (claimed, id) in ids.iter().enumerate() {
            self.claim_ready_order(*id).map_err(|error| {
                format!("{claimed} leveranser hämtades; leverans #{id} misslyckades: {error}")
            })?;
        }
        Ok(ids.len())
    }
}
