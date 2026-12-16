use serde::{Deserialize, Serialize};
use thiserror::Error;

use std::net::Ipv4Addr;

use super::cables::CableType;
use super::world::{CableId, DeviceId, SwitchId, WorldState};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PortKind {
    Bmc,
    Nic(u16),
    Switch(u16),
    Customer(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PortId {
    pub owner: DeviceId,
    pub kind: PortKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SwitchTier {
    LeafToR,
    Spine,
    OobManagement,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub enum PortVlanMode {
    Access(u16),
    Trunk(Vec<u16>),
}

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum SwitchVlanError {
    #[error("VLAN måste vara 1–4094")]
    InvalidVlan,
    #[error("VLAN {0} finns redan på switchen")]
    DuplicateVlan(u16),
    #[error("VLAN {0} finns inte på switchen")]
    VlanMissing(u16),
    #[error("switchen eller porten finns inte")]
    NotFound,
}

#[derive(Debug, Clone)]
pub struct SwitchPortConnectionInfo {
    pub port_name: String,
    pub form_factor: PortFormFactor,
    pub admin_up: bool,
    pub link_state: LinkState,
    pub transceiver_model: Option<String>,
    pub vlan_mode: Option<PortVlanMode>,
    pub cable_type: Option<CableType>,
    pub length_meters: Option<f32>,
    pub contamination: Option<f32>,
    pub is_neatly_routed: Option<bool>,
    pub peer_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkSwitch {
    pub id: SwitchId,
    pub hostname: String,
    pub tier: SwitchTier,
    pub mgmt_ip: Option<Ipv4Addr>,
    pub bgp_asn: Option<u32>,
    pub vlans: Vec<u16>,
    pub ports: Vec<NetworkPort>,
    pub power_draw_watts: f32,
}

impl NetworkSwitch {
    pub fn demo(id: SwitchId, tier: SwitchTier, hostname: String, ports: usize) -> Self {
        let form = if tier == SwitchTier::OobManagement {
            PortFormFactor::Rj45
        } else {
            PortFormFactor::Sfp28
        };
        Self {
            id,
            hostname,
            tier,
            mgmt_ip: (tier == SwitchTier::OobManagement).then_some(Ipv4Addr::new(192, 168, 10, 1)),
            bgp_asn: match tier {
                SwitchTier::LeafToR => Some(65001 + id.0 as u32),
                SwitchTier::Spine => Some(65100 + id.0 as u32),
                SwitchTier::OobManagement => None,
            },
            vlans: if tier == SwitchTier::OobManagement {
                vec![99]
            } else {
                vec![10]
            },
            ports: (0..ports)
                .map(|index| {
                    NetworkPort::demo(
                        PortId {
                            owner: DeviceId::Switch(id),
                            kind: PortKind::Switch(index as u16),
                        },
                        &format!("sw{index}"),
                        form,
                    )
                })
                .collect(),
            power_draw_watts: if tier == SwitchTier::Spine {
                180.0
            } else {
                100.0
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PortFormFactor {
    Rj45,
    Sfp28,
    Qsfp28,
    QsfpDd,
}

impl std::fmt::Display for PortFormFactor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Rj45 => "RJ45",
            Self::Sfp28 => "SFP28",
            Self::Qsfp28 => "QSFP28",
            Self::QsfpDd => "QSFP-DD",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FiberMode {
    SingleMode,
    MultiMode,
    Copper,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transceiver {
    pub model: String,
    pub media_support: FiberMode,
    pub wavelength_nm: u16,
    pub tx_power_dbm: f32,
    pub speed_gbps: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IpConfig {
    pub address: String,
    pub cidr: u8,
    pub gateway: Option<String>,
    pub vlan: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error, Serialize, Deserialize)]
pub enum LinkError {
    #[error("transceiver saknas")]
    MissingTransceiver,
    #[error("transceiverns media passar inte kabeln")]
    MediaMismatch,
    #[error("transceivrarna har olika våglängd eller hastighet")]
    OpticsMismatch,
    #[error("portarnas hastighet eller formfaktor matchar inte")]
    PortMismatch,
    #[error("kabelreferensen eller motparten saknas")]
    BrokenConnection,
    #[error("{0}")]
    Physical(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkState {
    DownNoCable,
    DownAdmin,
    DownPeerAdmin,
    DownPower,
    DownMismatch(LinkError),
    DownDirtyFiber,
    Up { speed_gbps: u32 },
}

impl std::fmt::Display for LinkState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::DownNoCable => f.write_str("DOWN: ingen kabel"),
            Self::DownAdmin => f.write_str("DOWN: administrativt"),
            Self::DownPeerAdmin => f.write_str("DOWN: motpart administrativt nere"),
            Self::DownPower => f.write_str("DOWN: enhet saknar ström"),
            Self::DownMismatch(error) => write!(f, "MISMATCH: {error}"),
            Self::DownDirtyFiber => f.write_str("DOWN: smutsig fiber"),
            Self::Up { speed_gbps } => write!(f, "UP: {speed_gbps} Gb/s"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkPort {
    pub id: PortId,
    pub name: String,
    pub form_factor: PortFormFactor,
    pub transceiver: Option<Transceiver>,
    pub connected_cable: Option<CableId>,
    pub ip_config: Option<IpConfig>,
    pub lacp_group: Option<u8>,
    pub admin_up: bool,
    pub link_state: LinkState,
    #[serde(default)]
    pub vlan_mode: Option<PortVlanMode>,
}

impl NetworkPort {
    pub fn demo(id: PortId, name: &str, form_factor: PortFormFactor) -> Self {
        Self {
            id,
            name: name.into(),
            form_factor,
            transceiver: if form_factor == PortFormFactor::Sfp28 {
                Some(Transceiver {
                    model: "25G-SR".into(),
                    media_support: FiberMode::MultiMode,
                    wavelength_nm: 850,
                    tx_power_dbm: -1.5,
                    speed_gbps: 25,
                })
            } else {
                None
            },
            connected_cable: None,
            ip_config: None,
            lacp_group: None,
            admin_up: true,
            link_state: LinkState::DownNoCable,
            vlan_mode: None,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PingError {
    #[error("porten finns inte")]
    PortNotFound,
    #[error("IP-konfiguration saknas eller är ogiltig")]
    InvalidIp,
    #[error("VLAN måste vara 1–4094")]
    InvalidVlan,
    #[error("IP-adressen används redan")]
    DuplicateIp,
    #[error("ändpunkternas VLAN matchar inte")]
    VlanMismatch,
    #[error("VLAN {0} saknas på switch {1}")]
    VlanMissing(u16, String),
    #[error("L1-länk saknas eller är nere: {0}")]
    LinkDown(String),
    #[error("ingen giltig leaf–spine-väg eller eBGP-grannskap")]
    NoRoute,
    #[error("destinationen är i ett annat subnät; gateway-routing stöds inte ännu")]
    GatewayNotModeled,
    #[error("produktions- och managementnätet är isolerade")]
    Isolated,
}

#[derive(Debug, Clone)]
pub struct PingResult {
    pub paths: Vec<Vec<SwitchId>>,
    pub selected: usize,
}

impl WorldState {
    pub fn add_switch_vlan(
        &mut self,
        switch_id: SwitchId,
        vlan_id: u16,
    ) -> Result<(), SwitchVlanError> {
        if !(1..=4094).contains(&vlan_id) {
            return Err(SwitchVlanError::InvalidVlan);
        }
        let switch = self
            .switches
            .iter_mut()
            .find(|switch| switch.id == switch_id)
            .ok_or(SwitchVlanError::NotFound)?;
        if switch.vlans.contains(&vlan_id) {
            return Err(SwitchVlanError::DuplicateVlan(vlan_id));
        }
        switch.vlans.push(vlan_id);
        switch.vlans.sort_unstable();
        Ok(())
    }

    pub fn remove_switch_vlan(
        &mut self,
        switch_id: SwitchId,
        vlan_id: u16,
    ) -> Result<(), SwitchVlanError> {
        if !(1..=4094).contains(&vlan_id) {
            return Err(SwitchVlanError::InvalidVlan);
        }
        let switch = self
            .switches
            .iter_mut()
            .find(|switch| switch.id == switch_id)
            .ok_or(SwitchVlanError::NotFound)?;
        let position = switch
            .vlans
            .iter()
            .position(|vlan| *vlan == vlan_id)
            .ok_or(SwitchVlanError::VlanMissing(vlan_id))?;
        switch.vlans.remove(position);
        for port in &mut switch.ports {
            match &mut port.vlan_mode {
                Some(PortVlanMode::Access(access_vlan)) if *access_vlan == vlan_id => {
                    port.vlan_mode = None;
                }
                Some(PortVlanMode::Trunk(vlans)) => vlans.retain(|vlan| *vlan != vlan_id),
                _ => {}
            }
        }
        Ok(())
    }

    pub fn set_switch_port_vlan(
        &mut self,
        switch_id: SwitchId,
        port_id: PortId,
        mode: PortVlanMode,
    ) -> Result<(), SwitchVlanError> {
        let vlan_ids: Vec<u16> = match &mode {
            PortVlanMode::Access(vlan) => vec![*vlan],
            PortVlanMode::Trunk(vlans) => vlans.clone(),
        };
        let switch = self
            .switches
            .iter_mut()
            .find(|switch| switch.id == switch_id)
            .ok_or(SwitchVlanError::NotFound)?;
        if vlan_ids.iter().any(|vlan| !switch.vlans.contains(vlan)) {
            return Err(SwitchVlanError::VlanMissing(
                vlan_ids
                    .iter()
                    .find(|vlan| !switch.vlans.contains(vlan))
                    .copied()
                    .unwrap_or(0),
            ));
        }
        let port = switch
            .ports
            .iter_mut()
            .find(|port| port.id == port_id)
            .ok_or(SwitchVlanError::NotFound)?;
        port.vlan_mode = Some(mode);
        Ok(())
    }

    pub fn switch_port_connection_info(
        &self,
        switch_id: SwitchId,
        port_id: PortId,
    ) -> Option<SwitchPortConnectionInfo> {
        let switch = self.switches.iter().find(|switch| switch.id == switch_id)?;
        let port = switch.ports.iter().find(|port| port.id == port_id)?;
        let cable = port
            .connected_cable
            .and_then(|cable_id| self.cables.iter().find(|cable| cable.id == cable_id));
        let peer_name = cable.and_then(|cable| {
            let peer_id = if cable.end_a == port_id {
                cable.end_b
            } else {
                cable.end_a
            };
            let peer_port = self.port(peer_id)?;
            let rack_label = self
                .racks
                .iter()
                .find(|rack| {
                    rack.slots.iter().any(|slot| match slot {
                        super::world::RackSlot::Occupied { device_id, .. } => match peer_id.owner {
                            DeviceId::Server(id) => {
                                matches!(device_id, DeviceId::Server(peer) if *peer == id)
                            }
                            DeviceId::Switch(id) => {
                                matches!(device_id, DeviceId::Switch(peer) if *peer == id)
                            }
                            DeviceId::Customer(_) => false,
                        },
                        _ => false,
                    })
                })
                .map(|rack| rack.label.as_str())
                .unwrap_or("RACK ?");
            let device_name = match peer_id.owner {
                DeviceId::Server(id) => self
                    .nodes
                    .iter()
                    .find(|node| node.id == id)
                    .map(|node| node.hostname.as_str())
                    .unwrap_or("Server"),
                DeviceId::Switch(id) => self
                    .switches
                    .iter()
                    .find(|switch| switch.id == id)
                    .map(|switch| switch.hostname.as_str())
                    .unwrap_or("Switch"),
                DeviceId::Customer(_) => "Kunddemarc",
            };
            Some(format!("{rack_label} • {device_name} ({})", peer_port.name))
        });
        Some(SwitchPortConnectionInfo {
            port_name: port.name.clone(),
            form_factor: port.form_factor,
            admin_up: port.admin_up,
            link_state: port.link_state.clone(),
            transceiver_model: port.transceiver.as_ref().map(|optic| optic.model.clone()),
            vlan_mode: port.vlan_mode.clone(),
            cable_type: cable.map(|cable| cable.cable_type),
            length_meters: cable.map(|cable| cable.length_meters),
            contamination: cable.map(|cable| cable.contamination),
            is_neatly_routed: cable.map(|cable| cable.is_neatly_routed),
            peer_name,
        })
    }

    pub fn configure_port_ip(&mut self, id: PortId, config: IpConfig) -> Result<(), PingError> {
        let address: Ipv4Addr = config.address.parse().map_err(|_| PingError::InvalidIp)?;
        if config.cidr > 32
            || config
                .gateway
                .as_ref()
                .is_some_and(|gateway| gateway.parse::<Ipv4Addr>().is_err())
        {
            return Err(PingError::InvalidIp);
        }
        if !matches!(config.vlan, Some(1..=4094)) {
            return Err(PingError::InvalidVlan);
        }
        if self.ports().any(|port| {
            port.id != id
                && port
                    .ip_config
                    .as_ref()
                    .is_some_and(|ip| ip.address.parse::<Ipv4Addr>().ok() == Some(address))
        }) || self
            .switches
            .iter()
            .any(|switch| switch.mgmt_ip == Some(address))
        {
            return Err(PingError::DuplicateIp);
        }
        let port = self.port_mut(id).ok_or(PingError::PortNotFound)?;
        port.ip_config = Some(config.clone());
        if let DeviceId::Server(node_id) = id.owner {
            if id.kind == PortKind::Bmc {
                if let Some(node) = self.nodes.iter_mut().find(|node| node.id == node_id) {
                    node.bmc.ip = config.address;
                }
            }
        }
        Ok(())
    }

    fn endpoint_ip(
        &self,
        id: PortId,
        other_vlan: Option<u16>,
    ) -> Result<(Ipv4Addr, u8, u16), PingError> {
        let port = self.port(id).ok_or(PingError::PortNotFound)?;
        if let Some(config) = &port.ip_config {
            let address = config.address.parse().map_err(|_| PingError::InvalidIp)?;
            let vlan = config
                .vlan
                .filter(|v| (1..=4094).contains(v))
                .ok_or(PingError::InvalidVlan)?;
            if config.cidr > 32
                || config
                    .gateway
                    .as_ref()
                    .is_some_and(|gateway| gateway.parse::<Ipv4Addr>().is_err())
            {
                return Err(PingError::InvalidIp);
            }
            return Ok((address, config.cidr, vlan));
        }
        if let DeviceId::Switch(id) = id.owner {
            let switch = self
                .switches
                .iter()
                .find(|switch| switch.id == id)
                .ok_or(PingError::PortNotFound)?;
            let ip = switch.mgmt_ip.ok_or(PingError::InvalidIp)?;
            return Ok((ip, 24, other_vlan.ok_or(PingError::InvalidVlan)?));
        }
        Err(PingError::InvalidIp)
    }

    fn linked_peer(&self, id: PortId) -> Result<PortId, PingError> {
        let port = self.port(id).ok_or(PingError::PortNotFound)?;
        if !matches!(port.link_state, LinkState::Up { .. }) {
            return Err(PingError::LinkDown(format!(
                "{}: {}",
                port.name, port.link_state
            )));
        }
        let cable = port
            .connected_cable
            .and_then(|id| self.cables.iter().find(|cable| cable.id == id))
            .ok_or_else(|| PingError::LinkDown("kabel saknas".into()))?;
        let peer = if cable.end_a == id {
            cable.end_b
        } else if cable.end_b == id {
            cable.end_a
        } else {
            return Err(PingError::LinkDown("felaktig kabelreferens".into()));
        };
        let other = self.port(peer).ok_or(PingError::PortNotFound)?;
        if other.connected_cable != Some(cable.id)
            || !matches!(other.link_state, LinkState::Up { .. })
        {
            return Err(PingError::LinkDown(format!(
                "{}: {}",
                other.name, other.link_state
            )));
        }
        Ok(peer)
    }

    fn switch_linked(&self, a: SwitchId, b: SwitchId) -> bool {
        self.switches
            .iter()
            .find(|switch| switch.id == a)
            .is_some_and(|switch| {
                switch.ports.iter().any(|port| {
                    self.linked_peer(port.id)
                        .is_ok_and(|peer| peer.owner == DeviceId::Switch(b))
                })
            })
    }

    pub fn ping(&self, source: PortId, target: PortId) -> Result<PingResult, PingError> {
        let source_port = self.port(source).ok_or(PingError::PortNotFound)?;
        let target_port = self.port(target).ok_or(PingError::PortNotFound)?;
        let hint = source_port
            .ip_config
            .as_ref()
            .and_then(|config| config.vlan)
            .or_else(|| {
                target_port
                    .ip_config
                    .as_ref()
                    .and_then(|config| config.vlan)
            });
        let (src_ip, src_cidr, vlan) = self.endpoint_ip(source, hint)?;
        let (dst_ip, dst_cidr, target_vlan) = self.endpoint_ip(target, Some(vlan))?;
        if vlan != target_vlan {
            return Err(PingError::VlanMismatch);
        }
        let mask = |cidr: u8| {
            if cidr == 0 {
                0
            } else {
                u32::MAX << (32 - cidr)
            }
        };
        if (u32::from(src_ip) & mask(src_cidr)) != (u32::from(dst_ip) & mask(src_cidr))
            || (u32::from(src_ip) & mask(dst_cidr)) != (u32::from(dst_ip) & mask(dst_cidr))
        {
            return Err(PingError::GatewayNotModeled);
        }
        if !self.port_powered(source) || !self.port_powered(target) {
            return Err(PingError::LinkDown("ändpunkt saknar ström".into()));
        }
        let endpoint_switch = |id: PortId| -> Result<Option<SwitchId>, PingError> {
            match id.owner {
                DeviceId::Switch(sid) => Ok(Some(sid)),
                DeviceId::Customer(_) => match self.linked_peer(id)?.owner {
                    DeviceId::Switch(sid) => Ok(Some(sid)),
                    DeviceId::Server(_) | DeviceId::Customer(_) => Ok(None),
                },
                DeviceId::Server(_) => match self.linked_peer(id)?.owner {
                    DeviceId::Switch(sid) => Ok(Some(sid)),
                    DeviceId::Server(_) | DeviceId::Customer(_) => Ok(None),
                },
            }
        };
        let a = endpoint_switch(source)?;
        let b = endpoint_switch(target)?;
        if a.is_none() && b.is_none() {
            if self.linked_peer(source)? == target
                && self.linked_peer(target)? == source
                && matches!(
                    (source.kind, target.kind),
                    (PortKind::Bmc, PortKind::Bmc)
                        | (PortKind::Nic(_), PortKind::Nic(_))
                        | (PortKind::Customer(_), PortKind::Nic(_) | PortKind::Bmc)
                        | (PortKind::Nic(_) | PortKind::Bmc, PortKind::Customer(_))
                )
            {
                return Ok(PingResult {
                    paths: vec![vec![]],
                    selected: 0,
                });
            }
            return Err(PingError::NoRoute);
        }
        let (a, b) = (a.ok_or(PingError::NoRoute)?, b.ok_or(PingError::NoRoute)?);
        let switch = |id| {
            self.switches
                .iter()
                .find(|switch| switch.id == id)
                .ok_or(PingError::NoRoute)
        };
        let (left, right) = (switch(a)?, switch(b)?);
        let expected = |id: PortId| match id.owner {
            DeviceId::Server(_) if id.kind == PortKind::Bmc => SwitchTier::OobManagement,
            DeviceId::Server(_) => SwitchTier::LeafToR,
            DeviceId::Switch(_) => SwitchTier::OobManagement,
            DeviceId::Customer(_) => {
                if self
                    .port(id)
                    .is_some_and(|port| port.form_factor == PortFormFactor::Rj45)
                {
                    SwitchTier::OobManagement
                } else {
                    SwitchTier::LeafToR
                }
            }
        };
        if left.tier != expected(source) || right.tier != expected(target) {
            return Err(PingError::Isolated);
        }
        for item in [left, right] {
            if !item.vlans.contains(&vlan) {
                return Err(PingError::VlanMissing(vlan, item.hostname.clone()));
            }
        }
        let port_allows_vlan = |switch: &NetworkSwitch, endpoint: PortId, vlan: u16| -> bool {
            let endpoint_peer = match endpoint.owner {
                DeviceId::Server(_) => self.linked_peer(endpoint).ok(),
                DeviceId::Switch(_) => Some(endpoint),
                DeviceId::Customer(_) => self.linked_peer(endpoint).ok(),
            };
            let Some(peer) = endpoint_peer else {
                return switch.vlans.contains(&vlan);
            };
            switch
                .ports
                .iter()
                .find(|port| port.id == peer)
                .map(|port| match &port.vlan_mode {
                    Some(PortVlanMode::Access(access)) => *access == vlan,
                    Some(PortVlanMode::Trunk(vlans)) => vlans.contains(&vlan),
                    None => switch.vlans.contains(&vlan),
                })
                .unwrap_or(switch.vlans.contains(&vlan))
        };
        if !port_allows_vlan(left, source, vlan) || !port_allows_vlan(right, target, vlan) {
            return Err(PingError::VlanMismatch);
        }
        if a == b {
            return Ok(PingResult {
                paths: vec![vec![a]],
                selected: 0,
            });
        }
        if left.tier != SwitchTier::LeafToR || right.tier != SwitchTier::LeafToR {
            return Err(PingError::Isolated);
        }
        let asn_valid = |a: &NetworkSwitch, b: &NetworkSwitch| matches!((a.bgp_asn, b.bgp_asn), (Some(x), Some(y)) if x > 0 && y > 0 && x != y);
        let mut paths = Vec::new();
        let mut physical_error = None;
        let mut vlan_error = None;
        let mut bgp_error = false;
        for spine in self
            .switches
            .iter()
            .filter(|switch| switch.tier == SwitchTier::Spine)
        {
            if !self.switch_linked(a, spine.id) || !self.switch_linked(spine.id, b) {
                physical_error = Some(PingError::LinkDown(format!(
                    "uplink via {} saknas eller är nere",
                    spine.hostname
                )));
                continue;
            }
            let uplink_allows_vlan = |leaf: &NetworkSwitch, spine_id: SwitchId| {
                leaf.ports.iter().any(|port| {
                    self.linked_peer(port.id)
                        .is_ok_and(|peer| peer.owner == DeviceId::Switch(spine_id))
                        && match &port.vlan_mode {
                            Some(PortVlanMode::Access(access)) => *access == vlan,
                            Some(PortVlanMode::Trunk(vlans)) => vlans.contains(&vlan),
                            None => leaf.vlans.contains(&vlan),
                        }
                })
            };
            if !uplink_allows_vlan(left, spine.id) || !uplink_allows_vlan(right, spine.id) {
                vlan_error = Some(PingError::VlanMismatch);
                continue;
            }
            if !spine.vlans.contains(&vlan) {
                vlan_error = Some(PingError::VlanMissing(vlan, spine.hostname.clone()));
                continue;
            }
            if asn_valid(left, spine) && asn_valid(right, spine) {
                paths.push(vec![a, spine.id, b]);
            } else {
                bgp_error = true;
            }
        }
        if paths.is_empty() {
            if bgp_error {
                return Err(PingError::NoRoute);
            }
            return Err(vlan_error.or(physical_error).unwrap_or(PingError::NoRoute));
        }
        let selected = ((u32::from(src_ip) ^ u32::from(dst_ip)) as usize) % paths.len();
        Ok(PingResult { paths, selected })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{CableError, CableType, PowerState, world::NodeId};

    fn node(id: usize, kind: PortKind) -> PortId {
        PortId {
            owner: DeviceId::Server(NodeId(id)),
            kind,
        }
    }

    fn switch(id: usize, port: u16) -> PortId {
        PortId {
            owner: DeviceId::Switch(SwitchId(id)),
            kind: PortKind::Switch(port),
        }
    }

    #[test]
    fn switch_vlan_add_remove_and_port_vlan_validation() {
        let mut world = WorldState::demo();
        assert!(world.add_switch_vlan(SwitchId(0), 0).is_err());
        assert!(world.add_switch_vlan(SwitchId(0), 5000).is_err());
        world.add_switch_vlan(SwitchId(0), 30).unwrap();
        assert_eq!(world.switches[0].vlans, vec![10, 20, 30]);
        world
            .set_switch_port_vlan(SwitchId(0), switch(0, 0), PortVlanMode::Access(30))
            .unwrap();
        assert_eq!(
            world.switches[0].ports[0].vlan_mode,
            Some(PortVlanMode::Access(30))
        );
        world
            .set_switch_port_vlan(SwitchId(0), switch(0, 2), PortVlanMode::Trunk(vec![10, 20]))
            .unwrap();
        assert!(
            world
                .set_switch_port_vlan(SwitchId(0), switch(0, 2), PortVlanMode::Trunk(vec![40]),)
                .is_err()
        );
        world.remove_switch_vlan(SwitchId(0), 30).unwrap();
        assert!(!world.switches[0].vlans.contains(&30));
        assert_eq!(world.switches[0].ports[0].vlan_mode, None);
    }

    #[test]
    fn network_port_deserializes_without_vlan_mode_and_connection_info_is_complete() {
        let world = WorldState::demo();
        let mut json =
            serde_json::to_value(world.port(node(0, PortKind::Nic(0))).unwrap()).unwrap();
        json.as_object_mut().unwrap().remove("vlan_mode");
        let port: NetworkPort = serde_json::from_value(json).unwrap();
        assert_eq!(port.vlan_mode, None);

        let info = world
            .switch_port_connection_info(SwitchId(0), switch(0, 0))
            .unwrap();
        assert_eq!(info.port_name, "sw0");
        assert!(info.peer_name.as_deref().unwrap().contains("NODE-"));
        assert!(info.cable_type.is_some());
        assert!(info.length_meters.is_some());
    }

    #[test]
    fn ping_respects_access_vlan_on_server_switch_port() {
        let mut world = WorldState::demo();
        let source = node(0, PortKind::Nic(1));
        let target = node(2, PortKind::Nic(0));
        world
            .set_switch_port_vlan(SwitchId(0), switch(0, 0), PortVlanMode::Access(20))
            .unwrap();
        assert!(matches!(
            world.ping(source, target),
            Err(PingError::VlanMismatch)
        ));
    }

    #[test]
    fn spine_rejects_direct_server_connection() {
        let mut world = WorldState::demo();
        let a = node(0, PortKind::Nic(0));
        let b = switch(3, 0);
        world.disconnect_port(a).unwrap();
        world.disconnect_port(b).unwrap();
        let count = world.cables.len();
        assert_eq!(
            world.connect_ports(a, b, CableType::MmfOm4, true),
            Err(CableError::InvalidTopology)
        );
        assert_eq!(world.cables.len(), count);
        assert_eq!(world.port(a).unwrap().connected_cable, None);
        assert_eq!(world.port(b).unwrap().connected_cable, None);
    }

    #[test]
    fn clos_uses_two_spines_and_fails_over_on_link_or_bgp_failure() {
        let mut world = WorldState::demo();
        let a = node(0, PortKind::Nic(1));
        let b = node(2, PortKind::Nic(0));
        let result = world.ping(a, b).unwrap();
        assert_eq!(result.selected, world.ping(a, b).unwrap().selected);
        assert_eq!(
            result.paths,
            vec![
                vec![SwitchId(0), SwitchId(3), SwitchId(1)],
                vec![SwitchId(0), SwitchId(4), SwitchId(1)]
            ]
        );
        world.toggle_port_admin(switch(3, 0)).unwrap();
        assert_eq!(
            world.ping(a, b).unwrap().paths,
            vec![vec![SwitchId(0), SwitchId(4), SwitchId(1)]]
        );
        assert_eq!(world.ping(a, b).unwrap().selected, 0);
        world.switches[4].bgp_asn = world.switches[0].bgp_asn;
        assert_eq!(world.ping(a, b).unwrap_err(), PingError::NoRoute);
        world.switches[4].bgp_asn = Some(65104);
        world.switches[1].vlans.clear();
        assert!(matches!(
            world.ping(a, b),
            Err(PingError::VlanMissing(10, _))
        ));
        world.switches[1].vlans.push(10);
        world.disconnect_port(b).unwrap();
        assert!(matches!(world.ping(a, b), Err(PingError::LinkDown(_))));
    }

    #[test]
    fn spine_vlan_and_both_broken_uplinks_report_specific_errors() {
        let mut world = WorldState::demo();
        let a = node(0, PortKind::Nic(1));
        let b = node(2, PortKind::Nic(0));
        world.switches[3].vlans.clear();
        world.switches[4].vlans.clear();
        assert!(matches!(
            world.ping(a, b),
            Err(PingError::VlanMissing(10, _))
        ));
        world.switches[3].vlans.push(10);
        world.switches[4].vlans.push(10);
        world.toggle_port_admin(switch(3, 0)).unwrap();
        world.toggle_port_admin(switch(4, 0)).unwrap();
        assert!(matches!(world.ping(a, b), Err(PingError::LinkDown(_))));
    }

    #[test]
    fn serialized_topology_preserves_routes() {
        let world = WorldState::demo();
        let a = node(0, PortKind::Nic(1));
        let b = node(2, PortKind::Nic(0));
        let before = world.ping(a, b).unwrap();
        let json = serde_json::to_string(&world).unwrap();
        let restored: WorldState = serde_json::from_str(&json).unwrap();
        let after = restored.ping(a, b).unwrap();
        assert_eq!(before.paths, after.paths);
        assert_eq!(before.selected, after.selected);
    }

    #[test]
    fn oob_reaches_powered_bmc_with_os_off_and_is_isolated() {
        let mut world = WorldState::demo();
        let a = node(0, PortKind::Bmc);
        let b = node(3, PortKind::Bmc);
        assert_eq!(world.nodes[3].power_state, PowerState::Off);
        assert_eq!(world.ping(a, b).unwrap().paths, vec![vec![SwitchId(5)]]);
        assert_eq!(
            world.ping(a, switch(5, 0)).unwrap().paths,
            vec![vec![SwitchId(5)]]
        );
        assert!(world.ping(a, node(0, PortKind::Nic(1))).is_err());
        world.racks[2].pdu_a.active = false;
        world.racks[2].pdu_b.active = false;
        world.update_network();
        assert!(matches!(world.ping(a, b), Err(PingError::LinkDown(_))));
    }

    #[test]
    fn ip_config_validation_is_atomic_and_vlan_is_enforced() {
        let mut world = WorldState::demo();
        let a = node(0, PortKind::Nic(1));
        let b = node(2, PortKind::Nic(0));
        let mut config = world.port(a).unwrap().ip_config.clone().unwrap();
        config.address = "not-ip".into();
        assert_eq!(
            world.configure_port_ip(a, config.clone()),
            Err(PingError::InvalidIp)
        );
        assert_eq!(
            world.port(a).unwrap().ip_config.as_ref().unwrap().address,
            "10.0.0.11"
        );
        config.address = "10.0.0.3".into();
        assert_eq!(
            world.configure_port_ip(a, config.clone()),
            Err(PingError::DuplicateIp)
        );
        config.address = "10.0.0.12".into();
        config.vlan = Some(4095);
        assert_eq!(
            world.configure_port_ip(a, config.clone()),
            Err(PingError::InvalidVlan)
        );
        config.vlan = Some(11);
        world.configure_port_ip(a, config).unwrap();
        assert_eq!(world.ping(a, b).unwrap_err(), PingError::VlanMismatch);
    }
}
