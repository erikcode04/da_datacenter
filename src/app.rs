use crossterm::event::{
    KeyCode, KeyEvent, KeyEventKind, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use std::time::Instant;

pub mod quick_cable;

use crate::sim::{
    CableType, CatalogEntry, CoolingId, Direction, InventoryEntry, InventoryItemKind, IpConfig,
    OrderStatus, PortId, PortVlanMode, ProcurementCategory, RackId, RackPlaceableItem,
    RepairAction, SwitchId, Tile, WorldState, catalog,
};

#[derive(Debug, Default, Clone, Copy)]
pub enum AppMode {
    #[default]
    Default,
    Inspect {
        rack_id: RackId,
        selected_node_index: usize,
    },
    InspectCooling {
        cooling_id: CoolingId,
    },
    Network {
        rack_id: RackId,
        selected_node_index: usize,
    },
    Server {
        rack_id: RackId,
        selected_node_index: usize,
    },
    SwitchInspect {
        rack_id: RackId,
        switch_id: SwitchId,
    },
    CustomerInspect,
    Procurement,
    LoadingDock,
    Repair {
        rack_id: RackId,
        selected_node_index: usize,
    },
    Inventory,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RackZoomLevel {
    Overview,
    #[default]
    Standard,
    Detailed,
}

impl RackZoomLevel {
    pub fn zoom_in(self) -> Self {
        match self {
            Self::Overview => Self::Standard,
            Self::Standard | Self::Detailed => Self::Detailed,
        }
    }

    pub fn zoom_out(self) -> Self {
        match self {
            Self::Detailed => Self::Standard,
            Self::Standard | Self::Overview => Self::Overview,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Overview => Self::Standard,
            Self::Standard => Self::Detailed,
            Self::Detailed => Self::Overview,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "ÖVERSIKT",
            Self::Standard => "STANDARD",
            Self::Detailed => "DETALJ",
        }
    }
}

pub fn resolve_u_slot(
    world: &WorldState,
    rack_id: RackId,
    node_index: usize,
    stored: Option<usize>,
) -> usize {
    let Some(rack) = world.racks.iter().find(|rack| rack.id == rack_id) else {
        return 0;
    };
    let raw = stored.unwrap_or_else(|| {
        world
            .rack_nodes(rack_id)
            .get(node_index)
            .and_then(|node| {
                rack.slots.iter().position(|slot| {
                    matches!(slot, crate::sim::RackSlot::Occupied {
                        device_id: crate::sim::DeviceId::Server(id),
                        is_bottom_u: true,
                    } if *id == node.id)
                })
            })
            .unwrap_or(rack.slots.len().saturating_sub(1))
    });
    rack.normalize_slot(raw)
}

fn apply_u_slot(
    world: &WorldState,
    rack_id: RackId,
    slot: usize,
    stored: &mut Option<usize>,
    node_index: &mut usize,
) {
    *stored = Some(slot);
    if let Some(index) = world.node_index_in_rack(rack_id, slot) {
        *node_index = index;
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ServerViewSide {
    #[default]
    Front,
    Rear,
}

#[derive(Debug, Default)]
pub struct ServerHitboxes {
    pub flip: Option<Rect>,
    pub lcd: Option<Rect>,
    pub power: Option<Rect>,
    pub ports: Vec<(PortId, Rect)>,
}

#[derive(Debug)]
pub struct ServerIpInput {
    pub port: PortId,
    pub buffer: String,
}

#[derive(Debug, Default)]
pub struct ServerUi {
    pub side: ServerViewSide,
    pub selected: usize,
    pub input: Option<ServerIpInput>,
    pub message: String,
    pub hitboxes: ServerHitboxes,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SwitchSide {
    #[default]
    Front,
    Rear,
}

#[derive(Debug, Default)]
pub struct SwitchHitboxes {
    pub flip: Option<Rect>,
    pub add_vlan: Option<Rect>,
    pub remove_vlan: Option<Rect>,
    pub vlan_rows: Vec<(usize, Rect)>,
    pub port_rows: Vec<(usize, Rect)>,
    pub rear_ports: Vec<(usize, Rect)>,
    pub quick_cable: Option<Rect>,
}

#[derive(Debug, Default)]
pub struct SwitchInspectUi {
    pub side: SwitchSide,
    pub selected_vlan_idx: usize,
    pub selected_port_idx: usize,
    pub vlan_input: Option<String>,
    pub hovered_port_idx: Option<usize>,
    pub hitboxes: SwitchHitboxes,
    pub message: String,
    pub quick_cable: Option<quick_cable::QuickCableState>,
}

#[derive(Debug)]
pub struct NetworkUi {
    pub selected: usize,
    pub source: Option<PortId>,
    pub cable_type: CableType,
    pub neat: bool,
    pub message: String,
    pub ip_input: Option<String>,
    pub ping_source: Option<PortId>,
    pub previous: Option<AppMode>,
}

impl Default for NetworkUi {
    fn default() -> Self {
        Self {
            selected: 0,
            source: None,
            cable_type: CableType::MmfOm4,
            neat: true,
            message: String::new(),
            ip_input: None,
            ping_source: None,
            previous: None,
        }
    }
}

#[derive(Debug, Default)]
pub struct CustomerUi {
    pub contract_idx: usize,
    pub message: String,
    pub selected_port: usize,
    pub port_scroll: usize,
    pub port_rects: Vec<(usize, Rect)>,
    pub port_list_rect: Option<Rect>,
    pub action_rects: Vec<(KeyCode, Rect)>,
    pub quick_cable: Option<quick_cable::QuickCableState>,
}

#[derive(Debug)]
pub struct ProcurementUi {
    pub category: usize,
    pub selected: usize,
    pub scroll: usize,
    pub quantity: u32,
    pub message: String,
    pub tabs: Vec<(usize, Rect)>,
    pub items: Vec<(usize, Rect)>,
    pub order_button: Option<Rect>,
    pub minus_button: Option<Rect>,
    pub plus_button: Option<Rect>,
}

impl Default for ProcurementUi {
    fn default() -> Self {
        Self {
            category: 0,
            selected: 0,
            scroll: 0,
            quantity: 1,
            message: String::new(),
            tabs: Vec::new(),
            items: Vec::new(),
            order_button: None,
            minus_button: None,
            plus_button: None,
        }
    }
}

impl ProcurementUi {
    pub fn entries(&self) -> Vec<&'static CatalogEntry> {
        let category =
            ProcurementCategory::ALL[self.category.min(ProcurementCategory::ALL.len() - 1)];
        catalog()
            .iter()
            .filter(|entry| entry.category == category)
            .collect()
    }
}

#[derive(Debug, Default)]
pub struct LoadingDockUi {
    pub selected: usize,
    pub scroll: usize,
    pub message: String,
    pub rows: Vec<(usize, Rect)>,
    pub claim_button: Option<Rect>,
    pub claim_all_button: Option<Rect>,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MountCategory {
    Servers,
    Switches,
    Routers,
    BlankingPanels,
}

impl MountCategory {
    pub fn label(self) -> &'static str {
        match self {
            Self::Servers => "Servrar",
            Self::Switches => "Switchar",
            Self::Routers => "Routrar",
            Self::BlankingPanels => "Blankningspaneler",
        }
    }
}

pub fn mount_categories(world: &WorldState) -> Vec<MountCategory> {
    let mut categories = Vec::new();
    if !world.player_gear.loose_servers.is_empty() {
        categories.push(MountCategory::Servers);
    }
    if !world.player_gear.loose_switches.is_empty() {
        categories.push(MountCategory::Switches);
    }
    categories
}

pub fn mount_category_items(world: &WorldState, category: MountCategory) -> Vec<RackPlaceableItem> {
    world
        .available_rack_items()
        .into_iter()
        .filter(|item| match category {
            MountCategory::Servers => item.type_label == "SRV",
            MountCategory::Switches => item.type_label == "SW",
            MountCategory::Routers | MountCategory::BlankingPanels => false,
        })
        .collect()
}

#[derive(Debug, Default)]
pub struct RackPlaceModeState {
    pub active: bool,
    pub active_category: Option<MountCategory>,
    pub selected_category_index: usize,
    pub selected_item_index: usize,
    pub scroll_offset: usize,
    pub anim_phase_ms: u64,
    pub message: String,
    pub mount_button: Option<Rect>,
    pub place_item_rows: Vec<(usize, Rect)>,
    pub place_category_rects: Vec<(MountCategory, Rect)>,
    pub place_back_button_rect: Option<Rect>,
    pub place_item_rects: Vec<(usize, Rect)>,
    pub place_out_button: Option<Rect>,
    pub place_cancel_button: Option<Rect>,
    pub place_list_rect: Option<Rect>,
}

#[derive(Debug, Default)]
pub struct AppState {
    pub mode: AppMode,
    pub camera: CameraState,
    pub rack_scroll: Option<usize>,
    pub selected_u_slot: Option<usize>,
    pub rack_zoom: RackZoomLevel,
    pub rack_slot_hitboxes: Vec<(Rect, usize)>,
    pub rack_zoom_in_hitbox: Option<Rect>,
    pub rack_zoom_out_hitbox: Option<Rect>,
    pub network: NetworkUi,
    pub server: ServerUi,
    pub switch_inspect: SwitchInspectUi,
    pub customer: CustomerUi,
    pub procurement: ProcurementUi,
    pub loading_dock: LoadingDockUi,
    pub rack_place: RackPlaceModeState,
    pub repair_selected: usize,
    pub repair_message: String,
    pub repair_confirm: Option<RepairAction>,
    pub notice: Option<String>,
    pub confirm_load: bool,
    pub inventory_previous: Option<AppMode>,
    pub inventory_category: usize,
    pub inventory_selected: usize,
    pub inventory_scroll: usize,
    pub inventory_hitboxes: Vec<(usize, Rect)>,
    pub inventory_choice: Option<InventoryEntry>,
}

#[derive(Debug, Default)]
pub struct CameraState {
    pub x: f64,
    pub y: f64,
    pub last_frame: Option<Instant>,
    pub animation_start: Option<Instant>,
}

impl AppState {
    fn start_rack_place_mode(&mut self, world: &WorldState) {
        self.rack_place.active = true;
        self.rack_place.active_category = None;
        self.rack_place.selected_category_index = 0;
        self.rack_place.selected_item_index = 0;
        self.rack_place.scroll_offset = 0;
        self.rack_place.place_category_rects.clear();
        self.rack_place.place_back_button_rect = None;
        self.rack_place.place_item_rects.clear();
        self.rack_place.message = if world.available_rack_items().is_empty() {
            "Inga fler enheter i inventariet.".into()
        } else {
            String::new()
        };
        self.notice = None;
    }

    fn cancel_rack_place_mode(&mut self) {
        self.rack_place = RackPlaceModeState::default();
    }

    fn place_selected_rack_item(
        &mut self,
        world: &mut WorldState,
        rack_id: RackId,
        selected_slot: usize,
    ) {
        let items = self
            .rack_place
            .active_category
            .map(|category| mount_category_items(world, category))
            .unwrap_or_else(|| world.available_rack_items());
        let Some(item) = items.get(self.rack_place.selected_item_index).cloned() else {
            self.rack_place.message = "Inga fler enheter i inventariet.".into();
            return;
        };
        let Ok(bottom_u) = u8::try_from(selected_slot + 1) else {
            self.rack_place.message = "Får ej plats: ogiltig U-plats.".into();
            return;
        };
        match world.can_mount_at(rack_id, bottom_u, item.u_height) {
            Ok(()) => match world.mount_device_in_rack(rack_id, item.device_id, bottom_u) {
                Ok(()) => {
                    self.rack_place.message = format!("{} monterad på U{bottom_u:02}.", item.name);
                    let remaining = self
                        .rack_place
                        .active_category
                        .map(|category| mount_category_items(world, category))
                        .unwrap_or_else(|| world.available_rack_items());
                    if remaining.is_empty() {
                        self.rack_place.selected_item_index = 0;
                        self.rack_place.message =
                            "Enheten monterad. Inga fler enheter i inventariet.".into();
                    } else {
                        self.rack_place.selected_item_index =
                            self.rack_place.selected_item_index.min(remaining.len() - 1);
                        let rack = world.racks.iter().find(|rack| rack.id == rack_id);
                        let above = selected_slot.saturating_add(usize::from(item.u_height));
                        let next = rack.and_then(|rack| {
                            (above..rack.slots.len())
                                .find(|slot| {
                                    u8::try_from(slot + 1).is_ok_and(|base| {
                                        world
                                            .can_mount_at(
                                                rack_id,
                                                base,
                                                remaining[self.rack_place.selected_item_index]
                                                    .u_height,
                                            )
                                            .is_ok()
                                    })
                                })
                                .or_else(|| {
                                    (0..selected_slot).rev().find(|slot| {
                                        u8::try_from(slot + 1).is_ok_and(|base| {
                                            world
                                                .can_mount_at(
                                                    rack_id,
                                                    base,
                                                    remaining[self.rack_place.selected_item_index]
                                                        .u_height,
                                                )
                                                .is_ok()
                                        })
                                    })
                                })
                        });
                        if let Some(slot) = next {
                            self.selected_u_slot = Some(slot);
                        }
                    }
                }
                Err(error) => self.rack_place.message = format!("Får ej plats: {error}"),
            },
            Err(error) => self.rack_place.message = format!("Får ej plats: {error}"),
        }
    }

    pub fn handle_key(&mut self, world: &mut WorldState, key: KeyEvent) -> bool {
        if key.kind == KeyEventKind::Release {
            return false;
        }
        if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
            return true;
        }
        if key.code == KeyCode::F(5) {
            self.confirm_load = false;
            self.notice = Some(match world.save_to_disk() {
                Ok(path) => format!("Sparat: {}", path.display()),
                Err(error) => format!("Kunde inte spara: {error:#}"),
            });
            return false;
        }
        if key.code == KeyCode::F(9) {
            if self.confirm_load {
                match WorldState::load_from_disk() {
                    Ok(loaded) => {
                        *world = loaded;
                        *self = Self::default();
                        self.notice = Some("Spelet laddades.".into());
                    }
                    Err(error) => {
                        self.confirm_load = false;
                        self.notice = Some(format!("Kunde inte ladda: {error:#}"));
                    }
                }
            } else {
                self.confirm_load = true;
                self.notice = Some(
                    "Tryck F9 igen för att ersätta det aktuella spelet; annan tangent avbryter."
                        .into(),
                );
            }
            return false;
        }
        self.confirm_load = false;
        self.notice = None;
        if self.server.input.is_some() && matches!(self.mode, AppMode::Server { .. }) {
            match key.code {
                KeyCode::Esc => {
                    self.server.input = None;
                    self.server.message = "IP-redigering avbruten.".into();
                }
                KeyCode::Backspace => {
                    if let Some(input) = &mut self.server.input {
                        input.buffer.pop();
                    }
                }
                KeyCode::Char('u') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    if let Some(input) = &mut self.server.input {
                        input.buffer.clear();
                    }
                }
                KeyCode::Char(c) if !key.modifiers.contains(KeyModifiers::CONTROL) => {
                    if let Some(input) = &mut self.server.input {
                        input.buffer.push(c);
                    }
                }
                KeyCode::Enter => {
                    if let Some(input) = &self.server.input {
                        let result = parse_ip_config(&input.buffer).and_then(|config| {
                            world
                                .configure_port_ip(input.port, config)
                                .map_err(|error| error.to_string())
                        });
                        match result {
                            Ok(()) => {
                                self.server.input = None;
                                self.server.message = "IP-konfiguration sparad.".into();
                            }
                            Err(error) => self.server.message = format!("Ogiltig IP: {error}"),
                        }
                    }
                }
                _ => {}
            }
            return false;
        }
        if self.network.ip_input.is_some() && matches!(self.mode, AppMode::Network { .. }) {
            match key.code {
                KeyCode::Esc => {
                    self.network.ip_input = None;
                    self.network.message = "IP-konfiguration avbruten.".into();
                }
                KeyCode::Backspace => {
                    if let Some(input) = &mut self.network.ip_input {
                        input.pop();
                    }
                }
                KeyCode::Char('u')
                    if key
                        .modifiers
                        .contains(crossterm::event::KeyModifiers::CONTROL) =>
                {
                    if let Some(input) = &mut self.network.ip_input {
                        input.clear();
                    }
                }
                KeyCode::Char(c) => {
                    if let Some(input) = &mut self.network.ip_input {
                        input.push(c);
                    }
                }
                KeyCode::Enter => {
                    let input = self.network.ip_input.as_deref().unwrap_or("");
                    let parsed = parse_ip_config(input);
                    let id = world.ports().nth(self.network.selected).map(|port| port.id);
                    let result = parsed.and_then(|config| {
                        id.ok_or_else(|| "Porten finns inte".to_string())
                            .and_then(|id| {
                                world
                                    .configure_port_ip(id, config)
                                    .map_err(|error| error.to_string())
                            })
                    });
                    match result {
                        Ok(()) => {
                            self.network.ip_input = None;
                            self.network.message = "IP-konfiguration sparad.".into();
                        }
                        Err(error) => {
                            self.network.message = format!("Ogiltig IP-konfiguration: {error}")
                        }
                    }
                }
                _ => {}
            }
            return false;
        }
        if matches!(key.code, KeyCode::Char('q' | 'Q'))
            && !((matches!(self.mode, AppMode::SwitchInspect { .. })
                && self.switch_inspect.quick_cable.is_some())
                || (matches!(self.mode, AppMode::CustomerInspect)
                    && self.customer.quick_cable.is_some()))
        {
            return true;
        }

        match &mut self.mode {
            AppMode::Default => match key.code {
                KeyCode::Up | KeyCode::Char('w' | 'W') => world.try_move_player(Direction::North),
                KeyCode::Down | KeyCode::Char('s' | 'S') => world.try_move_player(Direction::South),
                KeyCode::Left | KeyCode::Char('a' | 'A') => world.try_move_player(Direction::West),
                KeyCode::Right | KeyCode::Char('d' | 'D') => world.try_move_player(Direction::East),
                KeyCode::Char('e' | 'E') => {
                    let front = world
                        .player
                        .facing
                        .adjacent(world.player.x, world.player.y)
                        .and_then(|(x, y)| world.floor.tile(x, y));
                    if front == Some(Tile::ProcurementTerminal) {
                        self.procurement = ProcurementUi::default();
                        self.mode = AppMode::Procurement;
                    } else if front == Some(Tile::LoadingPallet) {
                        self.loading_dock = LoadingDockUi::default();
                        self.mode = AppMode::LoadingDock;
                    } else if world.customer_demarc_in_front() {
                        self.customer = CustomerUi::default();
                        self.mode = AppMode::CustomerInspect;
                    } else if let Some(rack_id) = world.interactable_in_front() {
                        self.rack_scroll = None;
                        self.selected_u_slot = None;
                        self.mode = AppMode::Inspect {
                            rack_id,
                            selected_node_index: 0,
                        };
                    } else if let Some(cooling_id) = world.cooling_in_front() {
                        self.mode = AppMode::InspectCooling { cooling_id };
                    }
                }
                KeyCode::Char('i' | 'I') => {
                    self.inventory_previous = Some(AppMode::Default);
                    self.inventory_selected = 0;
                    self.mode = AppMode::Inventory;
                }
                KeyCode::Char('p' | 'P') => {
                    self.notice = Some(match world.place_rack_in_front_of_player() {
                        Ok(id) => format!("Rack R{:02} placerat.", id.0 + 1),
                        Err(error) => format!("Kunde inte placera rack: {error}"),
                    });
                }
                KeyCode::Char('u' | 'U') => {
                    self.notice = Some(match world.pickup_rack_in_front() {
                        Ok((label, panels)) => {
                            self.rack_scroll = None;
                            format!("Plockade upp {label}; {panels} blankningspaneler återfördes.")
                        }
                        Err(error) => format!("Kan inte plocka upp rack: {error}"),
                    });
                }
                _ => {}
            },
            AppMode::Procurement => {
                let count = self.procurement.entries().len();
                match key.code {
                    KeyCode::Esc => self.mode = AppMode::Default,
                    KeyCode::Tab | KeyCode::BackTab => {
                        let len = ProcurementCategory::ALL.len();
                        self.procurement.category = if key.code == KeyCode::BackTab {
                            (self.procurement.category + len - 1) % len
                        } else {
                            (self.procurement.category + 1) % len
                        };
                        self.procurement.selected = 0;
                        self.procurement.scroll = 0;
                    }
                    KeyCode::Up | KeyCode::Char('k') if count > 0 => {
                        self.procurement.selected = self
                            .procurement
                            .selected
                            .checked_sub(1)
                            .unwrap_or(count - 1)
                    }
                    KeyCode::Down | KeyCode::Char('j') if count > 0 => {
                        self.procurement.selected = (self.procurement.selected + 1) % count
                    }
                    KeyCode::Left | KeyCode::Char('-') => self.procurement.quantity = 1,
                    KeyCode::Right | KeyCode::Char('+') => self.procurement.quantity = 5,
                    KeyCode::Enter => {
                        if let Some(entry) = self
                            .procurement
                            .entries()
                            .get(self.procurement.selected)
                            .copied()
                        {
                            self.procurement.message =
                                match world.place_order(entry.item, self.procurement.quantity) {
                                    Ok(id) => format!(
                                        "Beställning #{id}: {}× {} på väg.",
                                        self.procurement.quantity, entry.name
                                    ),
                                    Err(error) => format!("Kunde inte beställa: {error}"),
                                };
                        } else {
                            self.procurement.message = "Ingen artikel vald.".into();
                        }
                    }
                    _ => {}
                }
            }
            AppMode::LoadingDock => {
                let ready: Vec<_> = world
                    .pending_orders
                    .iter()
                    .filter(|order| order.status == OrderStatus::ReadyAtDock)
                    .map(|order| (order.order_id, order.quantity, order.item))
                    .collect();
                match key.code {
                    KeyCode::Esc => self.mode = AppMode::Default,
                    KeyCode::Up | KeyCode::Char('k') if !ready.is_empty() => {
                        self.loading_dock.selected = self
                            .loading_dock
                            .selected
                            .min(ready.len() - 1)
                            .checked_sub(1)
                            .unwrap_or(ready.len() - 1)
                    }
                    KeyCode::Down | KeyCode::Char('j') if !ready.is_empty() => {
                        self.loading_dock.selected = (self.loading_dock.selected + 1) % ready.len()
                    }
                    KeyCode::Enter => {
                        if let Some((id, quantity, item)) =
                            ready.get(self.loading_dock.selected).copied()
                        {
                            self.loading_dock.message = match world.claim_ready_order(id) {
                                Ok(()) => format!(
                                    "Hämtade {quantity}× {} till inventariet.",
                                    item.entry().name
                                ),
                                Err(error) => format!("Kunde inte hämta leveransen: {error}"),
                            };
                            self.loading_dock.selected = self
                                .loading_dock
                                .selected
                                .min(ready.len().saturating_sub(2));
                        } else {
                            self.loading_dock.message = "Ingen leverans är redo.".into();
                        }
                    }
                    KeyCode::Char('a' | 'A') => {
                        self.loading_dock.message = match world.claim_all_ready_orders() {
                            Ok(count) => format!("Hämtade {count} leveranser till inventariet."),
                            Err(error) => error,
                        };
                        self.loading_dock.selected = 0;
                    }
                    _ => {}
                }
            }
            AppMode::Inspect {
                rack_id,
                selected_node_index,
            } => {
                let slot =
                    resolve_u_slot(world, *rack_id, *selected_node_index, self.selected_u_slot);
                if self.rack_place.active {
                    let rack_id = *rack_id;
                    let amount = match key.code {
                        KeyCode::PageUp | KeyCode::PageDown => 10,
                        KeyCode::Home | KeyCode::End => usize::MAX,
                        _ => 1,
                    };
                    let move_up = match key.code {
                        KeyCode::PageUp | KeyCode::Home | KeyCode::Char('w' | 'W') => Some(true),
                        KeyCode::PageDown | KeyCode::End | KeyCode::Char('s' | 'S') => Some(false),
                        KeyCode::Up if key.modifiers.contains(KeyModifiers::SHIFT) => Some(true),
                        KeyCode::Down if key.modifiers.contains(KeyModifiers::SHIFT) => Some(false),
                        _ => None,
                    };
                    if let Some(up) = move_up {
                        if let Some(rack) = world.racks.iter().find(|rack| rack.id == rack_id) {
                            let target = rack.step_slot(slot, up, amount);
                            self.selected_u_slot = Some(target);
                            *selected_node_index = world
                                .node_index_in_rack(rack_id, target)
                                .unwrap_or(*selected_node_index);
                        }
                        return false;
                    }
                    match key.code {
                        KeyCode::Esc => self.rack_place = RackPlaceModeState::default(),
                        KeyCode::Enter if self.rack_place.active_category.is_some() => {
                            self.place_selected_rack_item(world, rack_id, slot)
                        }
                        KeyCode::Up | KeyCode::Char('k')
                            if !world.available_rack_items().is_empty() =>
                        {
                            if let Some(category) = self.rack_place.active_category {
                                let count = mount_category_items(world, category).len();
                                if count > 0 {
                                    self.rack_place.selected_item_index = self
                                        .rack_place
                                        .selected_item_index
                                        .checked_sub(1)
                                        .unwrap_or(count - 1);
                                }
                            } else {
                                let count = mount_categories(world).len();
                                if count > 0 {
                                    self.rack_place.selected_category_index = self
                                        .rack_place
                                        .selected_category_index
                                        .checked_sub(1)
                                        .unwrap_or(count - 1);
                                }
                            }
                        }
                        KeyCode::Down | KeyCode::Char('j')
                            if !world.available_rack_items().is_empty() =>
                        {
                            if let Some(category) = self.rack_place.active_category {
                                let count = mount_category_items(world, category).len();
                                if count > 0 {
                                    self.rack_place.selected_item_index =
                                        (self.rack_place.selected_item_index + 1) % count;
                                }
                            } else {
                                let count = mount_categories(world).len();
                                if count > 0 {
                                    self.rack_place.selected_category_index =
                                        (self.rack_place.selected_category_index + 1) % count;
                                }
                            }
                        }
                        KeyCode::Left | KeyCode::Backspace
                            if self.rack_place.active_category.is_some() =>
                        {
                            self.rack_place.active_category = None;
                            self.rack_place.selected_item_index = 0;
                            self.rack_place.scroll_offset = 0;
                        }
                        KeyCode::Right | KeyCode::Enter
                            if self.rack_place.active_category.is_none() =>
                        {
                            let categories = mount_categories(world);
                            if let Some(category) = categories
                                .get(self.rack_place.selected_category_index)
                                .copied()
                            {
                                self.rack_place.active_category = Some(category);
                                self.rack_place.selected_item_index = 0;
                                self.rack_place.scroll_offset = 0;
                            }
                        }
                        _ => {}
                    }
                    return false;
                }
                let step = |up: bool, amount: usize| {
                    world
                        .racks
                        .iter()
                        .find(|rack| rack.id == *rack_id)
                        .map_or(slot, |rack| rack.step_slot(slot, up, amount))
                };
                let moved = match key.code {
                    KeyCode::Down | KeyCode::Char('j') => Some(step(false, 1)),
                    KeyCode::Up | KeyCode::Char('k') => Some(step(true, 1)),
                    KeyCode::PageUp => Some(step(true, 10)),
                    KeyCode::PageDown => Some(step(false, 10)),
                    KeyCode::Home => Some(step(true, usize::MAX)),
                    KeyCode::End => Some(step(false, usize::MAX)),
                    _ => None,
                };
                if let Some(target) = moved {
                    apply_u_slot(
                        world,
                        *rack_id,
                        target,
                        &mut self.selected_u_slot,
                        selected_node_index,
                    );
                    return false;
                }
                match key.code {
                    KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('e' | 'E') => {
                        self.rack_place = RackPlaceModeState::default();
                        self.mode = AppMode::Default;
                    }
                    KeyCode::Char('+' | '=') => self.rack_zoom = self.rack_zoom.zoom_in(),
                    KeyCode::Char('-' | '_') => self.rack_zoom = self.rack_zoom.zoom_out(),
                    KeyCode::Char('z' | 'Z') => self.rack_zoom = self.rack_zoom.cycle(),
                    KeyCode::Char(' ') => {
                        if world.node_index_in_rack(*rack_id, slot).is_some() {
                            world.toggle_server_power(*rack_id, *selected_node_index);
                        } else {
                            self.notice = Some("Ingen server är vald.".into());
                        }
                    }
                    KeyCode::Char('n' | 'N') => {
                        if let Some(rack) = world.racks.iter().find(|rack| rack.id == *rack_id) {
                            match rack.slots.get(slot).map(|slot| slot) {
                                Some(crate::sim::RackSlot::Occupied {
                                    device_id: crate::sim::DeviceId::Server(_),
                                    ..
                                }) => {
                                    self.rack_place = RackPlaceModeState::default();
                                    self.server = ServerUi::default();
                                    self.network = NetworkUi::default();
                                    self.mode = AppMode::Server {
                                        rack_id: *rack_id,
                                        selected_node_index: *selected_node_index,
                                    };
                                }
                                Some(crate::sim::RackSlot::Occupied {
                                    device_id: crate::sim::DeviceId::Switch(switch_id),
                                    ..
                                }) => {
                                    self.rack_place = RackPlaceModeState::default();
                                    self.switch_inspect = SwitchInspectUi::default();
                                    self.mode = AppMode::SwitchInspect {
                                        rack_id: *rack_id,
                                        switch_id: *switch_id,
                                    };
                                }
                                _ => {
                                    self.notice = Some("Ingen server eller switch är vald.".into())
                                }
                            }
                        }
                    }
                    KeyCode::Char('i' | 'I') => {
                        self.rack_place = RackPlaceModeState::default();
                        self.inventory_previous = Some(AppMode::Inspect {
                            rack_id: *rack_id,
                            selected_node_index: *selected_node_index,
                        });
                        self.inventory_selected = 0;
                        self.mode = AppMode::Inventory;
                    }
                    KeyCode::Char('u' | 'U') => {
                        self.notice = Some(match world.unmount_device_from_rack(*rack_id, slot) {
                            Ok(_) => {
                                *selected_node_index = (*selected_node_index)
                                    .min(world.rack_nodes(*rack_id).len().saturating_sub(1));
                                "Enheten togs ut och ligger i inventariet.".into()
                            }
                            Err(error) => error.to_string(),
                        });
                    }
                    KeyCode::Char('b' | 'B') => {
                        self.rack_place = RackPlaceModeState::default();
                        self.repair_selected = world
                            .repair_options(*rack_id, *selected_node_index)
                            .iter()
                            .position(|action| {
                                matches!(action, RepairAction::BlankingPanel(index) if *index == slot)
                                    || (world.node_index_in_rack(*rack_id, slot).is_none()
                                        && matches!(action, RepairAction::Device(index) if *index == slot))
                            })
                            .unwrap_or(0);
                        self.repair_message.clear();
                        self.repair_confirm = None;
                        self.mode = AppMode::Repair {
                            rack_id: *rack_id,
                            selected_node_index: *selected_node_index,
                        };
                    }
                    KeyCode::Char('m' | 'M') => {
                        if matches!(
                            world
                                .racks
                                .iter()
                                .find(|rack| rack.id == *rack_id)
                                .and_then(|rack| rack.slots.get(slot)),
                            Some(crate::sim::RackSlot::Empty)
                        ) {
                            self.start_rack_place_mode(world);
                        } else {
                            self.notice = Some("Välj en tom U-plats för montering.".into());
                        }
                    }
                    _ => {}
                }
            }
            AppMode::InspectCooling { cooling_id } => match key.code {
                KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('e' | 'E') => {
                    self.mode = AppMode::Default;
                }
                code => {
                    if let Some(unit) = world
                        .cooling_units
                        .iter_mut()
                        .find(|unit| unit.id == *cooling_id)
                    {
                        match code {
                            KeyCode::Up => {
                                unit.target_supply_temp_c =
                                    (unit.target_supply_temp_c + 1.0).min(28.0)
                            }
                            KeyCode::Down => {
                                unit.target_supply_temp_c =
                                    (unit.target_supply_temp_c - 1.0).max(14.0)
                            }
                            KeyCode::Right => {
                                unit.fan_speed_pct = (unit.fan_speed_pct + 5.0).min(100.0)
                            }
                            KeyCode::Left => {
                                unit.fan_speed_pct = (unit.fan_speed_pct - 5.0).max(0.0)
                            }
                            KeyCode::Char('r' | 'R') => unit.filter_clog_pct = 0.0,
                            _ => {}
                        }
                    }
                }
            },
            AppMode::Server {
                rack_id,
                selected_node_index,
            } => {
                let rack_id = *rack_id;
                let selected_node_index = *selected_node_index;
                let ports = server_ports(world, rack_id, selected_node_index);
                let selected = ports.get(self.server.selected).copied();
                match key.code {
                    KeyCode::Esc | KeyCode::Backspace => {
                        self.server.hitboxes = ServerHitboxes::default();
                        self.mode = AppMode::Inspect {
                            rack_id,
                            selected_node_index,
                        };
                    }
                    KeyCode::Tab => self.flip_server(),
                    KeyCode::Left | KeyCode::Up if !ports.is_empty() => {
                        self.server.selected = self
                            .server
                            .selected
                            .checked_sub(1)
                            .unwrap_or(ports.len() - 1);
                        self.server.message.clear();
                    }
                    KeyCode::Right | KeyCode::Down if !ports.is_empty() => {
                        self.server.selected = (self.server.selected + 1) % ports.len();
                        self.server.message.clear();
                    }
                    KeyCode::Char('i' | 'I') if self.server.side == ServerViewSide::Front => {
                        self.start_server_ip_edit(world, selected);
                    }
                    KeyCode::Char(' ') if self.server.side == ServerViewSide::Front => {
                        self.toggle_server_power(world, rack_id, selected_node_index);
                    }
                    KeyCode::Char('l' | 'L') if self.server.side == ServerViewSide::Rear => {
                        self.open_port_list(
                            world,
                            rack_id,
                            selected_node_index,
                            selected,
                            false,
                            false,
                        );
                    }
                    KeyCode::Enter if self.server.side == ServerViewSide::Rear => {
                        self.open_port_list(
                            world,
                            rack_id,
                            selected_node_index,
                            selected,
                            true,
                            false,
                        );
                    }
                    KeyCode::Char('p' | 'P') if self.server.side == ServerViewSide::Rear => {
                        self.open_port_list(
                            world,
                            rack_id,
                            selected_node_index,
                            selected,
                            false,
                            true,
                        );
                    }
                    code if self.server.side == ServerViewSide::Rear => {
                        if let Some(id) = selected {
                            if let Some(message) = port_action(world, id, code) {
                                self.server.message = message;
                            }
                        }
                    }
                    _ => {}
                }
            }
            AppMode::SwitchInspect { rack_id, switch_id } => {
                let rack_id = *rack_id;
                let switch_id = *switch_id;
                if let Some(quick) = self.switch_inspect.quick_cable.as_mut() {
                    if quick.handle_key(world, key.code) {
                        if let Some(index) = world
                            .switches
                            .iter()
                            .find(|switch| switch.id == switch_id)
                            .and_then(|switch| {
                                switch
                                    .ports
                                    .iter()
                                    .position(|port| port.id == quick.source_port_id)
                            })
                        {
                            self.switch_inspect.selected_port_idx = index;
                        }
                        self.switch_inspect.quick_cable = None;
                        self.switch_inspect.hovered_port_idx = None;
                    }
                    return false;
                }
                if let Some(input) = self.switch_inspect.vlan_input.as_mut() {
                    match key.code {
                        KeyCode::Esc => {
                            self.switch_inspect.vlan_input = None;
                            self.switch_inspect.message = "VLAN-inmatning avbruten.".into();
                        }
                        KeyCode::Backspace => {
                            input.pop();
                        }
                        KeyCode::Enter => {
                            let result = input
                                .parse::<u16>()
                                .map_err(|_| "Ogiltigt VLAN-ID".to_string())
                                .and_then(|vlan| {
                                    world
                                        .add_switch_vlan(switch_id, vlan)
                                        .map_err(|error| error.to_string())
                                });
                            self.switch_inspect.message = match result {
                                Ok(()) => "VLAN tillagt.".into(),
                                Err(error) => error,
                            };
                            self.switch_inspect.vlan_input = None;
                        }
                        KeyCode::Char(c) if c.is_ascii_digit() => input.push(c),
                        _ => {}
                    }
                    return false;
                }
                match key.code {
                    KeyCode::Esc | KeyCode::Backspace => {
                        self.switch_inspect.hitboxes = SwitchHitboxes::default();
                        self.mode = AppMode::Inspect {
                            rack_id,
                            selected_node_index: 0,
                        };
                    }
                    KeyCode::Tab => {
                        self.switch_inspect.side = match self.switch_inspect.side {
                            SwitchSide::Front => SwitchSide::Rear,
                            SwitchSide::Rear => SwitchSide::Front,
                        };
                    }
                    KeyCode::Char('f' | 'F') if self.switch_inspect.side == SwitchSide::Rear => {
                        self.start_quick_cable(world, rack_id, switch_id);
                    }
                    KeyCode::Char('w' | 'W' | 'a' | 'A')
                        if self.switch_inspect.side == SwitchSide::Front =>
                    {
                        if let Some(switch) =
                            world.switches.iter().find(|switch| switch.id == switch_id)
                        {
                            if !switch.vlans.is_empty() {
                                self.switch_inspect.selected_vlan_idx = self
                                    .switch_inspect
                                    .selected_vlan_idx
                                    .min(switch.vlans.len() - 1)
                                    .checked_sub(1)
                                    .unwrap_or(switch.vlans.len() - 1);
                            }
                        }
                    }
                    KeyCode::Char('s' | 'S' | 'd' | 'D')
                        if self.switch_inspect.side == SwitchSide::Front =>
                    {
                        if let Some(switch) =
                            world.switches.iter().find(|switch| switch.id == switch_id)
                        {
                            if !switch.vlans.is_empty() {
                                self.switch_inspect.selected_vlan_idx =
                                    (self.switch_inspect.selected_vlan_idx % switch.vlans.len()
                                        + 1)
                                        % switch.vlans.len();
                            }
                        }
                    }
                    KeyCode::Left | KeyCode::Up => {
                        if let Some(switch) =
                            world.switches.iter().find(|switch| switch.id == switch_id)
                        {
                            if !switch.ports.is_empty() {
                                self.switch_inspect.selected_port_idx = self
                                    .switch_inspect
                                    .selected_port_idx
                                    .min(switch.ports.len() - 1)
                                    .checked_sub(1)
                                    .unwrap_or(switch.ports.len() - 1);
                            }
                        }
                    }
                    KeyCode::Right | KeyCode::Down => {
                        if let Some(switch) =
                            world.switches.iter().find(|switch| switch.id == switch_id)
                        {
                            if !switch.ports.is_empty() {
                                self.switch_inspect.selected_port_idx =
                                    (self.switch_inspect.selected_port_idx % switch.ports.len()
                                        + 1)
                                        % switch.ports.len();
                            }
                        }
                    }
                    KeyCode::Char('i' | 'I') if self.switch_inspect.side == SwitchSide::Front => {
                        self.switch_inspect.vlan_input = Some(String::new());
                    }
                    KeyCode::Delete if self.switch_inspect.side == SwitchSide::Front => {
                        if let Some(switch) =
                            world.switches.iter().find(|switch| switch.id == switch_id)
                        {
                            if let Some(vlan) = switch
                                .vlans
                                .get(self.switch_inspect.selected_vlan_idx)
                                .copied()
                            {
                                self.switch_inspect.message =
                                    match world.remove_switch_vlan(switch_id, vlan) {
                                        Ok(()) => format!("VLAN {vlan} borttaget."),
                                        Err(error) => error.to_string(),
                                    };
                            }
                        }
                    }
                    KeyCode::Char('m' | 'M') if self.switch_inspect.side == SwitchSide::Front => {
                        if let Some(switch) =
                            world.switches.iter().find(|switch| switch.id == switch_id)
                        {
                            if let Some(port) =
                                switch.ports.get(self.switch_inspect.selected_port_idx)
                            {
                                let current = port.vlan_mode.clone();
                                let mode = match current {
                                    Some(PortVlanMode::Access(_)) => {
                                        PortVlanMode::Trunk(switch.vlans.clone())
                                    }
                                    _ => PortVlanMode::Access(
                                        switch.vlans.get(0).copied().unwrap_or(10),
                                    ),
                                };
                                self.switch_inspect.message =
                                    match world.set_switch_port_vlan(switch_id, port.id, mode) {
                                        Ok(()) => "Portens VLAN-läge växlades.".into(),
                                        Err(error) => error.to_string(),
                                    };
                            }
                        }
                    }
                    KeyCode::Enter if self.switch_inspect.side == SwitchSide::Front => {
                        if let Some(switch) =
                            world.switches.iter().find(|switch| switch.id == switch_id)
                        {
                            if let Some(port) =
                                switch.ports.get(self.switch_inspect.selected_port_idx)
                            {
                                let mode = match &port.vlan_mode {
                                    Some(PortVlanMode::Access(vlan)) => {
                                        if let Some(index) =
                                            switch.vlans.iter().position(|item| item == vlan)
                                        {
                                            let next = (index + 1) % switch.vlans.len().max(1);
                                            PortVlanMode::Access(
                                                switch.vlans.get(next).copied().unwrap_or(*vlan),
                                            )
                                        } else {
                                            PortVlanMode::Access(
                                                switch.vlans.get(0).copied().unwrap_or(10),
                                            )
                                        }
                                    }
                                    Some(PortVlanMode::Trunk(vlans)) => {
                                        if let Some(vlan) = switch
                                            .vlans
                                            .get(self.switch_inspect.selected_vlan_idx)
                                            .copied()
                                        {
                                            let mut next = vlans.clone();
                                            if let Some(index) =
                                                next.iter().position(|item| *item == vlan)
                                            {
                                                next.remove(index);
                                            } else {
                                                next.push(vlan);
                                                next.sort_unstable();
                                            }
                                            PortVlanMode::Trunk(next)
                                        } else {
                                            PortVlanMode::Trunk(vlans.clone())
                                        }
                                    }
                                    None => PortVlanMode::Access(
                                        switch.vlans.get(0).copied().unwrap_or(10),
                                    ),
                                };
                                self.switch_inspect.message =
                                    match world.set_switch_port_vlan(switch_id, port.id, mode) {
                                        Ok(()) => "Portens VLAN tilldelning ändrades.".into(),
                                        Err(error) => error.to_string(),
                                    };
                            }
                        }
                    }
                    KeyCode::Enter if self.switch_inspect.side == SwitchSide::Rear => {
                        if let Some(switch) =
                            world.switches.iter().find(|switch| switch.id == switch_id)
                        {
                            if let Some(port) =
                                switch.ports.get(self.switch_inspect.selected_port_idx)
                            {
                                self.network = NetworkUi::default();
                                self.network.previous =
                                    Some(AppMode::SwitchInspect { rack_id, switch_id });
                                self.network.selected = world
                                    .ports()
                                    .position(|item| item.id == port.id)
                                    .unwrap_or(0);
                                self.network.source = Some(port.id);
                                self.network.message = "Välj andra änden och tryck Enter.".into();
                                self.mode = AppMode::Network {
                                    rack_id,
                                    selected_node_index: 0,
                                };
                            }
                        }
                    }
                    KeyCode::Char('l' | 'L') if self.switch_inspect.side == SwitchSide::Rear => {
                        self.network = NetworkUi::default();
                        self.network.previous = Some(AppMode::SwitchInspect { rack_id, switch_id });
                        self.mode = AppMode::Network {
                            rack_id,
                            selected_node_index: 0,
                        };
                    }
                    KeyCode::Char('p' | 'P') if self.switch_inspect.side == SwitchSide::Rear => {
                        if let Some(switch) =
                            world.switches.iter().find(|switch| switch.id == switch_id)
                        {
                            if let Some(port) =
                                switch.ports.get(self.switch_inspect.selected_port_idx)
                            {
                                self.network = NetworkUi::default();
                                self.network.previous =
                                    Some(AppMode::SwitchInspect { rack_id, switch_id });
                                self.network.ping_source = Some(port.id);
                                self.network.selected = world
                                    .ports()
                                    .position(|item| item.id == port.id)
                                    .unwrap_or(0);
                                self.network.message = "Välj målport och tryck P.".into();
                                self.mode = AppMode::Network {
                                    rack_id,
                                    selected_node_index: 0,
                                };
                            }
                        }
                    }
                    code if self.switch_inspect.side == SwitchSide::Rear => {
                        if let Some(switch) =
                            world.switches.iter().find(|switch| switch.id == switch_id)
                        {
                            if let Some(port) =
                                switch.ports.get(self.switch_inspect.selected_port_idx)
                            {
                                if let Some(message) = port_action(world, port.id, code) {
                                    self.switch_inspect.message = message;
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            AppMode::CustomerInspect if self.customer.quick_cable.is_some() => {
                if key.code == KeyCode::Esc
                    || self
                        .customer
                        .quick_cable
                        .as_mut()
                        .is_some_and(|quick| quick.handle_key(world, key.code))
                {
                    self.customer.quick_cable = None;
                }
            }
            AppMode::CustomerInspect => match key.code {
                KeyCode::Esc | KeyCode::Char('e' | 'E') => {
                    self.mode = AppMode::Default;
                }
                KeyCode::Char('w' | 'W') if !world.contracts.is_empty() => {
                    self.customer.contract_idx = self
                        .customer
                        .contract_idx
                        .checked_sub(1)
                        .unwrap_or(world.contracts.len() - 1);
                }
                KeyCode::Char('s' | 'S') if !world.contracts.is_empty() => {
                    self.customer.contract_idx =
                        (self.customer.contract_idx + 1) % world.contracts.len();
                }
                KeyCode::Up | KeyCode::Char('k') => {
                    let count = world
                        .customer_demarc
                        .as_ref()
                        .map_or(0, |demarc| demarc.ports.len());
                    if count > 0 {
                        self.customer.selected_port = self
                            .customer
                            .selected_port
                            .min(count - 1)
                            .checked_sub(1)
                            .unwrap_or(count - 1);
                    }
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    let count = world
                        .customer_demarc
                        .as_ref()
                        .map_or(0, |demarc| demarc.ports.len());
                    if count > 0 {
                        self.customer.selected_port = (self.customer.selected_port + 1) % count;
                    }
                }
                KeyCode::Char(' ') | KeyCode::Char('t' | 'T') => {
                    if let Some(contract) = world.contracts.get_mut(self.customer.contract_idx) {
                        if !world.nodes.is_empty() {
                            let current = contract
                                .assigned_node
                                .and_then(|id| world.nodes.iter().position(|node| node.id == id))
                                .map(|index| (index + 1) % world.nodes.len())
                                .unwrap_or(0);
                            let next = current;
                            let node = &world.nodes[next];
                            contract.assigned_node = Some(node.id);
                            contract.status = crate::sim::ContractStatus::PendingServer;
                            self.customer.message = format!("Tilldelad {}.", node.hostname);
                        }
                    }
                }
                KeyCode::Enter | KeyCode::Char('n' | 'N') => {
                    if let Some(port) = world
                        .customer_demarc
                        .as_ref()
                        .and_then(|demarc| demarc.ports.get(self.customer.selected_port))
                    {
                        self.network = NetworkUi::default();
                        self.network.previous = Some(AppMode::CustomerInspect);
                        self.network.selected = world
                            .ports()
                            .position(|item| item.id == port.id)
                            .expect("customer port is included in world ports");
                        self.network.message =
                            "Tryck Enter för att välja kabelns första port.".into();
                        self.mode = AppMode::Network {
                            rack_id: RackId(0),
                            selected_node_index: 0,
                        };
                    }
                }
                KeyCode::Char('f' | 'F') => self.start_customer_quick_cable(world),
                code @ KeyCode::Char('x' | 'X' | 'g' | 'G' | 'c' | 'C' | 'a' | 'A') => {
                    if let Some(id) = world
                        .customer_demarc
                        .as_ref()
                        .and_then(|demarc| demarc.ports.get(self.customer.selected_port))
                        .map(|port| port.id)
                    {
                        if let Some(message) = port_action(world, id, code) {
                            self.customer.message = message;
                        }
                    } else {
                        self.customer.message = "Ingen kundport vald.".into();
                    }
                }
                _ => {}
            },
            AppMode::Network {
                rack_id,
                selected_node_index,
            } => {
                let ports: Vec<_> = world.ports().map(|port| port.id).collect();
                let selected = ports.get(self.network.selected).copied();
                match key.code {
                    KeyCode::Esc | KeyCode::Backspace => {
                        self.network.source = None;
                        self.network.ping_source = None;
                        self.mode = self.network.previous.take().unwrap_or(AppMode::Server {
                            rack_id: *rack_id,
                            selected_node_index: *selected_node_index,
                        });
                    }
                    KeyCode::Down | KeyCode::Char('j') if !ports.is_empty() => {
                        self.network.selected = (self.network.selected + 1) % ports.len()
                    }
                    KeyCode::Up | KeyCode::Char('k') if !ports.is_empty() => {
                        self.network.selected = self
                            .network
                            .selected
                            .checked_sub(1)
                            .unwrap_or(ports.len() - 1)
                    }
                    KeyCode::Char('t' | 'T') => {
                        self.network.cable_type = self.network.cable_type.next()
                    }
                    KeyCode::Char('r' | 'R') => self.network.neat = !self.network.neat,
                    KeyCode::Enter => {
                        if let Some(id) = selected {
                            if let Some(source) = self.network.source {
                                match world.connect_with_spare(
                                    source,
                                    id,
                                    self.network.cable_type,
                                    self.network.neat,
                                ) {
                                    Ok(_) => {
                                        self.network.source = None;
                                        self.network.message = "Kabel ansluten.".into();
                                    }
                                    Err(error) => {
                                        self.network.message =
                                            format!("Kunde inte ansluta: {error}")
                                    }
                                }
                            } else if world
                                .port(id)
                                .is_some_and(|port| port.connected_cable.is_some())
                            {
                                self.network.message = "Porten är redan ansluten.".into();
                            } else {
                                self.network.source = Some(id);
                                self.network.message = "Välj andra änden och tryck Enter.".into();
                            }
                        }
                    }
                    KeyCode::Char('z' | 'Z') => {
                        self.network.source = None;
                        self.network.ping_source = None;
                        self.network.message = "Val av kabelände avbrutet.".into();
                    }
                    KeyCode::Char('i' | 'I') => {
                        if let Some(id) = selected {
                            self.network.ip_input = Some(
                                world
                                    .port(id)
                                    .and_then(|port| port.ip_config.as_ref())
                                    .map(format_ip_config)
                                    .unwrap_or_default(),
                            );
                            self.network.message =
                                "IP/CIDR,VLAN,GATEWAY (gateway kan utelämnas)".into();
                        }
                    }
                    KeyCode::Char('p' | 'P') => {
                        if let Some(id) = selected {
                            if let Some(source) = self.network.ping_source.take() {
                                self.network.message = match world.ping(source, id) {
                                    Ok(result) => {
                                        let route = result.paths[result.selected]
                                            .iter()
                                            .filter_map(|sid| {
                                                world
                                                    .switches
                                                    .iter()
                                                    .find(|sw| sw.id == *sid)
                                                    .map(|sw| sw.hostname.as_str())
                                            })
                                            .collect::<Vec<_>>()
                                            .join(" → ");
                                        format!(
                                            "PING OK: {} ({} ECMP-vägar)",
                                            if route.is_empty() { "direkt" } else { &route },
                                            result.paths.len()
                                        )
                                    }
                                    Err(error) => format!("PING MISSLYCKADES: {error}"),
                                };
                            } else {
                                self.network.ping_source = Some(id);
                                self.network.message = "Välj målport och tryck P.".into();
                            }
                        }
                    }
                    KeyCode::Char('x' | 'X' | 'c' | 'C' | 'a' | 'A' | 'v' | 'V' | 'g' | 'G') => {
                        if let Some(id) = selected {
                            if let Some(message) = port_action(world, id, key.code) {
                                self.network.message = message;
                            }
                        }
                    }
                    _ => {}
                }
            }
            AppMode::Repair {
                rack_id,
                selected_node_index,
            } => {
                let options = world.repair_options(*rack_id, *selected_node_index);
                let selected = options.get(self.repair_selected).copied();
                match key.code {
                    KeyCode::Esc | KeyCode::Backspace => {
                        self.repair_confirm = None;
                        self.mode = AppMode::Inspect {
                            rack_id: *rack_id,
                            selected_node_index: *selected_node_index,
                        };
                    }
                    KeyCode::Down | KeyCode::Char('j') if !options.is_empty() => {
                        self.repair_selected = (self.repair_selected + 1) % options.len();
                        self.repair_confirm = None;
                    }
                    KeyCode::Up | KeyCode::Char('k') if !options.is_empty() => {
                        self.repair_selected = self
                            .repair_selected
                            .checked_sub(1)
                            .unwrap_or(options.len() - 1);
                        self.repair_confirm = None;
                    }
                    KeyCode::Char('w' | 'W') => {
                        world.player_gear.toggle_esd();
                        self.repair_confirm = None;
                        self.repair_message = format!(
                            "ESD-armband: {}",
                            if world.player_gear.esd_wrist_strap_equipped {
                                "på"
                            } else {
                                "av"
                            }
                        );
                    }
                    KeyCode::Char('i' | 'I') => {
                        self.inventory_previous = Some(AppMode::Repair {
                            rack_id: *rack_id,
                            selected_node_index: *selected_node_index,
                        });
                        self.inventory_selected = 0;
                        self.mode = AppMode::Inventory;
                    }
                    KeyCode::Char('m' | 'M') => {
                        self.repair_confirm = None;
                        self.repair_message = match selected {
                            Some(RepairAction::BlankingPanel(index)) => {
                                match self
                                    .inventory_choice
                                    .as_ref()
                                    .and_then(|entry| world.player_gear.loose_device_for_entry(entry))
                                {
                                    Some(device) => match u8::try_from(index + 1) {
                                        Ok(start_u) => {
                                            match world.mount_device_in_rack(*rack_id, device, start_u)
                                            {
                                                Ok(()) => {
                                                    self.inventory_choice = None;
                                                    format!("Enheten monterades på U{start_u:02}.")
                                                }
                                                Err(error) => format!("Montering: {error}"),
                                            }
                                        }
                                        Err(_) => "Montering: ogiltig U-plats.".into(),
                                    },
                                    None => "Markera en lös server/switch i inventariet ([I] → Enter) först.".into(),
                                }
                            }
                            _ => "Välj en tom U-plats för att montera en enhet.".into(),
                        };
                        let count = world.repair_options(*rack_id, *selected_node_index).len();
                        self.repair_selected = self.repair_selected.min(count.saturating_sub(1));
                    }
                    KeyCode::Char('u' | 'U') => {
                        self.repair_confirm = None;
                        self.repair_message = match selected {
                            Some(RepairAction::Device(index)) => {
                                match world.unmount_device_from_rack(*rack_id, index) {
                                    Ok(_) => "Enheten togs ut och ligger i inventariet.".into(),
                                    Err(error) => error.to_string(),
                                }
                            }
                            _ => "Välj en monterad enhet för att ta ut den.".into(),
                        };
                        let count = world.repair_options(*rack_id, *selected_node_index).len();
                        self.repair_selected = self.repair_selected.min(count.saturating_sub(1));
                        *selected_node_index = (*selected_node_index)
                            .min(world.rack_nodes(*rack_id).len().saturating_sub(1));
                    }
                    KeyCode::Enter => {
                        if matches!(selected, Some(RepairAction::Device(_))) {
                            self.repair_message =
                                "Tryck [U] för att ta ut den valda enheten.".into();
                            return false;
                        }
                        if let Some(action) = selected {
                            let unsafe_ram = matches!(action, RepairAction::Ram(_))
                                && (!world.player_gear.esd_wrist_strap_equipped
                                    || world
                                        .rack_nodes(*rack_id)
                                        .get(*selected_node_index)
                                        .is_some_and(|node| node.power_state.is_powered()));
                            if unsafe_ram && self.repair_confirm != Some(action) {
                                self.repair_confirm = Some(action);
                                self.repair_message =
                                    "VARNING: RAM skadas! Tryck Enter igen för att bekräfta."
                                        .into();
                            } else {
                                self.repair_confirm = None;
                                self.repair_message =
                                    match world.repair(*rack_id, *selected_node_index, action) {
                                        Ok(()) => "Åtgärden slutförd.".into(),
                                        Err(error) => format!("Underhåll: {error}"),
                                    };
                                let count =
                                    world.repair_options(*rack_id, *selected_node_index).len();
                                self.repair_selected =
                                    self.repair_selected.min(count.saturating_sub(1));
                            }
                        }
                    }
                    _ => {}
                }
            }
            AppMode::Inventory => {
                let groups = world.player_gear.grouped_items();
                let entries: Vec<_> = groups
                    .iter()
                    .enumerate()
                    .filter(|(index, _)| {
                        self.inventory_category == 0 || self.inventory_category == index + 1
                    })
                    .flat_map(|(_, (_, entries))| entries.iter())
                    .collect();
                match key.code {
                    KeyCode::Esc | KeyCode::Char('i' | 'I') => {
                        if let Some(previous) = self.inventory_previous.take() {
                            self.mode = previous;
                        } else {
                            self.notice = Some("Föregående vy saknas.".into());
                        }
                    }
                    KeyCode::Right | KeyCode::Tab => {
                        self.inventory_category = (self.inventory_category + 1) % 5;
                        self.inventory_selected = 0;
                    }
                    KeyCode::Left => {
                        self.inventory_category = (self.inventory_category + 4) % 5;
                        self.inventory_selected = 0;
                    }
                    KeyCode::Down | KeyCode::Char('j') if !entries.is_empty() => {
                        self.inventory_selected = (self.inventory_selected + 1) % entries.len();
                    }
                    KeyCode::Up | KeyCode::Char('k') if !entries.is_empty() => {
                        self.inventory_selected = self
                            .inventory_selected
                            .checked_sub(1)
                            .unwrap_or(entries.len() - 1);
                    }
                    KeyCode::Char('w' | 'W') => world.player_gear.toggle_esd(),
                    KeyCode::Enter => {
                        if let Some(entry) = entries.get(self.inventory_selected) {
                            if entry.kind == InventoryItemKind::EsdWristStrap {
                                world.player_gear.toggle_esd();
                            } else if entry.count > 0 {
                                self.inventory_choice = Some((*entry).clone());
                                self.notice = Some(
                                    "Markerad. Öppna underhåll [B], välj en tom U-plats och tryck [M] för att montera."
                                        .into(),
                                );
                            } else {
                                self.notice = Some("Föremålet är slut.".into());
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        false
    }

    fn flip_server(&mut self) {
        self.server.side = match self.server.side {
            ServerViewSide::Front => ServerViewSide::Rear,
            ServerViewSide::Rear => ServerViewSide::Front,
        };
        self.server.hitboxes = ServerHitboxes::default();
        self.server.message.clear();
    }

    fn start_server_ip_edit(&mut self, world: &WorldState, port: Option<PortId>) {
        if let Some(port) = port {
            self.server.input = Some(ServerIpInput {
                port,
                buffer: world
                    .port(port)
                    .and_then(|p| p.ip_config.as_ref())
                    .map(format_ip_config)
                    .unwrap_or_default(),
            });
            self.server.message = "IP/CIDR,VLAN[,GATEWAY] — Enter sparar, Esc avbryter".into();
        } else {
            self.server.message = "Servern saknar portar.".into();
        }
    }

    fn toggle_server_power(&mut self, world: &mut WorldState, rack_id: RackId, selected: usize) {
        world.toggle_server_power(rack_id, selected);
        self.server.message = world
            .rack_nodes(rack_id)
            .get(selected)
            .and_then(|node| node.bmc.sel.last())
            .map(|event| event.message.clone())
            .unwrap_or_else(|| "Servern finns inte.".into());
    }

    fn open_port_list(
        &mut self,
        world: &WorldState,
        rack_id: RackId,
        selected_node_index: usize,
        port: Option<PortId>,
        connect: bool,
        ping: bool,
    ) {
        let Some(port) = port else {
            self.server.message = "Servern saknar portar.".into();
            return;
        };
        if connect
            && world
                .port(port)
                .is_some_and(|p| p.connected_cable.is_some())
        {
            self.server.message = "Porten är redan ansluten. Koppla loss med X först.".into();
            return;
        }
        let Some(index) = world.ports().position(|p| p.id == port) else {
            self.server.message = "Porten finns inte längre.".into();
            return;
        };
        self.network.selected = index;
        self.network.source = connect.then_some(port);
        self.network.ping_source = ping.then_some(port);
        self.network.message = if connect {
            "Välj andra änden och tryck Enter."
        } else if ping {
            "Välj målport och tryck P."
        } else {
            ""
        }
        .into();
        self.server.hitboxes = ServerHitboxes::default();
        self.mode = AppMode::Network {
            rack_id,
            selected_node_index,
        };
    }

    fn start_quick_cable(&mut self, world: &WorldState, rack_id: RackId, switch_id: SwitchId) {
        let port = world
            .switches
            .iter()
            .find(|switch| switch.id == switch_id)
            .and_then(|switch| switch.ports.get(self.switch_inspect.selected_port_idx));
        if let Some(port) = port {
            self.switch_inspect.quick_cable = Some(quick_cable::QuickCableState::new(
                world, rack_id, switch_id, port.id,
            ));
        } else {
            self.switch_inspect.message = "Ingen switchport vald.".into();
        }
    }

    fn start_customer_quick_cable(&mut self, world: &WorldState) {
        let Some(port) = world
            .customer_demarc
            .as_ref()
            .and_then(|demarc| demarc.ports.get(self.customer.selected_port))
        else {
            self.customer.message = "Ingen kundport vald.".into();
            return;
        };
        let Some(rack) = world
            .racks
            .iter()
            .find(|rack| world.rack_position(rack.id).is_some())
        else {
            self.customer.message = "Inget rack finns på golvet att koppla till.".into();
            return;
        };
        let mut quick = quick_cable::QuickCableState::from_port(world, rack.id, port.id);
        quick.open_external_picker(world);
        if quick.external_picker_open {
            self.customer.quick_cable = Some(quick);
        } else {
            self.customer.message = quick.message;
        }
    }

    fn handle_rack_mouse(
        &mut self,
        world: &mut WorldState,
        event: MouseEvent,
        rack_id: RackId,
        node_index: &mut usize,
    ) {
        let contains = |rect: Rect| {
            event.column >= rect.x
                && event.column < rect.right()
                && event.row >= rect.y
                && event.row < rect.bottom()
        };
        match event.kind {
            MouseEventKind::Moved if self.rack_place.active => {
                if let Some((index, _)) = self
                    .rack_place
                    .place_item_rects
                    .iter()
                    .find(|(_, rect)| contains(*rect))
                {
                    self.rack_place.selected_item_index = *index;
                } else if let Some((index, _)) = self
                    .rack_place
                    .place_category_rects
                    .iter()
                    .enumerate()
                    .find(|(_, (_, rect))| contains(*rect))
                {
                    self.rack_place.selected_category_index = index;
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                self.notice = None;
                if self.rack_place.active {
                    if self.rack_place.place_out_button.is_some_and(contains) {
                        let slot =
                            resolve_u_slot(world, rack_id, *node_index, self.selected_u_slot);
                        self.place_selected_rack_item(world, rack_id, slot);
                    } else if self.rack_place.place_cancel_button.is_some_and(contains) {
                        self.cancel_rack_place_mode();
                    } else if self.rack_place.place_back_button_rect.is_some_and(contains) {
                        self.rack_place.active_category = None;
                        self.rack_place.selected_item_index = 0;
                        self.rack_place.scroll_offset = 0;
                    } else if let Some((category, _)) = self
                        .rack_place
                        .place_category_rects
                        .iter()
                        .find(|(_, rect)| contains(*rect))
                        .copied()
                    {
                        self.rack_place.active_category = Some(category);
                        self.rack_place.selected_item_index = 0;
                        self.rack_place.scroll_offset = 0;
                    } else if let Some((index, _)) = self
                        .rack_place
                        .place_item_rects
                        .iter()
                        .find(|(_, rect)| contains(*rect))
                    {
                        self.rack_place.selected_item_index = *index;
                    } else if let Some((_, slot)) = self
                        .rack_slot_hitboxes
                        .iter()
                        .find(|(rect, _)| contains(*rect))
                    {
                        apply_u_slot(world, rack_id, *slot, &mut self.selected_u_slot, node_index);
                    }
                } else if self.rack_place.mount_button.is_some_and(contains) {
                    self.start_rack_place_mode(world);
                } else if self.rack_zoom_in_hitbox.is_some_and(contains) {
                    self.rack_zoom = self.rack_zoom.zoom_in();
                } else if self.rack_zoom_out_hitbox.is_some_and(contains) {
                    self.rack_zoom = self.rack_zoom.zoom_out();
                } else if let Some((_, slot)) = self
                    .rack_slot_hitboxes
                    .iter()
                    .find(|(rect, _)| contains(*rect))
                {
                    let slot = *slot;
                    apply_u_slot(world, rack_id, slot, &mut self.selected_u_slot, node_index);
                }
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                let up = event.kind == MouseEventKind::ScrollUp;
                if event.modifiers.contains(KeyModifiers::CONTROL) {
                    self.rack_zoom = if up {
                        self.rack_zoom.zoom_in()
                    } else {
                        self.rack_zoom.zoom_out()
                    };
                } else {
                    let in_list = self.rack_place.active
                        && self.rack_place.place_list_rect.is_some_and(contains);
                    if in_list {
                        if let Some(category) = self.rack_place.active_category {
                            let count = mount_category_items(world, category).len();
                            if count > 0 {
                                self.rack_place.selected_item_index = if up {
                                    self.rack_place
                                        .selected_item_index
                                        .checked_sub(1)
                                        .unwrap_or(count - 1)
                                } else {
                                    (self.rack_place.selected_item_index + 1) % count
                                };
                            }
                        } else {
                            let count = mount_categories(world).len();
                            if count > 0 {
                                self.rack_place.selected_category_index = if up {
                                    self.rack_place
                                        .selected_category_index
                                        .checked_sub(1)
                                        .unwrap_or(count - 1)
                                } else {
                                    (self.rack_place.selected_category_index + 1) % count
                                };
                            }
                        }
                        return;
                    }
                    let slot = resolve_u_slot(world, rack_id, *node_index, self.selected_u_slot);
                    if let Some(rack) = world.racks.iter().find(|rack| rack.id == rack_id) {
                        let target = rack.step_slot(slot, up, 1);
                        apply_u_slot(
                            world,
                            rack_id,
                            target,
                            &mut self.selected_u_slot,
                            node_index,
                        );
                    }
                }
            }
            _ => {}
        }
    }

    pub fn handle_mouse(&mut self, world: &mut WorldState, event: MouseEvent) {
        if matches!(self.mode, AppMode::Procurement | AppMode::LoadingDock) {
            let contains = |rect: Rect| {
                event.column >= rect.x
                    && event.column < rect.right()
                    && event.row >= rect.y
                    && event.row < rect.bottom()
            };
            let click = event.kind == MouseEventKind::Down(MouseButton::Left);
            let hover = event.kind == MouseEventKind::Moved;
            let mut action = None;
            if matches!(self.mode, AppMode::Procurement) {
                if click {
                    if let Some((index, _)) = self
                        .procurement
                        .tabs
                        .iter()
                        .find(|(_, rect)| contains(*rect))
                    {
                        self.procurement.category = *index;
                        self.procurement.selected = 0;
                        self.procurement.scroll = 0;
                    } else if self.procurement.order_button.is_some_and(contains) {
                        action = Some(KeyCode::Enter);
                    } else if self.procurement.minus_button.is_some_and(contains) {
                        action = Some(KeyCode::Left);
                    } else if self.procurement.plus_button.is_some_and(contains) {
                        action = Some(KeyCode::Right);
                    }
                }
                if click || hover {
                    if let Some((index, _)) = self
                        .procurement
                        .items
                        .iter()
                        .find(|(_, rect)| contains(*rect))
                    {
                        self.procurement.selected = *index;
                    }
                }
            } else {
                if click {
                    if self.loading_dock.claim_button.is_some_and(contains) {
                        action = Some(KeyCode::Enter);
                    } else if self.loading_dock.claim_all_button.is_some_and(contains) {
                        action = Some(KeyCode::Char('a'));
                    }
                }
                if click || hover {
                    if let Some((index, _)) = self
                        .loading_dock
                        .rows
                        .iter()
                        .find(|(_, rect)| contains(*rect))
                    {
                        self.loading_dock.selected = *index;
                    }
                }
            }
            if let Some(code) = action {
                self.handle_key(world, KeyEvent::new(code, KeyModifiers::NONE));
            }
            return;
        }
        if matches!(self.mode, AppMode::CustomerInspect) {
            let contains = |rect: Rect| {
                event.column >= rect.x
                    && event.column < rect.right()
                    && event.row >= rect.y
                    && event.row < rect.bottom()
            };
            if let Some(quick) = self.customer.quick_cable.as_mut() {
                if quick.external_picker_open
                    && event.kind == MouseEventKind::Down(MouseButton::Left)
                    && quick.hitboxes.picker_back.is_some_and(contains)
                {
                    self.customer.quick_cable = None;
                } else {
                    quick.handle_mouse(world, event);
                }
                return;
            }
            if matches!(
                event.kind,
                MouseEventKind::Moved | MouseEventKind::Down(MouseButton::Left)
            ) {
                if let Some((index, _)) = self
                    .customer
                    .port_rects
                    .iter()
                    .find(|(_, rect)| contains(*rect))
                {
                    self.customer.selected_port = *index;
                } else if event.kind == MouseEventKind::Down(MouseButton::Left) {
                    if let Some((code, _)) = self
                        .customer
                        .action_rects
                        .iter()
                        .find(|(_, rect)| contains(*rect))
                    {
                        self.handle_key(world, KeyEvent::new(*code, KeyModifiers::NONE));
                    }
                }
            } else if self.customer.port_list_rect.is_some_and(contains) {
                let code = match event.kind {
                    MouseEventKind::ScrollUp => Some(KeyCode::Up),
                    MouseEventKind::ScrollDown => Some(KeyCode::Down),
                    _ => None,
                };
                if let Some(code) = code {
                    self.handle_key(world, KeyEvent::new(code, KeyModifiers::NONE));
                }
            }
            return;
        }
        if let AppMode::Inspect {
            rack_id,
            mut selected_node_index,
        } = self.mode
        {
            self.handle_rack_mouse(world, event, rack_id, &mut selected_node_index);
            if let AppMode::Inspect {
                selected_node_index: stored,
                ..
            } = &mut self.mode
            {
                *stored = selected_node_index;
            }
            return;
        }
        if matches!(self.mode, AppMode::Inventory) {
            if matches!(
                event.kind,
                MouseEventKind::Moved | MouseEventKind::Down(MouseButton::Left)
            ) {
                if let Some((index, _)) = self.inventory_hitboxes.iter().find(|(_, rect)| {
                    event.column >= rect.x
                        && event.column < rect.right()
                        && event.row >= rect.y
                        && event.row < rect.bottom()
                }) {
                    self.inventory_selected = *index;
                }
            }
            return;
        }
        if matches!(self.mode, AppMode::SwitchInspect { .. }) {
            if let Some(quick) = self.switch_inspect.quick_cable.as_mut() {
                quick.handle_mouse(world, event);
                return;
            }
            let contains = |rect: Rect| {
                event.column >= rect.x
                    && event.column < rect.right()
                    && event.row >= rect.y
                    && event.row < rect.bottom()
            };
            if matches!(event.kind, MouseEventKind::Moved) {
                self.switch_inspect.hovered_port_idx = self
                    .switch_inspect
                    .hitboxes
                    .rear_ports
                    .iter()
                    .find(|(_, rect)| contains(*rect))
                    .map(|(index, _)| *index);
                return;
            }
            if event.kind == MouseEventKind::Down(MouseButton::Left) {
                if self.switch_inspect.side == SwitchSide::Rear
                    && self
                        .switch_inspect
                        .hitboxes
                        .quick_cable
                        .is_some_and(contains)
                {
                    if let AppMode::SwitchInspect { rack_id, switch_id } = self.mode {
                        self.start_quick_cable(world, rack_id, switch_id);
                    }
                } else if self.switch_inspect.hitboxes.flip.is_some_and(contains) {
                    self.switch_inspect.side = match self.switch_inspect.side {
                        SwitchSide::Front => SwitchSide::Rear,
                        SwitchSide::Rear => SwitchSide::Front,
                    };
                } else if self.switch_inspect.side == SwitchSide::Front
                    && self.switch_inspect.hitboxes.add_vlan.is_some_and(contains)
                {
                    self.switch_inspect.vlan_input = Some(String::new());
                } else if self.switch_inspect.side == SwitchSide::Front
                    && self
                        .switch_inspect
                        .hitboxes
                        .remove_vlan
                        .is_some_and(contains)
                {
                    if let AppMode::SwitchInspect { switch_id, .. } = self.mode {
                        if let Some(switch) =
                            world.switches.iter().find(|switch| switch.id == switch_id)
                        {
                            if let Some(vlan) = switch
                                .vlans
                                .get(self.switch_inspect.selected_vlan_idx)
                                .copied()
                            {
                                self.switch_inspect.message =
                                    match world.remove_switch_vlan(switch_id, vlan) {
                                        Ok(()) => format!("VLAN {vlan} borttaget."),
                                        Err(error) => error.to_string(),
                                    };
                            }
                        }
                    }
                } else if self.switch_inspect.side == SwitchSide::Front
                    && let Some((index, _)) = self
                        .switch_inspect
                        .hitboxes
                        .vlan_rows
                        .iter()
                        .find(|(_, rect)| contains(*rect))
                {
                    self.switch_inspect.selected_vlan_idx = *index;
                } else if self.switch_inspect.side == SwitchSide::Front
                    && let Some((index, _)) = self
                        .switch_inspect
                        .hitboxes
                        .port_rows
                        .iter()
                        .find(|(_, rect)| contains(*rect))
                {
                    self.switch_inspect.selected_port_idx = *index;
                } else if self.switch_inspect.side == SwitchSide::Rear
                    && let Some((index, _)) = self
                        .switch_inspect
                        .hitboxes
                        .rear_ports
                        .iter()
                        .find(|(_, rect)| contains(*rect))
                {
                    self.switch_inspect.selected_port_idx = *index;
                    self.switch_inspect.hovered_port_idx = Some(*index);
                }
            }
            return;
        }
        if event.kind != MouseEventKind::Down(MouseButton::Left) {
            return;
        }
        self.confirm_load = false;
        self.notice = None;
        let AppMode::Server {
            rack_id,
            selected_node_index,
        } = self.mode
        else {
            return;
        };
        if self.server.input.is_some() {
            return;
        }
        let contains = |rect: Rect| {
            event.column >= rect.x
                && event.column < rect.right()
                && event.row >= rect.y
                && event.row < rect.bottom()
        };
        if self.server.hitboxes.flip.is_some_and(contains) {
            self.flip_server();
        } else if self.server.side == ServerViewSide::Front
            && self.server.hitboxes.lcd.is_some_and(contains)
        {
            let port = server_ports(world, rack_id, selected_node_index)
                .get(self.server.selected)
                .copied();
            self.start_server_ip_edit(world, port);
        } else if self.server.side == ServerViewSide::Front
            && self.server.hitboxes.power.is_some_and(contains)
        {
            self.toggle_server_power(world, rack_id, selected_node_index);
        } else if self.server.side == ServerViewSide::Rear {
            if let Some((id, _)) = self
                .server
                .hitboxes
                .ports
                .iter()
                .find(|(_, rect)| contains(*rect))
            {
                if let Some(index) = server_ports(world, rack_id, selected_node_index)
                    .iter()
                    .position(|port| port == id)
                {
                    self.server.selected = index;
                    self.server.message.clear();
                }
            }
        }
    }
}

pub fn server_ports(world: &WorldState, rack_id: RackId, selected: usize) -> Vec<PortId> {
    world
        .rack_nodes(rack_id)
        .get(selected)
        .map(|node| {
            std::iter::once(node.bmc.oob_port.id)
                .chain(node.nics.iter().map(|port| port.id))
                .collect()
        })
        .unwrap_or_default()
}

fn format_ip_config(ip: &IpConfig) -> String {
    format!(
        "{}/{},{},{}",
        ip.address,
        ip.cidr,
        ip.vlan.map(|v| v.to_string()).unwrap_or_default(),
        ip.gateway.as_deref().unwrap_or("")
    )
}

fn port_action(world: &mut WorldState, id: PortId, code: KeyCode) -> Option<String> {
    if matches!(code, KeyCode::Char('g' | 'G')) {
        return Some(match world.replace_transceiver(id) {
            Ok(()) => "Transceiver utbytt.".into(),
            Err(error) => format!("Byte misslyckades: {error}"),
        });
    }
    let (result, message) = match code {
        KeyCode::Char('x' | 'X') => (world.disconnect_port(id), "Kabel frånkopplad."),
        KeyCode::Char('c' | 'C') => (world.clean_fiber(id), "Fibern rengjord."),
        KeyCode::Char('v' | 'V') => (world.toggle_cable_routing(id), "Kabeldragningen ändrad."),
        KeyCode::Char('a' | 'A') => (world.toggle_port_admin(id), "Portens adminstatus ändrad."),
        _ => return None,
    };
    Some(match result {
        Ok(()) => message.into(),
        Err(error) => format!("Åtgärden misslyckades: {error}"),
    })
}
fn parse_ip_config(input: &str) -> Result<IpConfig, String> {
    let fields: Vec<_> = input.split(',').map(str::trim).collect();
    if fields.len() < 2 || fields.len() > 3 {
        return Err("Ange IP/CIDR,VLAN[,GATEWAY]".into());
    }
    let (address, cidr) = fields[0].split_once('/').ok_or("CIDR saknas")?;
    let cidr = cidr.parse::<u8>().map_err(|_| "Ogiltig CIDR")?;
    let vlan = fields[1].parse::<u16>().map_err(|_| "Ogiltigt VLAN")?;
    Ok(IpConfig {
        address: address.into(),
        cidr,
        vlan: Some(vlan),
        gateway: fields
            .get(2)
            .filter(|gateway| !gateway.is_empty())
            .map(|gateway| (*gateway).to_string()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyModifiers;

    fn press(app: &mut AppState, world: &mut WorldState, code: KeyCode) -> bool {
        app.handle_key(world, KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn switch_front_keys_navigate_vlan_and_port_independently() {
        let mut world = WorldState::demo();
        let switch = world
            .switches
            .iter_mut()
            .find(|switch| switch.id == SwitchId(0))
            .unwrap();
        switch.vlans = vec![10, 20, 30];
        let port_count = switch.ports.len();
        let mut app = AppState {
            mode: AppMode::SwitchInspect {
                rack_id: RackId(0),
                switch_id: SwitchId(0),
            },
            ..AppState::default()
        };

        for (key, vlan) in [('s', 1), ('d', 2), ('W', 1), ('A', 0), ('w', 2)] {
            press(&mut app, &mut world, KeyCode::Char(key));
            assert_eq!(app.switch_inspect.selected_vlan_idx, vlan);
            assert_eq!(app.switch_inspect.selected_port_idx, 0);
            assert!(app.switch_inspect.vlan_input.is_none());
            assert_eq!(world.switches[0].vlans, vec![10, 20, 30]);
        }

        for (key, port) in [
            (KeyCode::Down, 1),
            (KeyCode::Right, 2),
            (KeyCode::Up, 1),
            (KeyCode::Left, 0),
            (KeyCode::Up, port_count - 1),
        ] {
            press(&mut app, &mut world, key);
            assert_eq!(app.switch_inspect.selected_port_idx, port);
            assert_eq!(app.switch_inspect.selected_vlan_idx, 2);
        }

        press(&mut app, &mut world, KeyCode::Down);
        let port_id = world.switches[0].ports[0].id;
        world
            .set_switch_port_vlan(SwitchId(0), port_id, PortVlanMode::Trunk(vec![10]))
            .unwrap();
        press(&mut app, &mut world, KeyCode::Enter);
        assert_eq!(
            world.switches[0].ports[0].vlan_mode,
            Some(PortVlanMode::Trunk(vec![10, 30]))
        );

        press(&mut app, &mut world, KeyCode::Char('i'));
        assert_eq!(app.switch_inspect.vlan_input.as_deref(), Some(""));
        press(&mut app, &mut world, KeyCode::Char('4'));
        press(&mut app, &mut world, KeyCode::Char('0'));
        press(&mut app, &mut world, KeyCode::Enter);
        assert!(world.switches[0].vlans.contains(&40));
        press(&mut app, &mut world, KeyCode::Char('w'));
        press(&mut app, &mut world, KeyCode::Delete);
        assert!(!world.switches[0].vlans.contains(&20));

        press(&mut app, &mut world, KeyCode::Tab);
        let port_index = app.switch_inspect.selected_port_idx;
        press(&mut app, &mut world, KeyCode::Down);
        assert_eq!(
            app.switch_inspect.selected_port_idx,
            (port_index + 1) % port_count
        );
    }

    #[test]
    fn switch_front_navigation_handles_empty_lists() {
        let mut world = WorldState::demo();
        let switch = world
            .switches
            .iter_mut()
            .find(|switch| switch.id == SwitchId(0))
            .unwrap();
        switch.vlans.clear();
        switch.ports.clear();
        let mut app = AppState {
            mode: AppMode::SwitchInspect {
                rack_id: RackId(0),
                switch_id: SwitchId(0),
            },
            ..AppState::default()
        };
        for key in [
            KeyCode::Char('w'),
            KeyCode::Char('s'),
            KeyCode::Up,
            KeyCode::Down,
        ] {
            press(&mut app, &mut world, key);
        }
        assert_eq!(app.switch_inspect.selected_vlan_idx, 0);
        assert_eq!(app.switch_inspect.selected_port_idx, 0);
    }

    #[test]
    fn quick_cabling_keyboard_reports_failures_and_routes_selected_cable() {
        let mut world = WorldState::demo();
        let target = world.nodes[0].nics[1].id;
        world.disconnect_port(target).unwrap();
        let optic = world.nodes[0].nics[1].transceiver.take();
        world.player_gear.spare_parts.retain(|part| {
            !matches!(
                part,
                crate::sim::SparePart::Cable {
                    cable_type: CableType::MmfOm4,
                    ..
                }
            )
        });
        let mut app = AppState {
            mode: AppMode::SwitchInspect {
                rack_id: RackId(0),
                switch_id: SwitchId(0),
            },
            ..AppState::default()
        };
        app.switch_inspect.side = SwitchSide::Rear;
        app.switch_inspect.selected_port_idx = 1;
        press(&mut app, &mut world, KeyCode::Char('f'));
        let quick = app.switch_inspect.quick_cable.as_mut().unwrap();
        quick.selected_device = Some(target.owner);
        quick.selected_target_port_index = 0;
        press(&mut app, &mut world, KeyCode::Char('d'));
        assert_eq!(
            app.switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .selected_target_port_index,
            1
        );
        let original_cables = world.cables.len();
        press(&mut app, &mut world, KeyCode::Enter);
        assert!(
            app.switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .message
                .contains("transceiver saknas")
        );
        assert_eq!(world.cables.len(), original_cables);

        world.nodes[0].nics[1].transceiver = optic;
        press(&mut app, &mut world, KeyCode::Enter);
        assert!(
            app.switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .message
                .contains("reservkabel")
        );
        assert_eq!(world.port(target).unwrap().connected_cable, None);
        world
            .player_gear
            .spare_parts
            .push(crate::sim::SparePart::Cable {
                cable_type: CableType::MmfOm4,
                contamination: 0.0,
            });
        press(&mut app, &mut world, KeyCode::Char('r'));
        press(&mut app, &mut world, KeyCode::Enter);
        assert_eq!(world.cables.len(), original_cables + 1);
        assert!(!world.cables.last().unwrap().is_neatly_routed);
        assert_eq!(world.player_gear.count_cables(CableType::MmfOm4), 0);
    }

    #[test]
    fn quick_cabling_handles_rack_navigation_and_no_other_free_source() {
        let mut world = WorldState::demo();
        let mut app = AppState {
            mode: AppMode::SwitchInspect {
                rack_id: RackId(0),
                switch_id: SwitchId(0),
            },
            ..AppState::default()
        };
        app.switch_inspect.side = SwitchSide::Rear;
        app.switch_inspect.selected_port_idx = 1;
        press(&mut app, &mut world, KeyCode::Char('f'));
        let source = app
            .switch_inspect
            .quick_cable
            .as_ref()
            .unwrap()
            .source_port_id;
        press(&mut app, &mut world, KeyCode::Tab);
        let quick = app.switch_inspect.quick_cable.as_ref().unwrap();
        assert_eq!(quick.source_port_id, source);
        assert!(quick.message.contains("Inga andra lediga"));
        press(&mut app, &mut world, KeyCode::Char('e'));
        assert_eq!(
            app.switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .target_rack_id,
            RackId(1)
        );
        assert!(!press(&mut app, &mut world, KeyCode::Char('q')));
        assert_eq!(
            app.switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .target_rack_id,
            RackId(0)
        );
    }

    #[test]
    fn port_controls_clean_disconnect_and_connect_with_visible_errors() {
        let mut world = WorldState::demo();
        let initial_cables = world.cables.len();
        let mut app = AppState::default();
        press(&mut app, &mut world, KeyCode::Char('e'));
        press(&mut app, &mut world, KeyCode::Char('n'));
        press(&mut app, &mut world, KeyCode::Tab);
        press(&mut app, &mut world, KeyCode::Right);
        press(&mut app, &mut world, KeyCode::Char('c'));
        assert_eq!(
            world.nodes[0].nics[0].link_state,
            crate::sim::LinkState::Up { speed_gbps: 25 }
        );
        let cable_id = world.nodes[0].nics[0].connected_cable.unwrap();
        let was_neat = world
            .cables
            .iter()
            .find(|c| c.id == cable_id)
            .unwrap()
            .is_neatly_routed;
        press(&mut app, &mut world, KeyCode::Char('v'));
        assert_ne!(
            world
                .cables
                .iter()
                .find(|c| c.id == cable_id)
                .unwrap()
                .is_neatly_routed,
            was_neat
        );
        press(&mut app, &mut world, KeyCode::Char('x'));
        press(&mut app, &mut world, KeyCode::Enter);
        assert!(matches!(app.mode, AppMode::Network { .. }));
        assert_eq!(app.network.source, Some(world.nodes[0].nics[0].id));
        press(&mut app, &mut world, KeyCode::Enter);
        assert!(app.network.message.contains("två olika portar"));
        assert_eq!(world.cables.len(), initial_cables - 1);
        press(&mut app, &mut world, KeyCode::Down);
        press(&mut app, &mut world, KeyCode::Down);
        press(&mut app, &mut world, KeyCode::Down);
        press(&mut app, &mut world, KeyCode::Enter);
        assert_eq!(world.cables.len(), initial_cables);
        assert!(app.network.message.contains("ansluten"));
        press(&mut app, &mut world, KeyCode::Esc);
        assert!(matches!(app.mode, AppMode::Server { .. }));
        press(&mut app, &mut world, KeyCode::Esc);
        assert!(matches!(app.mode, AppMode::Inspect { .. }));
    }

    #[test]
    fn inspect_controls_are_scoped_to_the_chosen_rack() {
        let mut world = WorldState::demo();
        let mut app = AppState::default();
        press(&mut app, &mut world, KeyCode::Char('e'));
        assert!(matches!(
            app.mode,
            AppMode::Inspect {
                rack_id: RackId(0),
                ..
            }
        ));
        for _ in 0..42 {
            if matches!(
                app.mode,
                AppMode::Inspect {
                    selected_node_index: 1,
                    ..
                }
            ) {
                break;
            }
            press(&mut app, &mut world, KeyCode::Down);
        }
        press(&mut app, &mut world, KeyCode::Char(' '));
        assert!(world.nodes[0].power_state.is_powered());
        assert!(!world.nodes[1].power_state.is_powered());
        assert!(world.nodes[2].power_state.is_powered());
        press(&mut app, &mut world, KeyCode::Esc);
        assert!(matches!(app.mode, AppMode::Default));
        assert_eq!((world.player.x, world.player.y), (4, 3));
        assert!(press(&mut app, &mut world, KeyCode::Char('q')));
    }

    #[test]
    fn rack_marker_visits_empty_slots_and_zoom_and_clicks_work() {
        let mut world = WorldState::demo();
        let mut app = AppState::default();
        press(&mut app, &mut world, KeyCode::Char('e'));
        press(&mut app, &mut world, KeyCode::Home);
        press(&mut app, &mut world, KeyCode::Char(' '));
        assert!(app.notice.is_some() || !world.nodes[0].power_state.is_powered());
        assert_eq!(app.rack_zoom, RackZoomLevel::Standard);
        press(&mut app, &mut world, KeyCode::Char('+'));
        assert_eq!(app.rack_zoom, RackZoomLevel::Detailed);
        press(&mut app, &mut world, KeyCode::Char('-'));
        press(&mut app, &mut world, KeyCode::Char('-'));
        assert_eq!(app.rack_zoom, RackZoomLevel::Overview);

        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(120, 40)).unwrap();
        terminal
            .draw(|frame| crate::ui::draw(frame, &world, &mut app))
            .unwrap();
        let (rect, slot) = app.rack_slot_hitboxes[5];
        app.handle_mouse(
            &mut world,
            crossterm::event::MouseEvent {
                kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
                column: rect.x + 3,
                row: rect.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert_eq!(app.selected_u_slot, Some(slot));
        let zoom_in = app.rack_zoom_in_hitbox.expect("zoom button");
        app.handle_mouse(
            &mut world,
            crossterm::event::MouseEvent {
                kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
                column: zoom_in.x,
                row: zoom_in.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert_eq!(app.rack_zoom, RackZoomLevel::Standard);
    }

    #[test]
    fn place_mode_mounts_in_batches_and_cancel_preserves_world() {
        let mut world = WorldState::demo();
        let mut app = AppState {
            mode: AppMode::Inspect {
                rack_id: RackId(1),
                selected_node_index: 0,
            },
            selected_u_slot: Some(0),
            ..AppState::default()
        };
        let initial_count = world.available_rack_items().len();
        let rack_occupancy_before = world.racks[1]
            .slots
            .iter()
            .map(|slot| !matches!(slot, crate::sim::RackSlot::Empty))
            .collect::<Vec<_>>();
        assert!(initial_count >= 2);

        press(&mut app, &mut world, KeyCode::Char('m'));
        assert!(app.rack_place.active);
        press(&mut app, &mut world, KeyCode::Esc);
        assert!(!app.rack_place.active);
        assert_eq!(world.available_rack_items().len(), initial_count);
        assert_eq!(
            world.racks[1]
                .slots
                .iter()
                .map(|slot| !matches!(slot, crate::sim::RackSlot::Empty))
                .collect::<Vec<_>>(),
            rack_occupancy_before
        );

        press(&mut app, &mut world, KeyCode::Char('m'));
        // Enter the first available category, then place its selected item.
        press(&mut app, &mut world, KeyCode::Enter);
        assert!(app.rack_place.active_category.is_some());
        press(&mut app, &mut world, KeyCode::Enter);
        assert!(app.rack_place.active);
        assert_eq!(world.available_rack_items().len(), initial_count - 1);
        assert!(matches!(
            world.racks[1].slots[0],
            crate::sim::RackSlot::Occupied {
                is_bottom_u: true,
                ..
            }
        ));

        press(&mut app, &mut world, KeyCode::Enter);
        assert!(world.available_rack_items().len() <= initial_count - 1);
        assert!(app.rack_place.active);

        let loose_before_cancel = world.available_rack_items().len();
        let mounted_before_cancel = world.nodes.len() + world.switches.len();
        press(&mut app, &mut world, KeyCode::Esc);
        assert!(!app.rack_place.active);
        assert_eq!(world.available_rack_items().len(), loose_before_cancel);
        assert_eq!(
            world.nodes.len() + world.switches.len(),
            mounted_before_cancel
        );
    }

    #[test]
    fn place_mode_renders_controls_and_preview_at_large_and_small_sizes() {
        let world = WorldState::demo();
        for (width, height) in [(120, 40), (40, 12), (1, 1)] {
            let mut app = AppState {
                mode: AppMode::Inspect {
                    rack_id: RackId(1),
                    selected_node_index: 0,
                },
                selected_u_slot: Some(0),
                rack_place: RackPlaceModeState {
                    active: true,
                    active_category: Some(MountCategory::Servers),
                    ..RackPlaceModeState::default()
                },
                ..AppState::default()
            };
            let mut terminal =
                ratatui::Terminal::new(ratatui::backend::TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| crate::ui::draw(frame, &world, &mut app))
                .unwrap();
            if width == 120 {
                let buffer = terminal.backend().buffer();
                let screen = (0..buffer.area.height)
                    .map(|y| {
                        (0..buffer.area.width)
                            .map(|x| buffer[(x, y)].symbol())
                            .collect::<String>()
                    })
                    .collect::<Vec<_>>()
                    .join("\n");
                assert!(screen.contains("Place out"));
                assert!(screen.contains("Cancel"));
                assert!(screen.contains("[PREVIEW]"));
            }
        }
    }

    #[test]
    fn rack_view_renders_on_small_terminals_at_all_zoom_levels() {
        let world = WorldState::demo();
        for zoom in [
            RackZoomLevel::Overview,
            RackZoomLevel::Standard,
            RackZoomLevel::Detailed,
        ] {
            for (w, h) in [(1, 1), (40, 12), (60, 20)] {
                let mut app = AppState {
                    mode: AppMode::Inspect {
                        rack_id: RackId(0),
                        selected_node_index: 0,
                    },
                    rack_zoom: zoom,
                    ..AppState::default()
                };
                let mut terminal =
                    ratatui::Terminal::new(ratatui::backend::TestBackend::new(w, h)).unwrap();
                terminal
                    .draw(|frame| crate::ui::draw(frame, &world, &mut app))
                    .unwrap();
            }
        }
    }

    #[test]
    fn empty_rack_is_safe_to_navigate_and_toggle() {
        let mut world = WorldState::demo();
        let mut app = AppState {
            mode: AppMode::Inspect {
                rack_id: RackId(99),
                selected_node_index: 0,
            },
            ..AppState::default()
        };
        press(&mut app, &mut world, KeyCode::Down);
        press(&mut app, &mut world, KeyCode::Up);
        press(&mut app, &mut world, KeyCode::Char(' '));
        assert!(matches!(
            app.mode,
            AppMode::Inspect {
                selected_node_index: 0,
                ..
            }
        ));
    }

    #[test]
    fn movement_can_reach_and_inspect_another_rack() {
        let mut world = WorldState::demo();
        let mut app = AppState::default();
        press(&mut app, &mut world, KeyCode::Char('s'));
        for _ in 0..6 {
            press(&mut app, &mut world, KeyCode::Char('d'));
        }
        press(&mut app, &mut world, KeyCode::Up);
        assert_eq!((world.player.x, world.player.y), (10, 4));
        press(&mut app, &mut world, KeyCode::Char('e'));
        assert!(matches!(
            app.mode,
            AppMode::Inspect {
                rack_id: RackId(1),
                ..
            }
        ));
        press(&mut app, &mut world, KeyCode::Char(' '));
        assert!(!world.nodes[2].power_state.is_powered());
        assert!(world.nodes[0].power_state.is_powered());
        press(&mut app, &mut world, KeyCode::Backspace);
        assert_eq!((world.player.x, world.player.y), (10, 4));
    }

    #[test]
    fn cooling_panel_controls_selected_unit_and_preserves_position() {
        let mut world = WorldState::demo();
        world.player.x = 16;
        world.player.y = 1;
        world.player.facing = Direction::East;
        world.cooling_units[1].filter_clog_pct = 80.0;
        let mut app = AppState::default();
        press(&mut app, &mut world, KeyCode::Char('e'));
        assert!(matches!(
            app.mode,
            AppMode::InspectCooling {
                cooling_id: CoolingId(1)
            }
        ));
        press(&mut app, &mut world, KeyCode::Down);
        press(&mut app, &mut world, KeyCode::Right);
        press(&mut app, &mut world, KeyCode::Char('r'));
        assert_eq!(world.cooling_units[1].target_supply_temp_c, 19.0);
        assert_eq!(world.cooling_units[1].fan_speed_pct, 80.0);
        assert_eq!(world.cooling_units[1].filter_clog_pct, 0.0);
        assert_eq!(world.cooling_units[0].target_supply_temp_c, 20.0);
        assert_eq!(world.cooling_units[0].fan_speed_pct, 75.0);
        for _ in 0..50 {
            press(&mut app, &mut world, KeyCode::Down);
            press(&mut app, &mut world, KeyCode::Left);
        }
        assert_eq!(world.cooling_units[1].target_supply_temp_c, 14.0);
        assert_eq!(world.cooling_units[1].fan_speed_pct, 0.0);
        for _ in 0..50 {
            press(&mut app, &mut world, KeyCode::Up);
            press(&mut app, &mut world, KeyCode::Right);
        }
        assert_eq!(world.cooling_units[1].target_supply_temp_c, 28.0);
        assert_eq!(world.cooling_units[1].fan_speed_pct, 100.0);
        press(&mut app, &mut world, KeyCode::Esc);
        assert!(matches!(app.mode, AppMode::Default));
        assert_eq!((world.player.x, world.player.y), (16, 1));
    }
}
