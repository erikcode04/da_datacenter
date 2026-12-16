use crossterm::event::{KeyCode, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

use crate::sim::{
    CableType, DeviceId, NetworkPort, PortId, RackId, RackSlot, SwitchId, WorldState,
};

pub const CABLE_TYPES: [CableType; 5] = [
    CableType::MmfOm4,
    CableType::DacTwinax,
    CableType::SmfOs2,
    CableType::Cat6A,
    CableType::MpoTrunk,
];

#[derive(Debug, Default)]
pub struct QuickCableHitboxes {
    pub rack_list: Option<Rect>,
    pub devices: Vec<(DeviceId, Rect)>,
    pub cable_list: Option<Rect>,
    pub cables: Vec<(usize, Rect)>,
    pub routing: Option<Rect>,
    pub ports: Vec<(PortId, Rect)>,
    pub previous_rack: Option<Rect>,
    pub next_rack: Option<Rect>,
    pub next_source: Option<Rect>,
    pub external_button: Option<Rect>,
    pub picker_map: Option<Rect>,
    pub picker_tiles: Vec<((usize, usize), Rect)>,
    pub picker_back: Option<Rect>,
}

#[derive(Debug)]
pub struct QuickCableState {
    pub source_port_id: PortId,
    pub target_rack_id: RackId,
    pub selected_device: Option<DeviceId>,
    pub selected_target_port_index: usize,
    pub selected_cable_index: usize,
    pub neatly_routed: bool,
    pub rack_scroll_offset: usize,
    pub cable_scroll_offset: usize,
    pub target_port_scroll_offset: usize,
    pub message: String,
    pub hitboxes: QuickCableHitboxes,
    pub external_picker_open: bool,
    pub external_picker_cursor: (usize, usize),
    pub external_picker_viewport: (usize, usize),
    pub external_picker_hovered_rack: Option<RackId>,
    pub external_picker_message: String,
}

pub fn device_ports(world: &WorldState, id: DeviceId) -> Vec<&NetworkPort> {
    match id {
        DeviceId::Server(id) => world
            .nodes
            .iter()
            .find(|node| node.id == id)
            .map(|node| {
                node.nics
                    .iter()
                    .chain(std::iter::once(&node.bmc.oob_port))
                    .collect()
            })
            .unwrap_or_default(),
        DeviceId::Switch(id) => world
            .switches
            .iter()
            .find(|switch| switch.id == id)
            .map(|switch| switch.ports.iter().collect())
            .unwrap_or_default(),
        DeviceId::Customer(_) => world
            .customer_demarc
            .iter()
            .flat_map(|demarc| demarc.ports.iter())
            .filter(|port| port.id.owner == id)
            .collect(),
    }
}

pub fn device_name(world: &WorldState, id: DeviceId) -> Option<&str> {
    match id {
        DeviceId::Server(id) => world
            .nodes
            .iter()
            .find(|node| node.id == id)
            .map(|node| node.hostname.as_str()),
        DeviceId::Switch(id) => world
            .switches
            .iter()
            .find(|switch| switch.id == id)
            .map(|switch| switch.hostname.as_str()),
        DeviceId::Customer(_) => world
            .customer_demarc
            .as_ref()
            .filter(|demarc| demarc.ports.iter().any(|port| port.id.owner == id))
            .map(|demarc| demarc.label.as_str()),
    }
}

fn rack_devices(world: &WorldState, rack_id: RackId) -> Vec<DeviceId> {
    world
        .racks
        .iter()
        .find(|rack| rack.id == rack_id)
        .map(|rack| {
            rack.slots
                .iter()
                .rev()
                .filter_map(|slot| match slot {
                    RackSlot::Occupied {
                        device_id,
                        is_bottom_u: true,
                    } => Some(*device_id),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

impl QuickCableState {
    pub fn new(world: &WorldState, rack_id: RackId, switch_id: SwitchId, source: PortId) -> Self {
        debug_assert_eq!(source.owner, DeviceId::Switch(switch_id));
        Self::from_port(world, rack_id, source)
    }

    pub fn from_port(world: &WorldState, rack_id: RackId, source: PortId) -> Self {
        let mut state = Self {
            source_port_id: source,
            target_rack_id: rack_id,
            selected_device: None,
            selected_target_port_index: 0,
            selected_cable_index: 0,
            neatly_routed: true,
            rack_scroll_offset: 0,
            cable_scroll_offset: 0,
            target_port_scroll_offset: 0,
            message: String::new(),
            hitboxes: QuickCableHitboxes::default(),
            external_picker_open: false,
            external_picker_cursor: (0, 0),
            external_picker_viewport: (0, 0),
            external_picker_hovered_rack: None,
            external_picker_message: String::new(),
        };
        state.select_initial_device(world);
        state
    }

    pub fn cable_type(&self) -> CableType {
        CABLE_TYPES[self.selected_cable_index]
    }

    fn select_initial_device(&mut self, world: &WorldState) {
        let devices = rack_devices(world, self.target_rack_id);
        self.selected_device = devices
            .iter()
            .copied()
            .find(|device| {
                *device != self.source_port_id.owner
                    && device_ports(world, *device).iter().any(|port| {
                        world
                            .can_connect_ports(self.source_port_id, port.id, self.cable_type())
                            .is_ok()
                    })
            })
            .or_else(|| {
                devices.iter().copied().find(|device| {
                    *device != self.source_port_id.owner
                        && device_ports(world, *device)
                            .iter()
                            .any(|port| port.connected_cable.is_none())
                })
            })
            .or_else(|| {
                devices
                    .iter()
                    .copied()
                    .find(|device| *device != self.source_port_id.owner)
            });
        self.select_initial_port(world);
    }

    fn select_initial_port(&mut self, world: &WorldState) {
        self.selected_target_port_index = self
            .selected_device
            .map(|device| device_ports(world, device))
            .and_then(|ports| {
                ports
                    .iter()
                    .position(|port| {
                        world
                            .can_connect_ports(self.source_port_id, port.id, self.cable_type())
                            .is_ok()
                    })
                    .or_else(|| ports.iter().position(|port| port.connected_cable.is_none()))
            })
            .unwrap_or(0);
        self.target_port_scroll_offset = 0;
    }

    fn select_device(&mut self, world: &WorldState, device: DeviceId) {
        if self.selected_device != Some(device) {
            self.selected_device = Some(device);
            self.select_initial_port(world);
        }
    }

    fn step_device(&mut self, world: &WorldState, forward: bool) {
        let devices = rack_devices(world, self.target_rack_id);
        if devices.is_empty() {
            self.message = "Inga enheter i racket.".into();
            return;
        }
        let index = self
            .selected_device
            .and_then(|id| devices.iter().position(|device| *device == id));
        let next = match index {
            Some(index) if forward => (index + 1) % devices.len(),
            Some(index) => index.checked_sub(1).unwrap_or(devices.len() - 1),
            None => 0,
        };
        self.select_device(world, devices[next]);
    }

    fn step_rack(&mut self, world: &WorldState, forward: bool) {
        if world.racks.is_empty() {
            self.message = "Inga rack tillgängliga.".into();
            return;
        }
        let Some(index) = world
            .racks
            .iter()
            .position(|rack| rack.id == self.target_rack_id)
        else {
            self.message = "Det valda racket finns inte.".into();
            return;
        };
        let next = if forward {
            (index + 1) % world.racks.len()
        } else {
            index.checked_sub(1).unwrap_or(world.racks.len() - 1)
        };
        self.set_target_rack(world, world.racks[next].id);
    }

    fn set_target_rack(&mut self, world: &WorldState, rack_id: RackId) {
        self.target_rack_id = rack_id;
        self.rack_scroll_offset = 0;
        self.select_initial_device(world);
        self.message.clear();
    }

    pub fn open_external_picker(&mut self, world: &WorldState) {
        let position = if matches!(self.source_port_id.owner, DeviceId::Customer(_)) {
            world.source_position(self.source_port_id)
        } else {
            None
        }
        .or_else(|| world.rack_position(self.target_rack_id))
        .or_else(|| {
            world
                .source_rack(self.source_port_id)
                .and_then(|id| world.rack_position(id))
        });
        let Some(position) = position else {
            self.message = "Kunde inte hitta rackets position på golvet.".into();
            return;
        };
        self.external_picker_open = true;
        self.external_picker_message.clear();
        self.external_picker_viewport = (0, 0);
        self.set_picker_cursor(world, position);
    }

    fn set_picker_cursor(&mut self, world: &WorldState, position: (usize, usize)) {
        self.external_picker_cursor = position;
        self.external_picker_hovered_rack = world
            .rack_at_pos(position.0, position.1)
            .map(|rack| rack.id);
        self.external_picker_message.clear();
    }

    fn confirm_picker(&mut self, world: &WorldState) {
        if let Some(rack) =
            world.rack_at_pos(self.external_picker_cursor.0, self.external_picker_cursor.1)
        {
            self.set_target_rack(world, rack.id);
            self.external_picker_open = false;
        } else {
            self.external_picker_message = "Välj en golvruta med ett rack.".into();
        }
    }

    fn handle_picker_key(&mut self, world: &WorldState, code: KeyCode) {
        let (x, y) = self.external_picker_cursor;
        let next = match code {
            KeyCode::Esc => {
                self.external_picker_open = false;
                return;
            }
            KeyCode::Enter => {
                self.confirm_picker(world);
                return;
            }
            KeyCode::Char('w' | 'W') | KeyCode::Up => (x, y.saturating_sub(1)),
            KeyCode::Char('s' | 'S') | KeyCode::Down => (
                x,
                y.saturating_add(1)
                    .min(usize::from(world.floor.height.saturating_sub(1))),
            ),
            KeyCode::Char('a' | 'A') | KeyCode::Left => (x.saturating_sub(1), y),
            KeyCode::Char('d' | 'D') | KeyCode::Right => (
                x.saturating_add(1)
                    .min(usize::from(world.floor.width.saturating_sub(1))),
                y,
            ),
            _ => return,
        };
        if world.floor.width > 0 && world.floor.height > 0 {
            self.set_picker_cursor(world, next);
        }
    }

    fn step_target_port(&mut self, world: &WorldState, forward: bool) {
        let count = self
            .selected_device
            .map(|device| device_ports(world, device).len())
            .unwrap_or(0);
        if count == 0 {
            self.message = "Enheten saknar portar.".into();
            return;
        }
        self.selected_target_port_index = if forward {
            (self.selected_target_port_index + 1) % count
        } else {
            self.selected_target_port_index
                .checked_sub(1)
                .unwrap_or(count - 1)
        };
    }

    fn next_source(&mut self, world: &WorldState) {
        if matches!(self.source_port_id.owner, DeviceId::Customer(_)) {
            self.message = "Kundporten är låst; välj en annan port i kundmenyn.".into();
            return;
        }
        let ports = device_ports(world, self.source_port_id.owner);
        let Some(index) = ports.iter().position(|port| port.id == self.source_port_id) else {
            self.message = "Källporten finns inte.".into();
            return;
        };
        if let Some(port) = (1..ports.len())
            .map(|offset| ports[(index + offset) % ports.len()])
            .find(|port| port.connected_cable.is_none())
        {
            self.source_port_id = port.id;
            self.message = format!("Källport: {}.", port.name);
            self.select_initial_port(world);
        } else {
            self.message = "Inga andra lediga switchportar.".into();
        }
    }

    fn connect(&mut self, world: &mut WorldState, target: PortId) {
        let cable = self.cable_type();
        match world
            .can_connect_ports(self.source_port_id, target, cable)
            .and_then(|length| {
                world
                    .connect_with_spare(self.source_port_id, target, cable, self.neatly_routed)
                    .map(|()| length)
            }) {
            Ok(length) => {
                self.message = if matches!(self.source_port_id.owner, DeviceId::Customer(_)) {
                    format!("Kabel ansluten ({length:.1} m).")
                } else {
                    format!("Kabel ansluten ({length:.1} m). [Tab] Nästa lediga källport.")
                }
            }
            Err(error) => self.message = format!("Kan inte ansluta: {error}"),
        }
    }

    pub fn handle_key(&mut self, world: &mut WorldState, code: KeyCode) -> bool {
        if self.external_picker_open {
            self.handle_picker_key(world, code);
            return false;
        }
        match code {
            KeyCode::Esc => return true,
            KeyCode::Char('x' | 'X') => self.open_external_picker(world),
            KeyCode::Char('w' | 'W') => self.step_device(world, false),
            KeyCode::Char('s' | 'S') => self.step_device(world, true),
            KeyCode::Char('q' | 'Q') | KeyCode::Left => self.step_rack(world, false),
            KeyCode::Char('e' | 'E') | KeyCode::Right => self.step_rack(world, true),
            KeyCode::Up => {
                self.selected_cable_index = self
                    .selected_cable_index
                    .checked_sub(1)
                    .unwrap_or(CABLE_TYPES.len() - 1)
            }
            KeyCode::Down => {
                self.selected_cable_index = (self.selected_cable_index + 1) % CABLE_TYPES.len()
            }
            KeyCode::Char('a' | 'A') => self.step_target_port(world, false),
            KeyCode::Char('d' | 'D') => self.step_target_port(world, true),
            KeyCode::Char('r' | 'R') => self.neatly_routed = !self.neatly_routed,
            KeyCode::Tab => self.next_source(world),
            KeyCode::Enter => {
                let target = self.selected_device.and_then(|device| {
                    device_ports(world, device)
                        .get(self.selected_target_port_index)
                        .map(|port| port.id)
                });
                if let Some(target) = target {
                    self.connect(world, target);
                } else {
                    self.message = "Ingen målport vald.".into();
                }
            }
            _ => {}
        }
        false
    }

    pub fn handle_mouse(&mut self, world: &mut WorldState, event: MouseEvent) {
        let contains = |rect: Rect| {
            event.column >= rect.x
                && event.column < rect.right()
                && event.row >= rect.y
                && event.row < rect.bottom()
        };
        if self.external_picker_open {
            if matches!(
                event.kind,
                MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
            ) && self.hitboxes.picker_map.is_some_and(contains)
            {
                let up = event.kind == MouseEventKind::ScrollUp;
                let key = if event.modifiers.contains(KeyModifiers::SHIFT) {
                    if up { KeyCode::Left } else { KeyCode::Right }
                } else if up {
                    KeyCode::Up
                } else {
                    KeyCode::Down
                };
                self.handle_picker_key(world, key);
                return;
            }
            if matches!(
                event.kind,
                MouseEventKind::Moved | MouseEventKind::Down(MouseButton::Left)
            ) {
                if event.kind == MouseEventKind::Down(MouseButton::Left)
                    && self.hitboxes.picker_back.is_some_and(contains)
                {
                    self.external_picker_open = false;
                } else if let Some((position, _)) = self
                    .hitboxes
                    .picker_tiles
                    .iter()
                    .find(|(_, rect)| contains(*rect))
                    .copied()
                {
                    self.set_picker_cursor(world, position);
                    if event.kind == MouseEventKind::Down(MouseButton::Left) {
                        self.confirm_picker(world);
                    }
                }
            }
            return;
        }
        match event.kind {
            MouseEventKind::Moved => {
                if let Some((device, _)) = self
                    .hitboxes
                    .devices
                    .iter()
                    .find(|(_, rect)| contains(*rect))
                    .copied()
                {
                    self.select_device(world, device);
                } else if let Some((port, _)) = self
                    .hitboxes
                    .ports
                    .iter()
                    .find(|(_, rect)| contains(*rect))
                    .copied()
                {
                    if let Some(device) = self.selected_device {
                        if let Some(index) = device_ports(world, device)
                            .iter()
                            .position(|item| item.id == port)
                        {
                            self.selected_target_port_index = index;
                        }
                    }
                }
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let forward = event.kind == MouseEventKind::ScrollDown;
                if self.hitboxes.rack_list.is_some_and(contains) {
                    self.step_device(world, forward);
                } else if self.hitboxes.cable_list.is_some_and(contains) {
                    self.selected_cable_index = if forward {
                        (self.selected_cable_index + 1) % CABLE_TYPES.len()
                    } else {
                        self.selected_cable_index
                            .checked_sub(1)
                            .unwrap_or(CABLE_TYPES.len() - 1)
                    };
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                if self.hitboxes.external_button.is_some_and(contains) {
                    self.open_external_picker(world);
                } else if self.hitboxes.previous_rack.is_some_and(contains) {
                    self.step_rack(world, false);
                } else if self.hitboxes.next_rack.is_some_and(contains) {
                    self.step_rack(world, true);
                } else if self.hitboxes.next_source.is_some_and(contains) {
                    self.next_source(world);
                } else if self.hitboxes.routing.is_some_and(contains) {
                    self.neatly_routed = !self.neatly_routed;
                } else if let Some((index, _)) = self
                    .hitboxes
                    .cables
                    .iter()
                    .find(|(_, rect)| contains(*rect))
                {
                    self.selected_cable_index = *index;
                } else if let Some((device, _)) = self
                    .hitboxes
                    .devices
                    .iter()
                    .find(|(_, rect)| contains(*rect))
                    .copied()
                {
                    self.select_device(world, device);
                } else if let Some((port, _)) = self
                    .hitboxes
                    .ports
                    .iter()
                    .find(|(_, rect)| contains(*rect))
                    .copied()
                {
                    if let Some(device) = self.selected_device {
                        if let Some(index) = device_ports(world, device)
                            .iter()
                            .position(|item| item.id == port)
                        {
                            self.selected_target_port_index = index;
                            self.connect(world, port);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picker_clamps_cursor_and_selects_distant_rack() {
        let mut world = WorldState::demo();
        let source = world.switches[0].ports[1].id;
        let mut state = QuickCableState::new(&world, RackId(0), SwitchId(0), source);
        state.handle_key(&mut world, KeyCode::Char('x'));
        for _ in 0..50 {
            state.handle_key(&mut world, KeyCode::Char('w'));
            state.handle_key(&mut world, KeyCode::Left);
        }
        assert_eq!(state.external_picker_cursor, (0, 0));
        for _ in 0..50 {
            state.handle_key(&mut world, KeyCode::Down);
            state.handle_key(&mut world, KeyCode::Char('d'));
        }
        assert_eq!(
            state.external_picker_cursor,
            (
                usize::from(world.floor.width - 1),
                usize::from(world.floor.height - 1)
            )
        );
        state.handle_key(&mut world, KeyCode::Esc);
        state.handle_key(&mut world, KeyCode::Char('x'));
        for _ in 0..10 {
            state.handle_key(&mut world, KeyCode::Right);
        }
        assert_eq!(state.external_picker_hovered_rack, Some(RackId(2)));
        state.handle_key(&mut world, KeyCode::Enter);
        assert_eq!(state.target_rack_id, RackId(2));
        assert!(!state.external_picker_open);
    }
}
