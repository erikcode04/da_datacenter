use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::thermal::{self, SHUTDOWN_TEMP_C, THROTTLE_TEMP_C, WARNING_TEMP_C};
use super::{
    Cable, CableError, CableType, CoolingId, CoolingType, CoolingUnit, DeliveryOrder, Direction,
    FiberMode, FloorMap, IpConfig, LinkError, LinkState, NetworkPort, NetworkSwitch, PlayerGear,
    PlayerState, PortFormFactor, PortId, PortKind, PortVlanMode, RoomKind, SwitchTier, ThermalGrid,
    Tile, Transceiver, ZoneId, ZoneInfo,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RackId(pub usize);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(pub usize);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CableId(pub usize);
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SwitchId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DeviceId {
    Server(NodeId),
    Switch(SwitchId),
    Customer(u32),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RackSlot {
    Empty,
    BlankingPanel,
    Occupied {
        device_id: DeviceId,
        is_bottom_u: bool,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PduState {
    pub active: bool,
    pub load_w: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rack {
    pub id: RackId,
    pub label: String,
    pub total_u: u8,
    pub slots: Vec<RackSlot>,
    pub pdu_a: PduState,
    pub pdu_b: PduState,
    pub airflow_blockage: f32,
    pub base_airflow_blockage: f32,
    pub intake_temp_c: f32,
    pub exhaust_temp_c: f32,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum MountError {
    #[error("U position or device height is outside the rack")]
    OutOfBounds,
    #[error("one or more U positions are already occupied")]
    Occupied,
    #[error("device is already mounted in this rack")]
    AlreadyMounted,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PlaceRackError {
    #[error("rutan framför spelaren ligger utanför kartan")]
    OutsideMap,
    #[error("rack kan bara placeras på en tom golvruta")]
    NotFloor,
    #[error("inga rack kvar i lager")]
    NoRack,
    #[error("inga fler rack-ID:n är tillgängliga")]
    NoRackId,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PickupRackError {
    #[error("inget rack framför spelaren")]
    NoRack,
    #[error("racket finns inte i spelvärlden")]
    MissingRack,
    #[error("racket innehåller monterad hårdvara (servrar/switchar)")]
    Occupied,
    #[error("racket har anslutna kablar")]
    ConnectedCable,
    #[error("racket har en ansluten rear-door-kylare")]
    CoolingAttached,
    #[error("racket förekommer på flera platser på golvet")]
    DuplicateTile,
    #[error("racklagret är fullt")]
    InventoryFull,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum UnmountError {
    #[error("racket finns inte")]
    MissingRack,
    #[error("ingen enhet på vald U-plats")]
    NoDevice,
    #[error("enheten finns inte i spelvärlden")]
    MissingDevice,
    #[error(
        "Kan inte ta ut {hostname}: koppla loss alla kablar först ({count} portar anslutna, t.ex. {example})."
    )]
    CablesConnected {
        hostname: String,
        count: usize,
        example: String,
    },
    #[error("Kan inte ta ut {0}: stäng av servern först (Space).")]
    ServerPowered(String),
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum MountDeviceError {
    #[error("racket finns inte")]
    MissingRack,
    #[error("enheten finns inte i inventariet")]
    NotInInventory,
    #[error("enhetens ID används redan i racket eller världen")]
    DuplicateDevice,
    #[error("enheten får inte plats: {0}")]
    Rack(#[from] MountError),
}

#[derive(Debug, Clone)]
pub struct RackPlaceableItem {
    pub device_id: DeviceId,
    pub name: String,
    pub type_label: &'static str,
    pub u_height: u8,
}

fn cable_distance_meters(
    u_a: usize,
    x_a: usize,
    y_a: usize,
    u_b: usize,
    x_b: usize,
    y_b: usize,
) -> f32 {
    0.5 + u_a.abs_diff(u_b) as f32 * 0.04445 + (x_a.abs_diff(x_b) + y_a.abs_diff(y_b)) as f32
}

impl Rack {
    pub fn device_bounds(&self, index: usize) -> Option<(usize, usize)> {
        let RackSlot::Occupied { device_id, .. } = self.slots.get(index)? else {
            return None;
        };
        let same = |slot: &RackSlot| matches!(slot, RackSlot::Occupied { device_id: other, .. } if other == device_id);
        let mut low = index;
        while low > 0 && same(&self.slots[low - 1]) {
            low -= 1;
        }
        let mut high = index;
        while high + 1 < self.slots.len() && same(&self.slots[high + 1]) {
            high += 1;
        }
        Some((low, high))
    }

    pub fn normalize_slot(&self, index: usize) -> usize {
        let index = index.min(self.slots.len().saturating_sub(1));
        self.device_bounds(index).map_or(index, |(low, _)| low)
    }

    pub fn step_slot(&self, from: usize, up: bool, amount: usize) -> usize {
        let mut current = self.normalize_slot(from);
        for _ in 0..amount {
            let next = if up {
                let top = self
                    .device_bounds(current)
                    .map_or(current, |(_, high)| high);
                if top + 1 >= self.slots.len() {
                    break;
                }
                top + 1
            } else {
                if current == 0 {
                    break;
                }
                current - 1
            };
            current = self.normalize_slot(next);
        }
        current
    }

    fn new(id: RackId, label: String, total_u: u8) -> Self {
        Self {
            id,
            label,
            total_u,
            slots: vec![RackSlot::Empty; usize::from(total_u)],
            pdu_a: PduState {
                active: true,
                load_w: 0.0,
            },
            pdu_b: PduState {
                active: true,
                load_w: 0.0,
            },
            airflow_blockage: 0.0,
            base_airflow_blockage: 0.0,
            intake_temp_c: 22.0,
            exhaust_temp_c: 22.0,
        }
    }

    pub fn mount(
        &mut self,
        device_id: DeviceId,
        bottom_u: u8,
        height: u8,
    ) -> Result<(), MountError> {
        self.can_mount(bottom_u, height)?;
        let start = usize::from(bottom_u.checked_sub(1).ok_or(MountError::OutOfBounds)?);
        let end = start
            .checked_add(usize::from(height))
            .ok_or(MountError::OutOfBounds)?;
        if self.slots.iter().any(|slot| matches!(slot, RackSlot::Occupied { device_id: existing, .. } if *existing == device_id)) {
            return Err(MountError::AlreadyMounted);
        }
        for (index, slot) in self.slots[start..end].iter_mut().enumerate() {
            *slot = RackSlot::Occupied {
                device_id,
                is_bottom_u: index == 0,
            };
        }
        Ok(())
    }

    fn can_mount(&self, bottom_u: u8, height: u8) -> Result<(), MountError> {
        let start = usize::from(bottom_u.checked_sub(1).ok_or(MountError::OutOfBounds)?);
        let end = start
            .checked_add(usize::from(height))
            .ok_or(MountError::OutOfBounds)?;
        if height == 0 || end > self.slots.len() || end > usize::from(self.total_u) {
            return Err(MountError::OutOfBounds);
        }
        if self.slots[start..end]
            .iter()
            .any(|slot| !matches!(slot, RackSlot::Empty))
        {
            return Err(MountError::Occupied);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ServerRole {
    Compute,
    StorageNas,
    Database,
    GpuAi,
}

impl std::fmt::Display for ServerRole {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Compute => "COMPUTE",
            Self::StorageNas => "NAS",
            Self::Database => "DB",
            Self::GpuAi => "GPU",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerState {
    Off,
    BootingPost(u8),
    Running,
    ThermalShutdown,
    Fault,
}

impl PowerState {
    pub fn is_powered(self) -> bool {
        matches!(self, Self::BootingPost(_) | Self::Running)
    }
}

impl std::fmt::Display for PowerState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Off => f.write_str("OFF"),
            Self::BootingPost(ticks) => write!(f, "POST({ticks})"),
            Self::Running => f.write_str("ON"),
            Self::ThermalShutdown => f.write_str("THERMAL"),
            Self::Fault => f.write_str("FAULT"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RamModule {
    pub capacity_gb: u32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageDrive {
    pub capacity_gb: u32,
    pub health_percent: u8,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FanModule {
    pub rpm: u32,
    pub health: f32,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PsuModule {
    pub connected: bool,
    pub healthy: bool,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelEvent {
    pub tick: u64,
    pub message: String,
}
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BmcController {
    pub ip: String,
    pub oob_port: NetworkPort,
    pub sel: Vec<SelEvent>,
    warning_active: bool,
    power_degraded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerNode {
    pub id: NodeId,
    pub hostname: String,
    pub role: ServerRole,
    pub u_height: u8,
    pub power_state: PowerState,
    pub cpu_temp_c: f32,
    pub cpu_load: f32,
    pub power_w: f32,
    pub throttled: bool,
    pub dimm_slots: Vec<Option<RamModule>>,
    pub storage_bays: Vec<Option<StorageDrive>>,
    pub fans: Vec<FanModule>,
    pub psu_a: PsuModule,
    pub psu_b: PsuModule,
    pub bmc: BmcController,
    pub nics: Vec<NetworkPort>,
}

impl ServerNode {
    pub(super) fn demo(id: usize, role: ServerRole, state: PowerState, temp: f32) -> Self {
        Self {
            id: NodeId(id),
            hostname: format!("NODE-{:02}", id + 1),
            role,
            u_height: 2,
            power_state: state,
            cpu_temp_c: temp,
            cpu_load: 0.0,
            power_w: 0.0,
            throttled: false,
            dimm_slots: vec![Some(RamModule { capacity_gb: 16 }); 4],
            storage_bays: vec![
                Some(StorageDrive {
                    capacity_gb: 1000,
                    health_percent: 100,
                }),
                None,
            ],
            fans: vec![
                FanModule {
                    rpm: 0,
                    health: 1.0
                };
                4
            ],
            psu_a: PsuModule {
                connected: true,
                healthy: true,
            },
            psu_b: PsuModule {
                connected: true,
                healthy: true,
            },
            bmc: BmcController {
                ip: format!("192.168.10.{}", id + 10),
                oob_port: NetworkPort::demo(
                    PortId {
                        owner: DeviceId::Server(NodeId(id)),
                        kind: PortKind::Bmc,
                    },
                    "bmc0",
                    PortFormFactor::Rj45,
                ),
                sel: vec![],
                warning_active: false,
                power_degraded: false,
            },
            nics: vec![NetworkPort::demo(
                PortId {
                    owner: DeviceId::Server(NodeId(id)),
                    kind: PortKind::Nic(0),
                },
                "eth0",
                PortFormFactor::Sfp28,
            )],
        }
    }

    pub(super) fn log(&mut self, tick: u64, message: &str) {
        self.bmc.sel.push(SelEvent {
            tick,
            message: message.to_string(),
        });
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomerDemarc {
    pub label: String,
    pub grid_pos: (u16, u16),
    #[serde(alias = "port", deserialize_with = "deserialize_customer_ports")]
    pub ports: Vec<NetworkPort>,
}

fn deserialize_customer_ports<'de, D>(deserializer: D) -> Result<Vec<NetworkPort>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Ports {
        Multiple(Vec<NetworkPort>),
        Single(NetworkPort),
    }
    Ok(match Ports::deserialize(deserializer)? {
        Ports::Multiple(ports) => ports,
        Ports::Single(port) => vec![port],
    })
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum ContractStatus {
    PendingLink,
    PendingServer,
    Active,
    Breached(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomerContract {
    pub id: u32,
    pub customer_name: String,
    pub required_role: ServerRole,
    pub min_ram_gb: u32,
    pub min_storage_gb: u32,
    pub required_vlan: u16,
    #[serde(default)]
    pub target_port_name: Option<String>,
    #[serde(default)]
    pub customer_ip_cidr: String,
    #[serde(default)]
    pub gateway_ip: Option<String>,
    pub target_cpu_load_pct: f32,
    pub payout_per_tick: f64,
    pub assigned_node: Option<NodeId>,
    pub status: ContractStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldState {
    pub tick: u64,
    pub floor: FloorMap,
    pub player: PlayerState,
    pub player_gear: PlayerGear,
    pub racks: Vec<Rack>,
    pub nodes: Vec<ServerNode>,
    pub switches: Vec<NetworkSwitch>,
    pub cables: Vec<Cable>,
    pub next_cable_id: usize,
    pub cooling_units: Vec<CoolingUnit>,
    pub thermal: ThermalGrid,
    #[serde(default)]
    pub balance: f64,
    #[serde(default)]
    pub last_revenue_per_tick: f64,
    #[serde(default)]
    pub last_power_cost_per_tick: f64,
    #[serde(default)]
    pub customer_demarc: Option<CustomerDemarc>,
    #[serde(default)]
    pub contracts: Vec<CustomerContract>,
    #[serde(default)]
    pub next_order_id: u32,
    #[serde(default)]
    pub pending_orders: Vec<DeliveryOrder>,
    #[serde(default)]
    pub delivery_events: Vec<String>,
}

impl WorldState {
    pub fn available_rack_items(&self) -> Vec<RackPlaceableItem> {
        let mut items: Vec<_> = self
            .player_gear
            .loose_servers
            .iter()
            .map(|node| RackPlaceableItem {
                device_id: DeviceId::Server(node.id),
                name: node.hostname.clone(),
                type_label: "SRV",
                u_height: node.u_height,
            })
            .chain(
                self.player_gear
                    .loose_switches
                    .iter()
                    .map(|switch| RackPlaceableItem {
                        device_id: DeviceId::Switch(switch.id),
                        name: switch.hostname.clone(),
                        type_label: "SW",
                        u_height: 1,
                    }),
            )
            .collect();
        items.sort_by(|a, b| {
            a.type_label
                .cmp(b.type_label)
                .then_with(|| a.name.cmp(&b.name))
        });
        items
    }

    pub fn can_mount_at(
        &self,
        rack_id: RackId,
        bottom_u: u8,
        u_height: u8,
    ) -> Result<(), MountDeviceError> {
        self.racks
            .iter()
            .find(|rack| rack.id == rack_id)
            .ok_or(MountDeviceError::MissingRack)?
            .can_mount(bottom_u, u_height)
            .map_err(MountDeviceError::Rack)
    }

    pub fn demo() -> Self {
        let (width, height) = (28, 12);
        let mut floor = FloorMap::new_empty(width, height, ZoneInfo::server_hall());
        floor
            .add_room(0, 0, 20, height, ZoneInfo::server_hall())
            .expect("demo room fits");
        floor
            .add_room(
                19,
                0,
                9,
                7,
                ZoneInfo {
                    id: ZoneId(1),
                    name: "Beställningskontor".into(),
                    kind: RoomKind::Office,
                    ambient_temp_c: 21.0,
                },
            )
            .expect("demo office fits");
        floor
            .add_room(
                19,
                6,
                9,
                6,
                ZoneInfo {
                    id: ZoneId(2),
                    name: "Varumottagning".into(),
                    kind: RoomKind::LoadingDock,
                    ambient_temp_c: 19.0,
                },
            )
            .expect("demo dock fits");
        for (x, y) in [(19, 3), (19, 8), (23, 6)] {
            floor.add_door(x, y).expect("demo door fits");
        }
        for (x, y, tile) in [
            (5, 3, Tile::Rack(RackId(0))),
            (10, 3, Tile::Rack(RackId(1))),
            (15, 3, Tile::Rack(RackId(2))),
            (2, 1, Tile::CracUnit(CoolingId(0))),
            (17, 1, Tile::CracUnit(CoolingId(1))),
            (24, 2, Tile::ProcurementTerminal),
            (24, 9, Tile::LoadingPallet),
        ] {
            floor.set_tile(x, y, tile).expect("demo objects fit");
        }
        floor
            .set_tile(1, 4, Tile::CustomerDemarc)
            .expect("demo customer fits");
        let mut racks: Vec<_> = (0..3)
            .map(|id| Rack::new(RackId(id), format!("RACK-{:02}", id + 1), 42))
            .collect();
        let mut nodes = vec![
            ServerNode::demo(0, ServerRole::Compute, PowerState::Running, 51.0),
            ServerNode::demo(1, ServerRole::Database, PowerState::Running, 58.0),
            ServerNode::demo(2, ServerRole::StorageNas, PowerState::Running, 43.0),
            ServerNode::demo(3, ServerRole::Compute, PowerState::Off, 22.0),
        ];
        for node in &mut nodes {
            node.bmc.oob_port.ip_config = Some(IpConfig {
                address: node.bmc.ip.clone(),
                cidr: 24,
                gateway: Some("192.168.10.1".into()),
                vlan: Some(99),
            });
            node.nics[0].ip_config = Some(IpConfig {
                address: format!("10.0.0.{}", node.id.0 + 1),
                cidr: 24,
                gateway: None,
                vlan: Some(10),
            });
        }
        let mut extra = NetworkPort::demo(
            PortId {
                owner: DeviceId::Server(NodeId(0)),
                kind: PortKind::Nic(1),
            },
            "eth1",
            PortFormFactor::Sfp28,
        );
        extra.ip_config = Some(IpConfig {
            address: "10.0.0.11".into(),
            cidr: 24,
            gateway: None,
            vlan: Some(10),
        });
        nodes[0].nics.push(extra);
        for (rack, node, bottom) in [(0, 0, 34), (0, 1, 30), (1, 2, 26), (2, 3, 22)] {
            racks[rack]
                .mount(
                    DeviceId::Server(nodes[node].id),
                    bottom,
                    nodes[node].u_height,
                )
                .expect("demo servers fit in their racks");
        }
        let mut switches = vec![
            NetworkSwitch::demo(SwitchId(0), SwitchTier::LeafToR, "TOR-SW-01".into(), 4),
            NetworkSwitch::demo(SwitchId(1), SwitchTier::LeafToR, "TOR-SW-02".into(), 4),
            NetworkSwitch::demo(SwitchId(2), SwitchTier::LeafToR, "TOR-SW-03".into(), 4),
            NetworkSwitch::demo(SwitchId(3), SwitchTier::Spine, "SPINE-01".into(), 3),
            NetworkSwitch::demo(SwitchId(4), SwitchTier::Spine, "SPINE-02".into(), 3),
            NetworkSwitch::demo(
                SwitchId(5),
                SwitchTier::OobManagement,
                "OOB-SW-01".into(),
                4,
            ),
        ];
        for switch in &mut switches {
            if switch.tier == SwitchTier::OobManagement {
                switch.vlans = vec![99];
                for port in &mut switch.ports {
                    port.vlan_mode = Some(PortVlanMode::Access(99));
                }
            } else if switch.tier == SwitchTier::LeafToR {
                switch.vlans = vec![10, 20];
                for (index, port) in switch.ports.iter_mut().enumerate() {
                    port.vlan_mode = if index < 2 {
                        Some(PortVlanMode::Access(10))
                    } else {
                        Some(PortVlanMode::Trunk(vec![10, 20]))
                    };
                }
            } else {
                switch.vlans = vec![10, 20];
                for port in &mut switch.ports {
                    port.vlan_mode = Some(PortVlanMode::Trunk(vec![10, 20]));
                }
            }
        }
        for (rack, switch, u) in [
            (0, 0, 42),
            (1, 1, 42),
            (2, 2, 42),
            (0, 3, 41),
            (1, 4, 41),
            (2, 5, 41),
        ] {
            racks[rack]
                .mount(DeviceId::Switch(SwitchId(switch)), u, 1)
                .expect("demo switches fit");
        }
        racks[0].slots[0] = RackSlot::BlankingPanel;
        let mut world = Self {
            tick: 0,
            floor,
            player: PlayerState {
                x: 4,
                y: 3,
                facing: Direction::East,
            },
            player_gear: PlayerGear::demo(),
            racks,
            nodes,
            switches,
            cables: vec![],
            next_cable_id: 0,
            cooling_units: vec![
                CoolingUnit::demo(CoolingId(0), CoolingType::CracCompressor),
                CoolingUnit::demo(CoolingId(1), CoolingType::CracCompressor),
            ],
            thermal: ThermalGrid::default(),
            balance: 10_000.0,
            last_revenue_per_tick: 0.0,
            last_power_cost_per_tick: 0.0,
            customer_demarc: None,
            contracts: vec![],
            next_order_id: 0,
            pending_orders: vec![],
            delivery_events: vec![],
        };
        let mut customer_port = NetworkPort::demo(
            PortId {
                owner: DeviceId::Customer(1),
                kind: PortKind::Customer(0),
            },
            "cust0",
            PortFormFactor::Sfp28,
        );
        customer_port.transceiver = Some(Transceiver {
            model: "25G-SR".into(),
            media_support: FiberMode::MultiMode,
            wavelength_nm: 850,
            tx_power_dbm: -1.5,
            speed_gbps: 25,
        });
        customer_port.ip_config = Some(IpConfig {
            address: "10.0.0.100".into(),
            cidr: 24,
            gateway: Some("10.0.0.254".into()),
            vlan: Some(10),
        });
        world.customer_demarc = Some(CustomerDemarc {
            label: "CUST-DEMARC-01".into(),
            grid_pos: (1, 4),
            ports: vec![
                customer_port,
                {
                    let mut port = NetworkPort::demo(
                        PortId {
                            owner: DeviceId::Customer(1),
                            kind: PortKind::Customer(1),
                        },
                        "cust1",
                        PortFormFactor::Sfp28,
                    );
                    port.ip_config = Some(IpConfig {
                        address: "10.0.20.1".into(),
                        cidr: 24,
                        gateway: Some("10.0.20.254".into()),
                        vlan: Some(20),
                    });
                    port
                },
                {
                    let mut port = NetworkPort::demo(
                        PortId {
                            owner: DeviceId::Customer(1),
                            kind: PortKind::Customer(2),
                        },
                        "cust-oob",
                        PortFormFactor::Rj45,
                    );
                    port.ip_config = Some(IpConfig {
                        address: "10.99.0.10".into(),
                        cidr: 24,
                        gateway: None,
                        vlan: Some(99),
                    });
                    port
                },
            ],
        });
        world.contracts = vec![CustomerContract {
            id: 1,
            customer_name: "Nordic Compute AB".into(),
            required_role: ServerRole::Compute,
            min_ram_gb: 64,
            min_storage_gb: 1000,
            required_vlan: 10,
            target_port_name: Some("cust0".into()),
            customer_ip_cidr: "10.0.0.100/24".into(),
            gateway_ip: Some("10.0.0.254".into()),
            target_cpu_load_pct: 35.0,
            payout_per_tick: 12.5,
            assigned_node: Some(NodeId(0)),
            status: ContractStatus::PendingLink,
        }];
        let first = PortId {
            owner: DeviceId::Server(NodeId(0)),
            kind: PortKind::Nic(0),
        };
        let second = PortId {
            owner: DeviceId::Server(NodeId(1)),
            kind: PortKind::Nic(0),
        };
        world
            .connect_ports(first, second, CableType::MmfOm4, true)
            .expect("demo fiber ports are compatible");
        world.cables[0].contamination = 0.7;
        let sw = |id, port| PortId {
            owner: DeviceId::Switch(SwitchId(id)),
            kind: PortKind::Switch(port),
        };
        let server = |id, kind| PortId {
            owner: DeviceId::Server(NodeId(id)),
            kind,
        };
        for leaf in 0..3 {
            for spine in 0..2 {
                world
                    .connect_ports(
                        sw(leaf, spine + 2),
                        sw(spine as usize + 3, leaf as u16),
                        CableType::MmfOm4,
                        true,
                    )
                    .expect("demo uplink");
            }
        }
        for (node, kind, leaf) in [
            (0, PortKind::Nic(1), 0),
            (2, PortKind::Nic(0), 1),
            (3, PortKind::Nic(0), 2),
        ] {
            world
                .connect_ports(server(node, kind), sw(leaf, 0), CableType::DacTwinax, true)
                .expect("demo leaf link");
        }
        for node in 0..4 {
            world
                .connect_ports(
                    server(node, PortKind::Bmc),
                    sw(5, node as u16),
                    CableType::Cat6A,
                    true,
                )
                .expect("demo management link");
        }
        world.update_network();
        world
    }

    pub fn rack_nodes(&self, rack_id: RackId) -> Vec<&ServerNode> {
        self.racks
            .iter()
            .find(|rack| rack.id == rack_id)
            .map(|rack| {
                rack.slots
                    .iter()
                    .rev()
                    .filter_map(|slot| match slot {
                        RackSlot::Occupied {
                            device_id: DeviceId::Server(id),
                            is_bottom_u: true,
                        } => self.nodes.iter().find(|node| node.id == *id),
                        _ => None,
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn node_index_in_rack(&self, rack_id: RackId, slot: usize) -> Option<usize> {
        let rack = self.racks.iter().find(|rack| rack.id == rack_id)?;
        let RackSlot::Occupied {
            device_id: DeviceId::Server(id),
            ..
        } = rack.slots.get(slot)?
        else {
            return None;
        };
        self.rack_nodes(rack_id)
            .iter()
            .position(|node| node.id == *id)
    }

    pub fn ports(&self) -> impl Iterator<Item = &NetworkPort> {
        let customers = self
            .customer_demarc
            .iter()
            .flat_map(|demarc| demarc.ports.iter());
        self.nodes
            .iter()
            .flat_map(|node| std::iter::once(&node.bmc.oob_port).chain(node.nics.iter()))
            .chain(self.switches.iter().flat_map(|switch| switch.ports.iter()))
            .chain(customers)
    }

    pub fn port(&self, id: PortId) -> Option<&NetworkPort> {
        self.ports().find(|port| port.id == id)
    }

    pub(super) fn port_mut(&mut self, id: PortId) -> Option<&mut NetworkPort> {
        if let Some(demarc) = &mut self.customer_demarc {
            if let Some(port) = demarc.ports.iter_mut().find(|port| port.id == id) {
                return Some(port);
            }
        }
        self.nodes
            .iter_mut()
            .flat_map(|node| std::iter::once(&mut node.bmc.oob_port).chain(node.nics.iter_mut()))
            .chain(
                self.switches
                    .iter_mut()
                    .flat_map(|switch| switch.ports.iter_mut()),
            )
            .find(|port| port.id == id)
    }

    fn device_location(&self, id: DeviceId) -> Option<(Option<RackId>, usize, usize, usize)> {
        if let DeviceId::Customer(_) = id {
            let demarc = self.customer_demarc.as_ref()?;
            if !demarc.ports.iter().any(|port| port.id.owner == id) {
                return None;
            }
            return Some((
                None,
                42,
                usize::from(demarc.grid_pos.0),
                usize::from(demarc.grid_pos.1),
            ));
        }
        let (rack, u) = self.racks.iter().find_map(|rack| {
            rack.slots
                .iter()
                .position(|slot| {
                    matches!(slot,
                        RackSlot::Occupied { device_id, is_bottom_u: true } if *device_id == id
                    )
                })
                .map(|u| (rack, u))
        })?;
        if self.floor.width == 0 {
            return None;
        }
        let pos = self
            .floor
            .tiles
            .iter()
            .position(|tile| *tile == Tile::Rack(rack.id))?;
        Some((
            Some(rack.id),
            u,
            pos % usize::from(self.floor.width),
            pos / usize::from(self.floor.width),
        ))
    }

    pub fn rack_position(&self, id: RackId) -> Option<(usize, usize)> {
        if self.floor.width == 0 || !self.racks.iter().any(|rack| rack.id == id) {
            return None;
        }
        let index = self
            .floor
            .tiles
            .iter()
            .position(|tile| *tile == Tile::Rack(id))?;
        let position = (
            index % usize::from(self.floor.width),
            index / usize::from(self.floor.width),
        );
        (position.1 < usize::from(self.floor.height)).then_some(position)
    }

    pub fn rack_at_pos(&self, x: usize, y: usize) -> Option<&Rack> {
        let Tile::Rack(id) = self.floor.tile(x, y)? else {
            return None;
        };
        self.racks.iter().find(|rack| rack.id == id)
    }

    pub fn source_rack(&self, port: PortId) -> Option<RackId> {
        self.port(port)?;
        self.device_location(port.owner)?.0
    }

    pub fn source_position(&self, port: PortId) -> Option<(usize, usize)> {
        self.port(port)?;
        let (_, _, x, y) = self.device_location(port.owner)?;
        Some((x, y))
    }

    pub fn estimate_rack_distance_meters(
        &self,
        source: PortId,
        target: RackId,
    ) -> Option<(f32, f32)> {
        self.port(source)?;
        let (_, source_u, sx, sy) = self.device_location(source.owner)?;
        let (tx, ty) = self.rack_position(target)?;
        let rack = self.racks.iter().find(|rack| rack.id == target)?;
        if rack.slots.is_empty() {
            return None;
        }
        let last = rack.slots.len() - 1;
        let nearest = source_u.min(last);
        let min = cable_distance_meters(source_u, sx, sy, nearest, tx, ty);
        let max = cable_distance_meters(source_u, sx, sy, 0, tx, ty)
            .max(cable_distance_meters(source_u, sx, sy, last, tx, ty));
        Some((min, max))
    }

    pub(super) fn port_powered(&self, id: PortId) -> bool {
        if let DeviceId::Customer(_) = id.owner {
            return self.customer_demarc.as_ref().is_some_and(|demarc| {
                demarc
                    .ports
                    .iter()
                    .any(|port| port.id == id && port.admin_up)
            });
        }
        let Some((rack_id, _, _, _)) = self.device_location(id.owner) else {
            return false;
        };
        let Some(rack_id) = rack_id else {
            return false;
        };
        let Some(rack) = self.racks.iter().find(|rack| rack.id == rack_id) else {
            return false;
        };
        match id.owner {
            DeviceId::Server(node_id) => self
                .nodes
                .iter()
                .find(|node| node.id == node_id)
                .is_some_and(|node| {
                    let supplied = rack.pdu_a.active && node.psu_a.connected && node.psu_a.healthy
                        || rack.pdu_b.active && node.psu_b.connected && node.psu_b.healthy;
                    supplied
                        && (id.kind == PortKind::Bmc || node.power_state == PowerState::Running)
                }),
            DeviceId::Switch(switch_id) => {
                self.switches.iter().any(|switch| switch.id == switch_id)
                    && (rack.pdu_a.active || rack.pdu_b.active)
            }
            DeviceId::Customer(_) => false,
        }
    }

    fn validate_topology(&self, a: PortId, b: PortId) -> Result<(), CableError> {
        let endpoint = |id: PortId| match id.owner {
            DeviceId::Server(_) => Some((None, id.kind)),
            DeviceId::Switch(sid) => self
                .switches
                .iter()
                .find(|switch| switch.id == sid)
                .map(|switch| (Some(switch.tier), id.kind)),
            DeviceId::Customer(_) => Some((None, id.kind)),
        };
        let (a_tier, a_kind) = endpoint(a).ok_or(CableError::PortNotFound)?;
        let (b_tier, b_kind) = endpoint(b).ok_or(CableError::PortNotFound)?;
        let valid = match (a_tier, b_tier) {
            (None, None) if matches!(a_kind, PortKind::Customer(_)) => {
                matches!(b_kind, PortKind::Nic(_) | PortKind::Bmc)
            }
            (None, None) if matches!(b_kind, PortKind::Customer(_)) => {
                matches!(a_kind, PortKind::Nic(_) | PortKind::Bmc)
            }
            (None, None) => matches!(
                (a_kind, b_kind),
                (PortKind::Bmc, PortKind::Bmc) | (PortKind::Nic(_), PortKind::Nic(_))
            ),
            (Some(SwitchTier::LeafToR), None) if matches!(b_kind, PortKind::Customer(_)) => true,
            (None, Some(SwitchTier::LeafToR)) if matches!(a_kind, PortKind::Customer(_)) => true,
            (Some(SwitchTier::LeafToR), None) => matches!(b_kind, PortKind::Nic(_)),
            (None, Some(SwitchTier::LeafToR)) => matches!(a_kind, PortKind::Nic(_)),
            (Some(SwitchTier::OobManagement), None) => {
                matches!(b_kind, PortKind::Bmc | PortKind::Customer(_))
            }
            (None, Some(SwitchTier::OobManagement)) => {
                matches!(a_kind, PortKind::Bmc | PortKind::Customer(_))
            }
            (Some(SwitchTier::LeafToR), Some(SwitchTier::Spine))
            | (Some(SwitchTier::Spine), Some(SwitchTier::LeafToR)) => true,
            _ => false,
        };
        if valid {
            Ok(())
        } else {
            Err(CableError::InvalidTopology)
        }
    }

    fn validate_physical_connection(
        &self,
        a: PortId,
        b: PortId,
        cable_type: CableType,
    ) -> Result<f32, CableError> {
        if a == b {
            return Err(CableError::SamePort);
        }
        let port_a = self.port(a).ok_or(CableError::PortNotFound)?;
        let port_b = self.port(b).ok_or(CableError::PortNotFound)?;
        if port_a.connected_cable.is_some() || port_b.connected_cable.is_some() {
            return Err(CableError::PortOccupied);
        }
        self.validate_topology(a, b)?;
        let (rack_a, u_a, x_a, y_a) = self
            .device_location(a.owner)
            .ok_or(CableError::MissingLocation)?;
        let (rack_b, u_b, x_b, y_b) = self
            .device_location(b.owner)
            .ok_or(CableError::MissingLocation)?;
        let length = cable_distance_meters(u_a, x_a, y_a, u_b, x_b, y_b);
        let connector = cable_type.connector();
        super::cables::validate_connection(
            cable_type,
            connector,
            length,
            rack_a.is_some() && rack_a == rack_b,
            port_a,
            port_b,
        )?;
        Ok(length)
    }

    pub fn can_connect_ports(
        &self,
        a: PortId,
        b: PortId,
        cable_type: CableType,
    ) -> Result<f32, CableError> {
        let length = self.validate_physical_connection(a, b, cable_type)?;
        let port_a = self.port(a).ok_or(CableError::PortNotFound)?;
        let port_b = self.port(b).ok_or(CableError::PortNotFound)?;
        super::cables::cable_type_compatibility(cable_type, port_a, port_b)?;
        Ok(length)
    }

    pub fn connect_ports(
        &mut self,
        a: PortId,
        b: PortId,
        cable_type: CableType,
        neat: bool,
    ) -> Result<CableId, CableError> {
        let length = self.validate_physical_connection(a, b, cable_type)?;
        let connector = cable_type.connector();
        let next = self
            .next_cable_id
            .checked_add(1)
            .ok_or(CableError::IdExhausted)?;
        let id = CableId(self.next_cable_id);
        self.port_mut(a).expect("validated port").connected_cable = Some(id);
        self.port_mut(b).expect("validated port").connected_cable = Some(id);
        self.cables.push(Cable {
            id,
            cable_type,
            connector,
            length_meters: length,
            end_a: a,
            end_b: b,
            contamination: 0.0,
            is_neatly_routed: neat,
        });
        self.next_cable_id = next;
        self.update_cable_airflow();
        self.update_network();
        Ok(id)
    }

    pub fn disconnect_port(&mut self, id: PortId) -> Result<(), CableError> {
        let cable_id = self
            .port(id)
            .ok_or(CableError::PortNotFound)?
            .connected_cable
            .ok_or(CableError::NoCable)?;
        let index = self
            .cables
            .iter()
            .position(|cable| cable.id == cable_id)
            .ok_or(CableError::BrokenConnection)?;
        let cable = &self.cables[index];
        let (a, b) = (cable.end_a, cable.end_b);
        if (a != id && b != id)
            || a == b
            || self.port(a).and_then(|port| port.connected_cable) != Some(cable_id)
            || self.port(b).and_then(|port| port.connected_cable) != Some(cable_id)
        {
            return Err(CableError::BrokenConnection);
        }
        self.port_mut(a).expect("validated port").connected_cable = None;
        self.port_mut(b).expect("validated port").connected_cable = None;
        let removed = self.cables.remove(index);
        self.player_gear.spare_parts.push(super::SparePart::Cable {
            cable_type: removed.cable_type,
            contamination: removed.contamination,
        });
        self.update_cable_airflow();
        self.update_network();
        Ok(())
    }

    pub fn clean_fiber(&mut self, id: PortId) -> Result<(), CableError> {
        let cable_id = self
            .port(id)
            .ok_or(CableError::PortNotFound)?
            .connected_cable
            .ok_or(CableError::NoCable)?;
        let cable = self
            .cables
            .iter_mut()
            .find(|cable| cable.id == cable_id)
            .ok_or(CableError::BrokenConnection)?;
        if cable.end_a != id && cable.end_b != id {
            return Err(CableError::BrokenConnection);
        }
        if !cable.cable_type.is_fiber() {
            return Err(CableError::NotFiber);
        }
        if self.player_gear.one_click_cleaners == 0 {
            return Err(CableError::NoCleaner);
        }
        cable.contamination = 0.0;
        self.player_gear.one_click_cleaners -= 1;
        self.update_network();
        Ok(())
    }

    pub fn measure_optical_power(&self, id: PortId) -> Result<(f32, f32), CableError> {
        if !self.player_gear.optical_power_meter {
            return Err(CableError::NoOpticalMeter);
        }
        let port = self.port(id).ok_or(CableError::PortNotFound)?;
        let cable_id = port.connected_cable.ok_or(CableError::NoCable)?;
        let cable = self
            .cables
            .iter()
            .find(|cable| cable.id == cable_id)
            .ok_or(CableError::BrokenConnection)?;
        if !cable.cable_type.is_fiber() {
            return Err(CableError::NotFiber);
        }
        let peer_id = if cable.end_a == id {
            cable.end_b
        } else if cable.end_b == id {
            cable.end_a
        } else {
            return Err(CableError::BrokenConnection);
        };
        let peer = self.port(peer_id).ok_or(CableError::BrokenConnection)?;
        if peer.connected_cable != Some(cable_id)
            || !peer.admin_up
            || !self.port_powered(peer_id)
            || !cable.length_meters.is_finite()
            || cable.length_meters < 0.0
            || !cable.contamination.is_finite()
            || !(0.0..=1.0).contains(&cable.contamination)
        {
            return Err(CableError::NoOpticalSignal);
        }
        let tx = peer
            .transceiver
            .as_ref()
            .map(|optic| optic.tx_power_dbm)
            .filter(|tx| tx.is_finite())
            .ok_or(CableError::NoOpticalSignal)?;
        let attenuation_per_meter = if cable.cable_type == CableType::SmfOs2 {
            0.0004
        } else {
            0.003
        };
        let loss = 0.5 + cable.length_meters * attenuation_per_meter + cable.contamination * 5.0;
        Ok((tx - loss, loss))
    }

    pub fn toggle_cable_routing(&mut self, id: PortId) -> Result<(), CableError> {
        let cable_id = self
            .port(id)
            .ok_or(CableError::PortNotFound)?
            .connected_cable
            .ok_or(CableError::NoCable)?;
        let cable = self
            .cables
            .iter_mut()
            .find(|cable| cable.id == cable_id)
            .ok_or(CableError::BrokenConnection)?;
        if cable.end_a != id && cable.end_b != id {
            return Err(CableError::BrokenConnection);
        }
        cable.is_neatly_routed = !cable.is_neatly_routed;
        self.update_cable_airflow();
        Ok(())
    }

    pub fn toggle_port_admin(&mut self, id: PortId) -> Result<(), CableError> {
        let port = self.port_mut(id).ok_or(CableError::PortNotFound)?;
        port.admin_up = !port.admin_up;
        self.update_network();
        Ok(())
    }

    pub(super) fn update_cable_airflow(&mut self) {
        let messy_racks: Vec<_> = self
            .cables
            .iter()
            .filter(|cable| !cable.is_neatly_routed)
            .map(|cable| {
                (
                    self.device_location(cable.end_a.owner)
                        .and_then(|location| location.0),
                    self.device_location(cable.end_b.owner)
                        .and_then(|location| location.0),
                )
            })
            .collect();
        for rack in &mut self.racks {
            let count = messy_racks
                .iter()
                .filter(|(a, b)| *a == Some(rack.id) || *b == Some(rack.id))
                .count();
            rack.airflow_blockage =
                (rack.base_airflow_blockage + count as f32 * 0.1).clamp(0.0, 1.0);
        }
    }

    pub fn update_network(&mut self) {
        if let Some(demarc) = &mut self.customer_demarc {
            for port in &mut demarc.ports {
                port.link_state = if !port.admin_up {
                    LinkState::DownAdmin
                } else if port.connected_cable.is_some() {
                    LinkState::DownMismatch(LinkError::BrokenConnection)
                } else {
                    LinkState::DownNoCable
                };
            }
        }
        for node in &mut self.nodes {
            for port in std::iter::once(&mut node.bmc.oob_port).chain(node.nics.iter_mut()) {
                port.link_state = if !port.admin_up {
                    LinkState::DownAdmin
                } else if port.connected_cable.is_some() {
                    LinkState::DownMismatch(LinkError::BrokenConnection)
                } else {
                    LinkState::DownNoCable
                };
            }
            for port in self
                .switches
                .iter_mut()
                .flat_map(|switch| switch.ports.iter_mut())
            {
                port.link_state = if !port.admin_up {
                    LinkState::DownAdmin
                } else if port.connected_cable.is_some() {
                    LinkState::DownMismatch(LinkError::BrokenConnection)
                } else {
                    LinkState::DownNoCable
                };
            }
        }
        let mut updates = Vec::new();
        for cable in &self.cables {
            let (Some(a), Some(b)) = (self.port(cable.end_a), self.port(cable.end_b)) else {
                continue;
            };
            if a.id == b.id
                || a.connected_cable != Some(cable.id)
                || b.connected_cable != Some(cable.id)
            {
                continue;
            }
            let states = if !a.admin_up || !b.admin_up {
                (
                    if a.admin_up {
                        LinkState::DownPeerAdmin
                    } else {
                        LinkState::DownAdmin
                    },
                    if b.admin_up {
                        LinkState::DownPeerAdmin
                    } else {
                        LinkState::DownAdmin
                    },
                )
            } else if !self.port_powered(a.id) || !self.port_powered(b.id) {
                (LinkState::DownPower, LinkState::DownPower)
            } else {
                let physical = self
                    .device_location(a.id.owner)
                    .zip(self.device_location(b.id.owner))
                    .ok_or(CableError::MissingLocation)
                    .and_then(|(la, lb)| {
                        super::cables::validate_connection(
                            cable.cable_type,
                            cable.connector,
                            cable.length_meters,
                            la.0 == lb.0,
                            a,
                            b,
                        )
                    })
                    .and_then(|_| self.validate_topology(a.id, b.id));
                let link = match physical {
                    Err(error) => LinkState::DownMismatch(LinkError::Physical(error.to_string())),
                    Ok(())
                        if cable.cable_type.is_fiber()
                            && (!cable.contamination.is_finite()
                                || !(0.0..=1.0).contains(&cable.contamination)) =>
                    {
                        LinkState::DownMismatch(LinkError::Physical("ogiltig kontaminering".into()))
                    }
                    Ok(())
                        if cable.cable_type.is_fiber()
                            && cable.contamination > super::cables::DIRTY_FIBER_THRESHOLD =>
                    {
                        LinkState::DownDirtyFiber
                    }
                    Ok(()) => match super::cables::link_compatibility(cable, a, b) {
                        Ok(speed_gbps) => LinkState::Up { speed_gbps },
                        Err(error) => LinkState::DownMismatch(error),
                    },
                };
                (link.clone(), link)
            };
            updates.push((a.id, states.0, b.id, states.1));
        }
        for (a, state_a, b, state_b) in updates {
            self.port_mut(a).expect("port checked above").link_state = state_a;
            self.port_mut(b).expect("port checked above").link_state = state_b;
        }
    }

    pub fn toggle_server_power(&mut self, rack_id: RackId, selected: usize) {
        let Some(node_id) = self.rack_nodes(rack_id).get(selected).map(|node| node.id) else {
            return;
        };
        let Some(rack) = self.racks.iter().find(|rack| rack.id == rack_id) else {
            return;
        };
        let (pdu_a, pdu_b) = (rack.pdu_a.active, rack.pdu_b.active);
        let ram_channels = self.ram_channels(rack_id, selected);
        let Some(node) = self.nodes.iter_mut().find(|node| node.id == node_id) else {
            return;
        };
        if node.power_state == PowerState::Fault {
            node.power_state = PowerState::Off;
            node.log(self.tick, "INFO: Fault acknowledged; server is off");
        } else if node.power_state.is_powered() {
            node.power_state = PowerState::Off;
            node.cpu_load = 0.0;
            node.power_w = 0.0;
            node.throttled = false;
            node.log(self.tick, "INFO: Server powered off");
        } else if node.cpu_temp_c >= WARNING_TEMP_C {
            node.log(self.tick, "WARN: Start blocked while CPU is hot");
        } else if ram_channels.is_none_or(|(a, b)| a == 0 || a != b) {
            node.log(
                self.tick,
                "ERROR: Start blocked: missing or unbalanced RAM channels",
            );
        } else if !(pdu_a && node.psu_a.connected && node.psu_a.healthy
            || pdu_b && node.psu_b.connected && node.psu_b.healthy)
        {
            node.log(self.tick, "ERROR: Start failed: no PSU power");
        } else {
            node.power_state = PowerState::BootingPost(3);
            node.log(self.tick, "INFO: POST started");
        }
        self.update_network();
    }

    fn update_customer_contracts(&mut self) {
        let connectivity: Vec<(bool, bool)> =
            self.contracts
                .iter()
                .map(|contract| {
                    let ports = self
                        .customer_demarc
                        .iter()
                        .flat_map(|demarc| demarc.ports.iter())
                        .filter(|port| match &contract.target_port_name {
                            Some(name) => &port.name == name,
                            None => port
                                .ip_config
                                .as_ref()
                                .is_some_and(|ip| ip.vlan == Some(contract.required_vlan)),
                        })
                        .filter(|port| matches!(port.link_state, LinkState::Up { .. }))
                        .collect::<Vec<_>>();
                    let linked = !ports.is_empty();
                    let reachable = contract
                        .assigned_node
                        .and_then(|id| self.nodes.iter().find(|node| node.id == id))
                        .is_some_and(|node| {
                            ports.iter().any(|port| {
                                port.ip_config
                                    .as_ref()
                                    .is_some_and(|ip| ip.vlan == Some(contract.required_vlan))
                                    && node.nics.iter().any(|nic| {
                                        nic.ip_config.as_ref().is_some_and(|ip| {
                                            ip.vlan == Some(contract.required_vlan)
                                        }) && self.ping(port.id, nic.id).is_ok()
                                    })
                            })
                        });
                    (linked, reachable)
                })
                .collect();
        self.last_revenue_per_tick = 0.0;
        for (contract, (linked, reachable)) in self.contracts.iter_mut().zip(connectivity) {
            if !linked {
                contract.status = if matches!(contract.status, ContractStatus::Active) {
                    ContractStatus::Breached("Kabel eller kundlänk borta".into())
                } else {
                    ContractStatus::PendingLink
                };
                continue;
            }
            let Some(node_id) = contract.assigned_node else {
                contract.status = ContractStatus::PendingServer;
                continue;
            };
            let Some(node) = self.nodes.iter().find(|node| node.id == node_id) else {
                contract.status = ContractStatus::Breached("Tilldelad server saknas".into());
                continue;
            };
            if node.power_state == PowerState::ThermalShutdown {
                contract.status = ContractStatus::Breached("ThermalShutdown".into());
                continue;
            }
            if node.power_state != PowerState::Running {
                contract.status = ContractStatus::Breached("Servern har ingen ström".into());
                continue;
            }
            if node.role != contract.required_role {
                contract.status = ContractStatus::Breached("Fel serverroll".into());
                continue;
            }
            let ram_gb = node
                .dimm_slots
                .iter()
                .filter_map(|module| module.as_ref())
                .map(|module| module.capacity_gb)
                .sum::<u32>();
            let storage_gb = node
                .storage_bays
                .iter()
                .filter_map(|drive| drive.as_ref())
                .map(|drive| drive.capacity_gb)
                .sum::<u32>();
            if ram_gb < contract.min_ram_gb || storage_gb < contract.min_storage_gb {
                contract.status =
                    ContractStatus::Breached("Otillräckligt RAM eller lagring".into());
                continue;
            }
            if !reachable {
                contract.status = ContractStatus::Breached("Fel VLAN eller ingen nåbar väg".into());
                continue;
            }
            contract.status = ContractStatus::Active;
            self.last_revenue_per_tick += contract.payout_per_tick;
        }
        for contract in &self.contracts {
            if contract.status == ContractStatus::Active {
                if let Some(node_id) = contract.assigned_node {
                    if let Some(node) = self.nodes.iter_mut().find(|node| node.id == node_id) {
                        node.cpu_load =
                            (node.cpu_load + contract.target_cpu_load_pct).clamp(0.0, 100.0);
                        node.power_w = 100.0 + node.cpu_load * 2.4;
                    }
                }
            }
        }
    }

    fn update_customer_economy(&mut self) {
        let total_kw = self
            .racks
            .iter()
            .map(|rack| rack.pdu_a.load_w + rack.pdu_b.load_w)
            .sum::<f32>()
            / 1000.0
            + self.thermal.cooling_power_kw;
        self.last_power_cost_per_tick = f64::from(total_kw) * 2.5 / 3600.0;
        self.balance += self.last_revenue_per_tick - self.last_power_cost_per_tick;
    }

    pub fn tick(&mut self) {
        self.tick += 1;
        self.update_deliveries();
        self.update_cable_airflow();
        let mut rack_zones = std::collections::HashMap::new();
        let mut hall_cooling = std::collections::HashSet::new();
        let mut located_cooling = std::collections::HashSet::new();
        for (index, tile) in self.floor.tiles.iter().enumerate() {
            let width = usize::from(self.floor.width);
            if width == 0 {
                break;
            }
            let (x, y) = (index % width, index / width);
            let zone = self.floor.zone_at(x, y);
            let kind = zone.map_or(RoomKind::ServerHall, |zone| zone.kind);
            match tile {
                Tile::Rack(id) => {
                    rack_zones.insert(*id, (kind, zone.map_or(22.0, |zone| zone.ambient_temp_c)));
                }
                Tile::CracUnit(id) => {
                    located_cooling.insert(*id);
                    if kind == RoomKind::ServerHall {
                        hall_cooling.insert(*id);
                    }
                }
                _ => {}
            }
        }
        let hall_racks: std::collections::HashSet<_> = rack_zones
            .iter()
            .filter_map(|(id, (kind, _))| (*kind == RoomKind::ServerHall).then_some(*id))
            .collect();
        for rack in &mut self.racks {
            let ids: Vec<_> = rack
                .slots
                .iter()
                .filter_map(|slot| match slot {
                    RackSlot::Occupied {
                        device_id: DeviceId::Server(id),
                        is_bottom_u: true,
                    } => Some(*id),
                    _ => None,
                })
                .collect();
            rack.intake_temp_c = match rack_zones.get(&rack.id) {
                Some((RoomKind::ServerHall, _)) => thermal::rack_intake_temperature(
                    self.thermal.cold_aisle_temp_c,
                    rack.exhaust_temp_c,
                    &rack.slots,
                    rack.airflow_blockage,
                ),
                Some((_, ambient)) => *ambient,
                None => self.thermal.room_temp_c,
            };
            rack.pdu_a.load_w = 0.0;
            rack.pdu_b.load_w = 0.0;
            for node in self.nodes.iter_mut().filter(|node| ids.contains(&node.id)) {
                let a = rack.pdu_a.active && node.psu_a.connected && node.psu_a.healthy;
                let b = rack.pdu_b.active && node.psu_b.connected && node.psu_b.healthy;
                let degraded = !(a && b);
                if degraded != node.bmc.power_degraded {
                    node.log(
                        self.tick,
                        if degraded {
                            "WARN: PSU redundancy lost"
                        } else {
                            "INFO: PSU redundancy restored"
                        },
                    );
                    node.bmc.power_degraded = degraded;
                }
                if !a && !b && node.power_state.is_powered() {
                    node.power_state = PowerState::Off;
                    node.log(self.tick, "ERROR: Power lost on both PSUs");
                }
                if node.power_state.is_powered() && node.cpu_temp_c >= SHUTDOWN_TEMP_C {
                    node.power_state = PowerState::ThermalShutdown;
                    node.log(self.tick, "CRITICAL: Thermal shutdown");
                }
                let requested = match node.role {
                    ServerRole::Compute => 42.0,
                    ServerRole::Database => 65.0,
                    ServerRole::StorageNas => 25.0,
                    ServerRole::GpuAi => 75.0,
                } + ((self.tick as f32 * 0.2 + node.id.0 as f32).sin() * 12.0);
                node.throttled =
                    node.power_state == PowerState::Running && node.cpu_temp_c >= THROTTLE_TEMP_C;
                node.cpu_load = if node.power_state == PowerState::Running {
                    requested.clamp(0.0, if node.throttled { 50.0 } else { 100.0 })
                } else {
                    0.0
                };
                node.power_w = match node.power_state {
                    PowerState::Running => 100.0 + node.cpu_load * 2.4,
                    PowerState::BootingPost(_) => 100.0,
                    _ => 0.0,
                };
                let fan_health = if node.fans.is_empty() {
                    0.0
                } else {
                    node.fans
                        .iter()
                        .map(|fan| fan.health.clamp(0.0, 1.0))
                        .sum::<f32>()
                        / node.fans.len() as f32
                };
                for fan in &mut node.fans {
                    fan.rpm = if node.power_state.is_powered() {
                        (4000.0 * fan.health.clamp(0.0, 1.0)) as u32
                    } else {
                        0
                    };
                }
                node.cpu_temp_c = thermal::cpu_temperature(
                    node.cpu_temp_c,
                    rack.intake_temp_c,
                    node.power_w,
                    fan_health,
                );
                if node.power_state.is_powered() && node.cpu_temp_c >= SHUTDOWN_TEMP_C {
                    node.power_state = PowerState::ThermalShutdown;
                    node.log(self.tick, "CRITICAL: Thermal shutdown");
                    node.power_w = 0.0;
                    node.cpu_load = 0.0;
                    node.throttled = false;
                    for fan in &mut node.fans {
                        fan.rpm = 0;
                    }
                } else if node.power_state == PowerState::Running {
                    node.throttled = node.cpu_temp_c >= THROTTLE_TEMP_C;
                    node.cpu_load = requested.clamp(0.0, if node.throttled { 50.0 } else { 100.0 });
                    node.power_w = 100.0 + node.cpu_load * 2.4;
                }
                let hot = node.cpu_temp_c >= WARNING_TEMP_C;
                if hot != node.bmc.warning_active {
                    node.log(
                        self.tick,
                        if hot {
                            "WARN: CPU temperature high"
                        } else {
                            "INFO: CPU temperature recovered"
                        },
                    );
                    node.bmc.warning_active = hot;
                }
                if let PowerState::BootingPost(remaining) = node.power_state {
                    if remaining <= 1 {
                        node.power_state = PowerState::Running;
                        node.log(self.tick, "INFO: POST complete");
                    } else {
                        node.power_state = PowerState::BootingPost(remaining - 1);
                    }
                }
                let supplies = u8::from(a) + u8::from(b);
                if supplies > 0 {
                    let share = node.power_w / f32::from(supplies);
                    if a {
                        rack.pdu_a.load_w += share;
                    }
                    if b {
                        rack.pdu_b.load_w += share;
                    }
                }
            }
            let switch_ids: Vec<_> = rack
                .slots
                .iter()
                .filter_map(|slot| match slot {
                    RackSlot::Occupied {
                        device_id: DeviceId::Switch(id),
                        is_bottom_u: true,
                    } => Some(*id),
                    _ => None,
                })
                .collect();
            for switch in self
                .switches
                .iter()
                .filter(|switch| switch_ids.contains(&switch.id))
            {
                let count = u8::from(rack.pdu_a.active) + u8::from(rack.pdu_b.active);
                if count > 0 {
                    let share = switch.power_draw_watts.max(0.0) / f32::from(count);
                    if rack.pdu_a.active {
                        rack.pdu_a.load_w += share;
                    }
                    if rack.pdu_b.active {
                        rack.pdu_b.load_w += share;
                    }
                }
            }
            rack.exhaust_temp_c = rack.intake_temp_c
                + (rack.pdu_a.load_w + rack.pdu_b.load_w)
                    * 0.006
                    * (1.0 + 2.0 * rack.airflow_blockage.clamp(0.0, 1.0));
        }
        self.thermal.update(
            &mut self.cooling_units,
            &mut self.racks,
            &hall_racks,
            &hall_cooling,
            &located_cooling,
        );
        self.update_network();
        self.update_customer_contracts();
        self.update_customer_economy();
    }

    pub fn try_move_player(&mut self, direction: Direction) {
        self.player.facing = direction;
        if let Some((x, y)) = direction.adjacent(self.player.x, self.player.y) {
            if self.floor.tile(x, y).is_some_and(Tile::is_walkable) {
                self.player.x = x;
                self.player.y = y;
            }
        }
    }

    pub fn place_rack_in_front_of_player(&mut self) -> Result<RackId, PlaceRackError> {
        let (x, y) = self
            .player
            .facing
            .adjacent(self.player.x, self.player.y)
            .ok_or(PlaceRackError::OutsideMap)?;
        let tile = self.floor.tile(x, y).ok_or(PlaceRackError::OutsideMap)?;
        if tile != Tile::Floor {
            return Err(PlaceRackError::NotFloor);
        }
        if self.player_gear.racks_in_inventory == 0 {
            return Err(PlaceRackError::NoRack);
        }
        let next = match self.racks.iter().map(|rack| rack.id.0).max() {
            Some(id) => id.checked_add(1).ok_or(PlaceRackError::NoRackId)?,
            None => 0,
        };
        let number = next.checked_add(1).ok_or(PlaceRackError::NoRackId)?;
        let id = RackId(next);
        self.racks
            .push(Rack::new(id, format!("RACK-{number:02}"), 42));
        self.floor.tiles[y * usize::from(self.floor.width) + x] = Tile::Rack(id);
        self.player_gear.racks_in_inventory -= 1;
        Ok(id)
    }

    pub fn interactable_in_front(&self) -> Option<RackId> {
        let (x, y) = self.player.facing.adjacent(self.player.x, self.player.y)?;
        match self.floor.tile(x, y)? {
            Tile::Rack(id) => Some(id),
            _ => None,
        }
    }

    pub fn customer_demarc_in_front(&self) -> bool {
        self.player
            .facing
            .adjacent(self.player.x, self.player.y)
            .and_then(|(x, y)| self.floor.tile(x, y))
            == Some(Tile::CustomerDemarc)
    }

    pub fn pickup_rack_in_front(&mut self) -> Result<(String, usize), PickupRackError> {
        let (x, y) = self
            .player
            .facing
            .adjacent(self.player.x, self.player.y)
            .ok_or(PickupRackError::NoRack)?;
        let Some(Tile::Rack(id)) = self.floor.tile(x, y) else {
            return Err(PickupRackError::NoRack);
        };
        let index = self
            .racks
            .iter()
            .position(|rack| rack.id == id)
            .ok_or(PickupRackError::MissingRack)?;
        let rack = &self.racks[index];
        if rack
            .slots
            .iter()
            .any(|slot| matches!(slot, RackSlot::Occupied { .. }))
        {
            return Err(PickupRackError::Occupied);
        }
        if self.cables.iter().any(|cable| {
            [cable.end_a, cable.end_b].iter().any(|port| {
                self.device_location(port.owner)
                    .is_some_and(|location| location.0 == Some(id))
            })
        }) {
            return Err(PickupRackError::ConnectedCable);
        }
        if self.cooling_units.iter().any(
            |unit| matches!(unit.unit_type, CoolingType::RearDoorHx { rack_id } if rack_id == id),
        ) {
            return Err(PickupRackError::CoolingAttached);
        }
        if self
            .floor
            .tiles
            .iter()
            .filter(|tile| **tile == Tile::Rack(id))
            .count()
            != 1
        {
            return Err(PickupRackError::DuplicateTile);
        }
        let count = self
            .player_gear
            .racks_in_inventory
            .checked_add(1)
            .ok_or(PickupRackError::InventoryFull)?;
        let panels = rack
            .slots
            .iter()
            .filter(|slot| matches!(slot, RackSlot::BlankingPanel))
            .count();
        let label = rack.label.clone();
        self.racks.remove(index);
        self.floor.tiles[y * usize::from(self.floor.width) + x] = Tile::Floor;
        self.player_gear.racks_in_inventory = count;
        self.player_gear
            .spare_parts
            .extend(std::iter::repeat_n(super::SparePart::BlankingPanel, panels));
        Ok((label, panels))
    }

    pub fn device_connected_ports(&self, device: DeviceId) -> Vec<String> {
        self.ports()
            .filter(|port| port.id.owner == device)
            .filter(|port| {
                port.connected_cable.is_some()
                    || self
                        .cables
                        .iter()
                        .any(|cable| cable.end_a == port.id || cable.end_b == port.id)
            })
            .map(|port| port.name.clone())
            .collect()
    }

    pub fn device_connected_cable_count(&self, device: DeviceId) -> usize {
        self.device_connected_ports(device).len()
    }

    pub fn unmount_device_from_rack(
        &mut self,
        rack_id: RackId,
        slot_index: usize,
    ) -> Result<DeviceId, UnmountError> {
        let rack_index = self
            .racks
            .iter()
            .position(|rack| rack.id == rack_id)
            .ok_or(UnmountError::MissingRack)?;
        let device = match self.racks[rack_index].slots.get(slot_index) {
            Some(RackSlot::Occupied { device_id, .. }) => *device_id,
            _ => return Err(UnmountError::NoDevice),
        };
        let hostname = match device {
            DeviceId::Server(id) => self
                .nodes
                .iter()
                .find(|node| node.id == id)
                .map(|node| node.hostname.clone()),
            DeviceId::Switch(id) => self
                .switches
                .iter()
                .find(|switch| switch.id == id)
                .map(|switch| switch.hostname.clone()),
            DeviceId::Customer(_) => Some("Kunddemarc".into()),
        }
        .ok_or(UnmountError::MissingDevice)?;
        let connected = self.device_connected_ports(device);
        if let Some(example) = connected.first() {
            return Err(UnmountError::CablesConnected {
                hostname,
                count: self.device_connected_cable_count(device),
                example: example.clone(),
            });
        }
        if let DeviceId::Server(id) = device {
            let powered = self
                .nodes
                .iter()
                .find(|node| node.id == id)
                .is_some_and(|node| {
                    matches!(
                        node.power_state,
                        PowerState::Running | PowerState::BootingPost(_)
                    )
                });
            if powered {
                return Err(UnmountError::ServerPowered(hostname));
            }
        }
        for slot in &mut self.racks[rack_index].slots {
            if matches!(slot, RackSlot::Occupied { device_id, .. } if *device_id == device) {
                *slot = RackSlot::Empty;
            }
        }
        match device {
            DeviceId::Server(id) => {
                let index = self.nodes.iter().position(|node| node.id == id);
                if let Some(index) = index {
                    let node = self.nodes.remove(index);
                    self.player_gear.loose_servers.push(node);
                }
            }
            DeviceId::Switch(id) => {
                let index = self.switches.iter().position(|switch| switch.id == id);
                if let Some(index) = index {
                    let switch = self.switches.remove(index);
                    self.player_gear.loose_switches.push(switch);
                }
            }
            DeviceId::Customer(_) => {}
        }
        self.update_network();
        Ok(device)
    }

    pub fn mount_device_in_rack(
        &mut self,
        rack_id: RackId,
        device: DeviceId,
        start_u: u8,
    ) -> Result<(), MountDeviceError> {
        let height = match device {
            DeviceId::Server(id) => self
                .player_gear
                .loose_servers
                .iter()
                .find(|node| node.id == id)
                .map(|node| node.u_height),
            DeviceId::Switch(id) => self
                .player_gear
                .loose_switches
                .iter()
                .find(|switch| switch.id == id)
                .map(|_| 1),
            DeviceId::Customer(_) => None,
        }
        .ok_or(MountDeviceError::NotInInventory)?;
        let duplicate = match device {
            DeviceId::Server(id) => self.nodes.iter().any(|node| node.id == id),
            DeviceId::Switch(id) => self.switches.iter().any(|switch| switch.id == id),
            DeviceId::Customer(_) => false,
        };
        if duplicate {
            return Err(MountDeviceError::DuplicateDevice);
        }
        self.can_mount_at(rack_id, start_u, height)?;
        self.racks
            .iter_mut()
            .find(|rack| rack.id == rack_id)
            .ok_or(MountDeviceError::MissingRack)?
            .mount(device, start_u, height)?;
        match device {
            DeviceId::Server(id) => {
                let index = self
                    .player_gear
                    .loose_servers
                    .iter()
                    .position(|node| node.id == id)
                    .expect("checked above");
                let mut node = self.player_gear.loose_servers.remove(index);
                node.power_state = PowerState::Off;
                node.cpu_load = 0.0;
                node.power_w = 0.0;
                node.throttled = false;
                self.nodes.push(node);
            }
            DeviceId::Switch(id) => {
                let index = self
                    .player_gear
                    .loose_switches
                    .iter()
                    .position(|switch| switch.id == id)
                    .expect("checked above");
                let switch = self.player_gear.loose_switches.remove(index);
                self.switches.push(switch);
            }
            DeviceId::Customer(_) => {}
        }
        self.update_network();
        Ok(())
    }

    pub fn cooling_in_front(&self) -> Option<CoolingId> {
        let (x, y) = self.player.facing.adjacent(self.player.x, self.player.y)?;
        match self.floor.tile(x, y)? {
            Tile::CracUnit(id) => Some(id),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rack_distance_estimate_bounds_actual_cable_length() {
        let mut world = WorldState::demo();
        let source = PortId {
            owner: DeviceId::Switch(SwitchId(0)),
            kind: PortKind::Switch(1),
        };
        let target = PortId {
            owner: DeviceId::Server(NodeId(2)),
            kind: PortKind::Nic(0),
        };
        world.disconnect_port(target).unwrap();
        let before = serde_json::to_value(&world).unwrap();
        let (min, max) = world
            .estimate_rack_distance_meters(source, RackId(1))
            .unwrap();
        let length = world
            .can_connect_ports(source, target, CableType::MmfOm4)
            .unwrap();
        assert!((min - 5.5).abs() < 0.0001);
        assert!(length >= min && length <= max);
        assert_eq!(
            world.rack_at_pos(10, 3).map(|rack| rack.id),
            Some(RackId(1))
        );
        assert_eq!(world.source_rack(source), Some(RackId(0)));
        assert_eq!(
            world.estimate_rack_distance_meters(source, RackId(999)),
            None
        );
        assert_eq!(serde_json::to_value(&world).unwrap(), before);
    }

    #[test]
    fn cables_reach_racks_beyond_original_map_width() {
        let mut world = WorldState::demo();
        let old = world.floor.clone();
        let mut expanded = FloorMap::new_empty(32, 16, ZoneInfo::server_hall());
        for y in 0..old.height {
            for x in 0..old.width {
                expanded.set_tile(x, y, old.tile_at(x, y).unwrap()).unwrap();
            }
        }
        expanded.set_tile(15, 3, Tile::Floor).unwrap();
        expanded.set_tile(29, 3, Tile::Rack(RackId(2))).unwrap();
        world.floor = expanded;
        let source = world.switches[0].ports[1].id;
        let target = world.nodes[3].nics[0].id;
        world.disconnect_port(target).unwrap();
        assert_eq!(world.rack_position(RackId(2)), Some((29, 3)));
        let distance = world
            .can_connect_ports(source, target, CableType::MmfOm4)
            .unwrap();
        let (min, max) = world
            .estimate_rack_distance_meters(source, RackId(2))
            .unwrap();
        assert!(distance >= min && distance <= max && distance > 20.0);
    }

    #[test]
    fn quick_cable_validation_is_pure_and_checks_topology_and_optics() {
        let mut world = WorldState::demo();
        let source = PortId {
            owner: DeviceId::Switch(SwitchId(0)),
            kind: PortKind::Switch(1),
        };
        let target = PortId {
            owner: DeviceId::Server(NodeId(0)),
            kind: PortKind::Nic(1),
        };
        let remote = PortId {
            owner: DeviceId::Server(NodeId(2)),
            kind: PortKind::Nic(0),
        };
        assert_eq!(
            world.can_connect_ports(source, target, CableType::MmfOm4),
            Err(CableError::PortOccupied)
        );
        world.disconnect_port(target).unwrap();
        world.disconnect_port(remote).unwrap();
        let before = serde_json::to_value(&world).unwrap();
        let om4 = world
            .can_connect_ports(source, target, CableType::MmfOm4)
            .unwrap();
        let dac = world
            .can_connect_ports(source, target, CableType::DacTwinax)
            .unwrap();
        assert!((om4 - (0.5 + 8.0 * 0.04445)).abs() < 0.0001);
        assert_eq!(om4, dac);
        assert_eq!(serde_json::to_value(&world).unwrap(), before);
        assert_eq!(
            world.can_connect_ports(source, remote, CableType::DacTwinax),
            Err(CableError::DacBetweenRacks)
        );
        let bmc = world.nodes[0].bmc.oob_port.id;
        world.disconnect_port(bmc).unwrap();
        assert_eq!(
            world.can_connect_ports(source, bmc, CableType::Cat6A),
            Err(CableError::InvalidTopology)
        );
        let oob = PortId {
            owner: DeviceId::Switch(SwitchId(5)),
            kind: PortKind::Switch(0),
        };
        assert_eq!(
            world.can_connect_ports(oob, target, CableType::Cat6A),
            Err(CableError::InvalidTopology)
        );
        world.nodes[0].nics[1].form_factor = PortFormFactor::Rj45;
        assert_eq!(
            world.can_connect_ports(source, target, CableType::MmfOm4),
            Err(CableError::IncompatiblePort)
        );
        world.nodes[0].nics[1].form_factor = PortFormFactor::Sfp28;
        world.nodes[0].nics[1].transceiver = None;
        assert_eq!(
            world.can_connect_ports(source, target, CableType::MmfOm4),
            Err(CableError::LinkMismatch(LinkError::MissingTransceiver))
        );
        assert_eq!(
            world.can_connect_ports(source, target, CableType::DacTwinax),
            Ok(dac)
        );
        world.nodes[0].nics[1].transceiver = world.switches[0].ports[1].transceiver.clone();
        assert_eq!(
            world.can_connect_ports(source, target, CableType::SmfOs2),
            Err(CableError::LinkMismatch(LinkError::MediaMismatch))
        );
    }

    #[test]
    fn customer_demarc_tile_contract_cables_and_economy() {
        let mut world = WorldState::demo();
        assert_eq!(world.floor.tile(1, 4), Some(Tile::CustomerDemarc));
        let cust = world.customer_demarc.as_ref().unwrap().ports[0].id;
        let leaf_port = PortId {
            owner: DeviceId::Switch(SwitchId(0)),
            kind: PortKind::Switch(1),
        };
        assert!(
            world
                .connect_ports(cust, leaf_port, CableType::DacTwinax, true)
                .is_err()
        );
        world
            .connect_ports(cust, leaf_port, CableType::MmfOm4, true)
            .unwrap();
        assert!(matches!(
            world.port(cust).unwrap().link_state,
            LinkState::Up { .. }
        ));
        world.tick();
        assert_eq!(world.contracts[0].status, ContractStatus::Active);
        assert!(world.last_revenue_per_tick > 0.0);
        let balance_before = world.balance;
        world.tick();
        assert!(world.balance < balance_before + world.last_revenue_per_tick);

        world.disconnect_port(cust).unwrap();
        world.tick();
        assert!(matches!(
            world.contracts[0].status,
            ContractStatus::Breached(_) | ContractStatus::PendingLink
        ));
    }

    #[test]
    fn customer_ports_update_independently_and_contract_selects_correct_port() {
        let mut world = WorldState::demo();
        let ports = &world.customer_demarc.as_ref().unwrap().ports;
        assert_eq!(
            ports
                .iter()
                .map(|port| port.name.as_str())
                .collect::<Vec<_>>(),
            ["cust0", "cust1", "cust-oob"]
        );
        let ids = ports
            .iter()
            .map(|port| port.id)
            .collect::<std::collections::HashSet<_>>();
        assert_eq!(ids.len(), 3);
        let cust1 = ports[1].id;
        let oob = ports[2].id;
        assert_eq!(world.contracts[0].customer_ip_cidr, "10.0.0.100/24");
        assert_eq!(world.contracts[0].gateway_ip.as_deref(), Some("10.0.0.254"));
        assert_eq!(world.contracts[0].required_vlan, 10);
        let ip = world.port_mut(cust1).unwrap().ip_config.as_mut().unwrap();
        ip.address = "10.0.0.101".into();
        ip.vlan = Some(10);
        let leaf = world.switches[0].ports[1].id;
        world
            .connect_ports(cust1, leaf, CableType::MmfOm4, true)
            .unwrap();
        world.port_mut(oob).unwrap().admin_up = false;
        world.update_network();
        assert!(matches!(
            world.port(cust1).unwrap().link_state,
            LinkState::Up { .. }
        ));
        assert_eq!(world.port(oob).unwrap().link_state, LinkState::DownAdmin);
        assert_eq!(
            world.customer_demarc.as_ref().unwrap().ports[0].link_state,
            LinkState::DownNoCable
        );
        world.update_customer_contracts();
        assert_eq!(world.contracts[0].status, ContractStatus::PendingLink);
        world.contracts[0].target_port_name = None;
        world.update_customer_contracts();
        assert_eq!(world.contracts[0].status, ContractStatus::Active);
        world.switches[0].ports[1].vlan_mode = Some(PortVlanMode::Access(20));
        world.update_customer_contracts();
        assert!(matches!(
            world.contracts[0].status,
            ContractStatus::Breached(_)
        ));
        world.switches[0].ports[1].vlan_mode = Some(PortVlanMode::Access(10));
        world.contracts[0].target_port_name = Some("cust1".into());
        world
            .port_mut(cust1)
            .unwrap()
            .ip_config
            .as_mut()
            .unwrap()
            .vlan = Some(20);
        world.update_customer_contracts();
        assert!(matches!(
            world.contracts[0].status,
            ContractStatus::Breached(_)
        ));
        world.customer_demarc = None;
        world.update_customer_contracts();
        assert_eq!(world.last_revenue_per_tick, 0.0);
    }

    #[test]
    fn customer_oob_can_connect_to_oob_switch() {
        let mut world = WorldState::demo();
        let customer = world.customer_demarc.as_ref().unwrap().ports[2].id;
        let target = world.switches[5].ports[0].id;
        world.disconnect_port(target).unwrap();
        assert!(
            world
                .can_connect_ports(customer, target, CableType::Cat6A)
                .is_ok()
        );
        world
            .connect_ports(customer, target, CableType::Cat6A, true)
            .unwrap();
        assert!(matches!(
            world.port(customer).unwrap().link_state,
            LinkState::Up { .. }
        ));
        let bmc = world.nodes[1].bmc.oob_port.id;
        world.port_mut(bmc).unwrap().ip_config = Some(IpConfig {
            address: "10.99.0.11".into(),
            cidr: 24,
            gateway: None,
            vlan: Some(99),
        });
        assert!(world.ping(customer, bmc).is_ok());
    }

    #[test]
    fn customer_can_ping_directly_connected_server() {
        let mut world = WorldState::demo();
        let customer = world.customer_demarc.as_ref().unwrap().ports[0].id;
        let server = world.nodes[0].nics[0].id;
        world.disconnect_port(server).unwrap();
        world
            .connect_ports(customer, server, CableType::MmfOm4, true)
            .unwrap();
        assert!(world.ping(customer, server).is_ok());
        world.update_customer_contracts();
        assert_eq!(world.contracts[0].status, ContractStatus::Active);
    }

    #[test]
    fn mount_loose_server_and_switch_and_reject_bad_positions() {
        let mut world = WorldState::demo();
        let server = DeviceId::Server(NodeId(4));
        let switch = DeviceId::Switch(SwitchId(6));
        world.mount_device_in_rack(RackId(1), server, 2).unwrap();
        world.mount_device_in_rack(RackId(1), switch, 3).unwrap();
        assert!(world.player_gear.loose_servers.is_empty());
        assert!(world.player_gear.loose_switches.is_empty());
        let rack = &world.racks[1];
        assert!(matches!(
            rack.slots[1],
            RackSlot::Occupied { device_id, is_bottom_u: true } if device_id == server
        ));
        assert!(
            matches!(rack.slots[2], RackSlot::Occupied { device_id, .. } if device_id == switch)
        );
        assert_eq!(
            world
                .nodes
                .iter()
                .find(|n| n.id == NodeId(4))
                .unwrap()
                .power_state,
            PowerState::Off
        );
        assert_eq!(
            world.mount_device_in_rack(RackId(1), server, 5),
            Err(MountDeviceError::NotInInventory)
        );
        let mut world = WorldState::demo();
        world.nodes[0].u_height = 2;
        let mut tall = world.nodes[0].clone();
        tall.id = NodeId(9);
        world.player_gear.loose_servers.push(tall);
        let tall = DeviceId::Server(NodeId(9));
        assert_eq!(
            world.mount_device_in_rack(RackId(1), tall, 42),
            Err(MountDeviceError::Rack(MountError::OutOfBounds))
        );
        assert_eq!(
            world.mount_device_in_rack(RackId(0), tall, 1),
            Err(MountDeviceError::Rack(MountError::Occupied))
        );
    }

    #[test]
    fn can_mount_at_checks_height_boundaries_and_overlaps_without_mutation() {
        let mut world = WorldState::demo();
        let empty_rack = RackId(1);
        world.racks[1].slots.fill(RackSlot::Empty);
        assert_eq!(world.can_mount_at(empty_rack, 42, 1), Ok(()));
        assert_eq!(world.can_mount_at(empty_rack, 41, 2), Ok(()));
        assert_eq!(
            world.can_mount_at(empty_rack, 42, 2),
            Err(MountDeviceError::Rack(MountError::OutOfBounds))
        );
        assert_eq!(
            world.can_mount_at(RackId(0), 1, 1),
            Err(MountDeviceError::Rack(MountError::Occupied))
        );
        assert!(
            world.racks[1]
                .slots
                .iter()
                .all(|slot| matches!(slot, RackSlot::Empty))
        );
    }

    #[test]
    fn unmount_requires_no_cables_and_server_off_then_preserves_state() {
        let mut world = WorldState::demo();
        let device = DeviceId::Server(NodeId(3));
        let slot = world.racks[2]
            .slots
            .iter()
            .position(|s| matches!(s, RackSlot::Occupied { device_id, .. } if *device_id == device))
            .unwrap();
        assert!(matches!(
            world.unmount_device_from_rack(RackId(2), slot),
            Err(UnmountError::CablesConnected { count: 2, .. })
        ));
        let nic = PortId {
            owner: device,
            kind: PortKind::Nic(0),
        };
        let bmc = PortId {
            owner: device,
            kind: PortKind::Bmc,
        };
        world.disconnect_port(nic).unwrap();
        let error = world.unmount_device_from_rack(RackId(2), slot).unwrap_err();
        assert!(
            matches!(error, UnmountError::CablesConnected { count: 1, ref example, .. } if example == "bmc0" || !example.is_empty())
        );
        world.disconnect_port(bmc).unwrap();
        assert_eq!(world.device_connected_cable_count(device), 0);
        world.nodes[3].power_state = PowerState::Running;
        assert!(matches!(
            world.unmount_device_from_rack(RackId(2), slot),
            Err(UnmountError::ServerPowered(_))
        ));
        world.nodes[3].power_state = PowerState::Off;
        world.nodes[3].hostname = "KEEP-ME".into();
        world.unmount_device_from_rack(RackId(2), slot).unwrap();
        assert!(world.nodes.iter().all(|node| node.id != NodeId(3)));
        assert!(
            world.racks[2].slots.iter().all(
                |s| !matches!(s, RackSlot::Occupied { device_id, .. } if *device_id == device)
            )
        );
        let kept = world.player_gear.loose_servers.last().unwrap();
        assert_eq!(kept.hostname, "KEEP-ME");
        assert!(kept.nics[0].ip_config.is_some());
        world.mount_device_in_rack(RackId(0), device, 10).unwrap();
        assert!(world.nodes.iter().any(|node| node.hostname == "KEEP-ME"));
    }

    #[test]
    fn unmount_switch_with_cable_is_denied() {
        let mut world = WorldState::demo();
        let slot = 41;
        assert!(matches!(
            world.unmount_device_from_rack(RackId(0), slot),
            Err(UnmountError::CablesConnected { .. })
        ));
        assert_eq!(
            world.unmount_device_from_rack(RackId(0), 5),
            Err(UnmountError::NoDevice)
        );
    }

    #[test]
    fn pickup_returns_rack_and_blanking_panels_and_allows_replacement() {
        let mut world = WorldState::demo();
        world.player.x = 4;
        world.player.y = 5;
        world.player.facing = Direction::South;
        let id = world.place_rack_in_front_of_player().unwrap();
        let panels = world.player_gear.count_blanking_panels();
        world
            .repair(id, 0, super::super::RepairAction::BlankingPanel(0))
            .unwrap();
        let (label, returned) = world.pickup_rack_in_front().unwrap();
        assert_eq!((label.as_str(), returned), ("RACK-04", 1));
        assert_eq!(world.player_gear.count_blanking_panels(), panels);
        assert_eq!(world.player_gear.racks_in_inventory, 3);
        assert!(world.racks.iter().all(|rack| rack.id != id));
        assert_eq!(world.floor.tile(4, 6), Some(Tile::Floor));
        let replacement = world.place_rack_in_front_of_player().unwrap();
        assert_eq!(world.floor.tile(4, 6), Some(Tile::Rack(replacement)));
        assert_eq!(world.player_gear.racks_in_inventory, 2);
        world.pickup_rack_in_front().unwrap();
        world.try_move_player(Direction::South);
        assert_eq!((world.player.x, world.player.y), (4, 6));
    }

    #[test]
    fn pickup_refuses_mounted_devices_cooling_and_full_inventory_atomically() {
        for device in [DeviceId::Server(NodeId(0)), DeviceId::Switch(SwitchId(0))] {
            let mut world = WorldState::demo();
            world.player.x = 4;
            world.player.y = 5;
            world.player.facing = Direction::South;
            let id = world.place_rack_in_front_of_player().unwrap();
            world.racks.iter_mut().find(|r| r.id == id).unwrap().slots[0] = RackSlot::Occupied {
                device_id: device,
                is_bottom_u: true,
            };
            let before = serde_json::to_value(&world).unwrap();
            assert_eq!(world.pickup_rack_in_front(), Err(PickupRackError::Occupied));
            assert_eq!(serde_json::to_value(&world).unwrap(), before);
        }
        let mut world = WorldState::demo();
        world.player.x = 4;
        world.player.y = 5;
        world.player.facing = Direction::South;
        let id = world.place_rack_in_front_of_player().unwrap();
        world.cooling_units.push(CoolingUnit::demo(
            CoolingId(2),
            CoolingType::RearDoorHx { rack_id: id },
        ));
        let before = serde_json::to_value(&world).unwrap();
        assert_eq!(
            world.pickup_rack_in_front(),
            Err(PickupRackError::CoolingAttached)
        );
        assert_eq!(serde_json::to_value(&world).unwrap(), before);
        world.cooling_units.pop();
        world.player_gear.racks_in_inventory = u32::MAX;
        let before = serde_json::to_value(&world).unwrap();
        assert_eq!(
            world.pickup_rack_in_front(),
            Err(PickupRackError::InventoryFull)
        );
        assert_eq!(serde_json::to_value(&world).unwrap(), before);
        world.player.x = 1;
        world.player.y = 1;
        world.player.facing = Direction::East;
        assert_eq!(world.pickup_rack_in_front(), Err(PickupRackError::NoRack));
    }

    #[test]
    fn demo_floor_has_no_rack_plot_tiles() {
        let world = WorldState::demo();
        for y in [2, 6, 10] {
            for x in [2, 3, 4, 5, 8, 9, 10, 11, 14, 15, 16, 17] {
                assert_eq!(world.floor.tile(x, y), Some(Tile::Floor));
            }
        }
        assert_eq!(world.floor.tile(5, 3), Some(Tile::Rack(RackId(0))));
        assert_eq!(world.floor.tile(10, 3), Some(Tile::Rack(RackId(1))));
        assert_eq!(world.floor.tile(15, 3), Some(Tile::Rack(RackId(2))));
        assert_eq!(world.floor.tile(2, 1), Some(Tile::CracUnit(CoolingId(0))));
        assert_eq!(world.floor.tile(17, 1), Some(Tile::CracUnit(CoolingId(1))));
    }

    #[test]
    fn rack_placement_creates_inspectable_empty_rack_and_consumes_one() {
        let mut world = WorldState::demo();
        world.player.x = 4;
        world.player.y = 5;
        world.player.facing = Direction::South;
        world.floor.tiles[6 * usize::from(world.floor.width) + 3] = Tile::Wall;
        world.floor.tiles[6 * usize::from(world.floor.width) + 5] = Tile::Wall;
        let id = world.place_rack_in_front_of_player().unwrap();
        assert_eq!(id, RackId(3));
        assert_eq!(world.floor.tile(4, 6), Some(Tile::Rack(id)));
        assert_eq!(world.interactable_in_front(), Some(id));
        assert_eq!(world.player_gear.racks_in_inventory, 2);
        let rack = world.racks.iter().find(|r| r.id == id).unwrap();
        assert_eq!(rack.label, "RACK-04");
        assert_eq!(rack.slots.len(), 42);
        assert!(
            rack.slots
                .iter()
                .all(|slot| matches!(slot, RackSlot::Empty))
        );
        assert!(rack.pdu_a.active && rack.pdu_b.active);
        world.try_move_player(Direction::South);
        assert_eq!((world.player.x, world.player.y), (4, 5));
        world.tick();
        assert!(world.racks.iter().any(|r| r.id == id));
        assert!(
            world
                .repair_options(id, 0)
                .iter()
                .any(|action| matches!(action, super::super::RepairAction::BlankingPanel(_)))
        );
    }

    #[test]
    fn rack_placement_rejects_blocked_targets_without_mutation() {
        let mut world = WorldState::demo();
        for (x, y, facing, expected) in [
            (0, 0, Direction::West, PlaceRackError::OutsideMap),
            (4, 3, Direction::East, PlaceRackError::NotFloor),
            (1, 1, Direction::East, PlaceRackError::NotFloor),
            (1, 1, Direction::North, PlaceRackError::NotFloor),
            (2, 4, Direction::West, PlaceRackError::NotFloor),
        ] {
            world.player.x = x;
            world.player.y = y;
            world.player.facing = facing;
            let before = serde_json::to_value(&world).unwrap();
            assert_eq!(world.place_rack_in_front_of_player(), Err(expected));
            assert_eq!(serde_json::to_value(&world).unwrap(), before);
        }
        world.player.x = 4;
        world.player.y = 5;
        world.player.facing = Direction::South;
        world.player_gear.racks_in_inventory = 0;
        let before = serde_json::to_value(&world).unwrap();
        assert_eq!(
            world.place_rack_in_front_of_player(),
            Err(PlaceRackError::NoRack)
        );
        assert_eq!(serde_json::to_value(&world).unwrap(), before);
    }

    #[test]
    fn floor_is_walkable_and_customer_demarc_is_blocked() {
        let mut world = WorldState::demo();
        world.player.x = 2;
        world.player.y = 5;
        world.try_move_player(Direction::South);
        assert_eq!(
            world.floor.tile(world.player.x, world.player.y),
            Some(Tile::Floor)
        );
        world.player.x = 2;
        world.player.y = 4;
        world.try_move_player(Direction::West);
        assert_eq!((world.player.x, world.player.y), (2, 4));
    }

    fn nic(id: usize) -> PortId {
        PortId {
            owner: DeviceId::Server(NodeId(id)),
            kind: PortKind::Nic(0),
        }
    }

    #[test]
    fn fiber_cleaning_mismatch_admin_and_power_update_both_ends() {
        let mut world = WorldState::demo();
        let (a, b) = (nic(0), nic(1));
        assert_eq!(world.port(a).unwrap().link_state, LinkState::DownDirtyFiber);
        assert_eq!(world.port(b).unwrap().link_state, LinkState::DownDirtyFiber);
        world.clean_fiber(a).unwrap();
        for id in [a, b] {
            assert_eq!(
                world.port(id).unwrap().link_state,
                LinkState::Up { speed_gbps: 25 }
            );
        }
        world.nodes[1].nics[0]
            .transceiver
            .as_mut()
            .unwrap()
            .media_support = super::super::network::FiberMode::SingleMode;
        world.tick();
        for id in [a, b] {
            assert_eq!(
                world.port(id).unwrap().link_state,
                LinkState::DownMismatch(LinkError::MediaMismatch)
            );
        }
        world.nodes[1].nics[0].transceiver = None;
        world.update_network();
        assert_eq!(
            world.port(a).unwrap().link_state,
            LinkState::DownMismatch(LinkError::MissingTransceiver)
        );
        world.toggle_port_admin(a).unwrap();
        assert_eq!(world.port(a).unwrap().link_state, LinkState::DownAdmin);
        assert_eq!(world.port(b).unwrap().link_state, LinkState::DownPeerAdmin);
        world.toggle_port_admin(a).unwrap();
        world.toggle_server_power(RackId(0), 0);
        assert_eq!(world.port(a).unwrap().link_state, LinkState::DownPower);
        assert_eq!(world.port(b).unwrap().link_state, LinkState::DownPower);
    }

    #[test]
    fn connection_errors_are_atomic_and_lengths_use_positions() {
        let mut world = WorldState::demo();
        let (a, b) = (nic(0), nic(1));
        assert_eq!(
            world.connect_ports(a, b, CableType::MmfOm4, true),
            Err(CableError::PortOccupied)
        );
        assert_eq!(
            world.connect_ports(a, a, CableType::MmfOm4, true),
            Err(CableError::SamePort)
        );
        world.disconnect_port(a).unwrap();
        world.disconnect_port(nic(2)).unwrap();
        assert_eq!(world.port(b).unwrap().link_state, LinkState::DownNoCable);
        assert_eq!(
            world.connect_ports(a, nic(2), CableType::DacTwinax, true),
            Err(CableError::DacBetweenRacks)
        );
        assert_eq!(
            world.connect_ports(a, nic(99), CableType::MmfOm4, true),
            Err(CableError::PortNotFound)
        );
        assert_eq!(world.port(a).unwrap().connected_cable, None);
        assert_eq!(world.port(nic(2)).unwrap().connected_cable, None);
        let id = world
            .connect_ports(a, b, CableType::DacTwinax, true)
            .unwrap();
        let cable = world.cables.iter().find(|cable| cable.id == id).unwrap();
        assert!((cable.length_meters - (0.5 + 4.0 * 0.04445)).abs() < 0.0001);
        assert_eq!(
            world.port(a).unwrap().link_state,
            LinkState::Up { speed_gbps: 25 }
        );
        assert_eq!(world.clean_fiber(a), Err(CableError::NotFiber));
    }

    #[test]
    fn messy_cables_affect_each_rack_once_and_are_reversible() {
        let mut world = WorldState::demo();
        let a = nic(0);
        world.toggle_cable_routing(a).unwrap();
        assert!((world.racks[0].airflow_blockage - 0.1).abs() < 0.0001);
        world.tick();
        world.tick();
        assert!((world.racks[0].airflow_blockage - 0.1).abs() < 0.0001);
        world.toggle_cable_routing(a).unwrap();
        assert_eq!(world.racks[0].airflow_blockage, 0.0);
        world.disconnect_port(a).unwrap();
        world.disconnect_port(nic(2)).unwrap();
        world
            .connect_ports(a, nic(2), CableType::MmfOm4, false)
            .unwrap();
        assert!((world.racks[0].airflow_blockage - 0.1).abs() < 0.0001);
        assert!((world.racks[1].airflow_blockage - 0.1).abs() < 0.0001);
        world.disconnect_port(nic(2)).unwrap();
        assert_eq!(world.racks[0].airflow_blockage, 0.0);
        assert_eq!(world.racks[1].airflow_blockage, 0.0);
    }

    #[test]
    fn cable_blockage_affects_thermal_tick_and_survives_serialization() {
        let mut clear = WorldState::demo();
        clear.racks[0].exhaust_temp_c = 60.0;
        let mut messy = clear.clone();
        messy.toggle_cable_routing(nic(0)).unwrap();
        let json = serde_json::to_string(&messy).unwrap();
        let mut restored: WorldState = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.cables[0].end_a, nic(0));
        assert_eq!(
            restored.port(nic(1)).unwrap().link_state,
            LinkState::DownDirtyFiber
        );
        clear.tick();
        restored.tick();
        assert!(restored.racks[0].intake_temp_c > clear.racks[0].intake_temp_c);
        restored.disconnect_port(nic(0)).unwrap();
        let expected = restored.next_cable_id;
        let id = restored
            .connect_ports(nic(0), nic(1), CableType::DacTwinax, true)
            .unwrap();
        assert_eq!(id, CableId(expected));
    }

    #[test]
    fn fiber_threshold_and_bmc_standby_power_are_enforced() {
        let mut world = WorldState::demo();
        world.cables[0].contamination = 0.3;
        world.update_network();
        assert_eq!(
            world.port(nic(0)).unwrap().link_state,
            LinkState::Up { speed_gbps: 25 }
        );
        world.cables[0].contamination = 0.301;
        world.update_network();
        assert_eq!(
            world.port(nic(1)).unwrap().link_state,
            LinkState::DownDirtyFiber
        );
        world.cables[0].contamination = f32::NAN;
        world.update_network();
        assert!(matches!(
            world.port(nic(0)).unwrap().link_state,
            LinkState::DownMismatch(LinkError::Physical(_))
        ));

        let a = PortId {
            owner: DeviceId::Server(NodeId(0)),
            kind: PortKind::Bmc,
        };
        let b = PortId {
            owner: DeviceId::Server(NodeId(1)),
            kind: PortKind::Bmc,
        };
        world.disconnect_port(a).unwrap();
        world.disconnect_port(b).unwrap();
        world.connect_ports(a, b, CableType::Cat6A, true).unwrap();
        world.toggle_server_power(RackId(0), 0);
        assert_eq!(
            world.port(a).unwrap().link_state,
            LinkState::Up { speed_gbps: 10 }
        );
        world.racks[0].pdu_a.active = false;
        world.racks[0].pdu_b.active = false;
        world.update_network();
        assert_eq!(world.port(a).unwrap().link_state, LinkState::DownPower);
        assert_eq!(world.port(b).unwrap().link_state, LinkState::DownPower);
    }

    #[test]
    fn movement_obeys_collisions_and_keeps_facing() {
        let mut world = WorldState::demo();
        world.try_move_player(Direction::East);
        assert_eq!((world.player.x, world.player.y), (4, 3));
        assert_eq!(world.player.facing, Direction::East);
        assert_eq!(world.interactable_in_front(), Some(RackId(0)));
        world.try_move_player(Direction::South);
        assert_eq!((world.player.x, world.player.y), (4, 4));
        assert_eq!(world.interactable_in_front(), None);
        world.player.x = 1;
        world.player.y = 1;
        world.try_move_player(Direction::North);
        assert_eq!((world.player.x, world.player.y), (1, 1));
        world.try_move_player(Direction::East);
        assert_eq!((world.player.x, world.player.y), (1, 1));
        world.player.x = 0;
        world.try_move_player(Direction::West);
        assert_eq!((world.player.x, world.player.y), (0, 1));
    }

    #[test]
    fn tick_updates_load_power_temperature_and_pdu_totals() {
        let mut world = WorldState::demo();
        world.nodes[0].cpu_temp_c = 22.0;
        world.tick();
        let first = (
            world.nodes[0].cpu_load,
            world.nodes[0].power_w,
            world.nodes[0].cpu_temp_c,
        );
        assert!(first.0 > 0.0 && first.1 > 0.0 && first.2 > 22.0);
        assert!(world.racks[0].exhaust_temp_c > world.racks[0].intake_temp_c);
        assert!(
            (world.racks[0].pdu_a.load_w + world.racks[0].pdu_b.load_w
                - world.nodes[0].power_w
                - world.nodes[1].power_w
                - world.switches[0].power_draw_watts
                - world.switches[3].power_draw_watts)
                .abs()
                < 0.01
        );
        world.tick();
        assert!(world.nodes[0].cpu_load > first.0);
        assert!(world.nodes[0].power_w > first.1);
        assert!(world.nodes[0].cpu_temp_c > first.2);
        assert_eq!(world.tick, 2);
    }

    #[test]
    fn switches_draw_power_without_servers_and_stop_with_both_pdus_down() {
        let mut world = WorldState::demo();
        for slot in &mut world.racks[2].slots {
            if matches!(
                slot,
                RackSlot::Occupied {
                    device_id: DeviceId::Server(_),
                    ..
                }
            ) {
                *slot = RackSlot::Empty;
            }
        }
        world.tick();
        assert_eq!(
            world.racks[2].pdu_a.load_w + world.racks[2].pdu_b.load_w,
            200.0
        );
        assert!(world.racks[2].exhaust_temp_c > world.racks[2].intake_temp_c);
        world.racks[2].pdu_a.active = false;
        world.racks[2].pdu_b.active = false;
        world.tick();
        assert_eq!(
            world.racks[2].pdu_a.load_w + world.racks[2].pdu_b.load_w,
            0.0
        );
        assert_eq!(world.switches[2].ports[2].link_state, LinkState::DownPower);
    }

    #[test]
    fn mount_validates_multi_u_space_and_boundaries() {
        let mut rack = Rack::new(RackId(0), "test".into(), 42);
        rack.mount(DeviceId::Server(NodeId(0)), 1, 2).unwrap();
        rack.mount(DeviceId::Server(NodeId(1)), 39, 4).unwrap();
        assert!(matches!(
            rack.slots[0],
            RackSlot::Occupied {
                is_bottom_u: true,
                ..
            }
        ));
        assert!(matches!(
            rack.slots[1],
            RackSlot::Occupied {
                is_bottom_u: false,
                ..
            }
        ));
        assert!(matches!(
            rack.slots[41],
            RackSlot::Occupied {
                is_bottom_u: false,
                ..
            }
        ));
        assert_eq!(
            rack.mount(DeviceId::Server(NodeId(2)), 2, 2),
            Err(MountError::Occupied)
        );
        assert_eq!(
            rack.mount(DeviceId::Server(NodeId(2)), 42, 2),
            Err(MountError::OutOfBounds)
        );
        assert_eq!(
            rack.mount(DeviceId::Server(NodeId(2)), 0, 1),
            Err(MountError::OutOfBounds)
        );
        assert_eq!(
            rack.mount(DeviceId::Server(NodeId(0)), 10, 1),
            Err(MountError::AlreadyMounted)
        );
    }

    #[test]
    fn power_redundancy_and_post_keep_sel_events() {
        let mut world = WorldState::demo();
        world.racks[0].pdu_a.active = false;
        world.tick();
        assert_eq!(world.nodes[0].power_state, PowerState::Running);
        assert_eq!(world.racks[0].pdu_a.load_w, 0.0);
        assert!(world.racks[0].pdu_b.load_w > 0.0);
        world.racks[0].pdu_b.active = false;
        world.tick();
        assert_eq!(world.nodes[0].power_state, PowerState::Off);
        assert!(
            world.nodes[0]
                .bmc
                .sel
                .iter()
                .any(|event| event.message.contains("Power lost"))
        );
        world.toggle_server_power(RackId(0), 0);
        assert_eq!(world.nodes[0].power_state, PowerState::Off);
        world.racks[0].pdu_a.active = true;
        world.toggle_server_power(RackId(0), 0);
        assert_eq!(world.nodes[0].power_state, PowerState::BootingPost(3));
        for _ in 0..3 {
            world.tick();
        }
        assert_eq!(world.nodes[0].power_state, PowerState::Running);
        assert!(
            world.nodes[0]
                .bmc
                .sel
                .iter()
                .any(|event| event.message.contains("Power lost"))
        );
    }

    #[test]
    fn heat_throttles_and_critically_shuts_down_once() {
        let mut world = WorldState::demo();
        world.nodes[0].cpu_temp_c = 71.0;
        for fan in &mut world.nodes[0].fans {
            fan.health = 0.35;
        }

        world.tick();
        assert!(world.nodes[0].power_w > 0.0);
        assert!(world.nodes[0].cpu_temp_c > 71.0);
        assert!(world.nodes[0].throttled);
        for _ in 0..30 {
            world.tick();
        }
        assert_eq!(world.nodes[0].power_state, PowerState::ThermalShutdown);
        assert_eq!(world.nodes[0].power_w, 0.0);
        assert_eq!(
            world.nodes[0]
                .bmc
                .sel
                .iter()
                .filter(|event| event.message.contains("Thermal shutdown"))
                .count(),
            1
        );
        assert!(
            world.nodes[0]
                .bmc
                .sel
                .iter()
                .any(|event| event.message.contains("temperature high"))
        );
    }

    #[test]
    fn throttling_applies_when_temperature_crosses_threshold() {
        let mut world = WorldState::demo();
        world.nodes[1].cpu_temp_c = 69.0;
        for fan in &mut world.nodes[1].fans {
            fan.health = 0.8;
        }
        world.tick();
        assert!(world.nodes[1].cpu_temp_c >= THROTTLE_TEMP_C);
        assert_eq!(world.nodes[1].power_state, PowerState::Running);
        assert!(world.nodes[1].throttled);
        assert!(world.nodes[1].cpu_load <= 50.0);
    }

    #[test]
    fn player_slots_and_cooling_survive_serialization() {
        let mut world = WorldState::demo();
        world.cooling_units[1].target_supply_temp_c = 17.0;
        world.cooling_units[1].filter_clog_pct = 42.0;
        world.tick();
        let json = serde_json::to_string(&world).unwrap();
        let restored: WorldState = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.interactable_in_front(), Some(RackId(0)));
        assert_eq!(restored.rack_nodes(RackId(0)).len(), 2);
        assert_eq!(restored.racks[0].slots.len(), 42);
        assert_eq!(
            restored.floor.tile(17, 1),
            Some(Tile::CracUnit(CoolingId(1)))
        );
        assert_eq!(restored.cooling_units[1].target_supply_temp_c, 17.0);
        assert_eq!(
            restored.cooling_units[1].filter_clog_pct,
            world.cooling_units[1].filter_clog_pct
        );
        assert_eq!(restored.thermal.pue(), world.thermal.pue());
    }
}
