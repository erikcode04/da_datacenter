mod cooling_view;
mod customer_view;
mod external_rack_picker;
mod floor_view;
mod inventory_view;
pub mod item_sprites;
mod layout;
mod loading_dock_view;
mod network_view;
mod procurement_view;
mod quick_cable_view;
mod rack_view;
mod repair_view;
mod server_view;
mod switch_view;
mod telemetry;

use crate::{
    app::{AppMode, AppState},
    sim::WorldState,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    widgets::{Clear, Paragraph},
};

pub fn draw(frame: &mut Frame, world: &WorldState, app: &mut AppState) {
    match app.mode {
        AppMode::Default => floor_view::render(frame, frame.area(), world, &mut app.camera),
        AppMode::Inspect {
            rack_id,
            selected_node_index,
        } => {
            let [dashboard, footer] = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(0), Constraint::Length(1)])
                .areas(frame.area());
            let areas = layout::split(dashboard, app.rack_place.active);
            let slot = crate::app::resolve_u_slot(
                world,
                rack_id,
                selected_node_index,
                app.selected_u_slot,
            );
            let node = world
                .node_index_in_rack(rack_id, slot)
                .unwrap_or(usize::MAX);
            if areas.header.height > 0 {
                rack_view::render_header(frame, areas.header, world, rack_id, app);
            } else {
                app.rack_zoom_in_hitbox = None;
                app.rack_zoom_out_hitbox = None;
            }
            rack_view::render(frame, areas.rack, world, rack_id, selected_node_index, app);
            telemetry::render(frame, areas.telemetry, world, rack_id, node);
            if areas.inspect.height >= 3 {
                rack_view::render_inspect(
                    frame,
                    areas.inspect,
                    world,
                    rack_id,
                    selected_node_index,
                    app,
                );
            }
            frame.render_widget(
                Paragraph::new(if app.rack_place.active {
                    "[↑/↓, K/J] Välj enhet [Shift+↑/↓, PgUp/PgDn, Home/End] Flytta U [Enter] Place out [Esc] Cancel"
                } else {
                    "[↑/↓/Klick] Välj U [+/-] Zoom [M] Montera [Space] Ström [N] Servervy [B] Underhåll [U] Ta ut [I] Inventory [Esc] Golv"
                }),
                footer,
            );
        }
        AppMode::InspectCooling { cooling_id } => {
            cooling_view::render(frame, frame.area(), world, cooling_id);
        }
        AppMode::Network { .. } => network_view::render(frame, frame.area(), world, &app.network),
        AppMode::Inventory => inventory_view::render(frame, frame.area(), world, app),
        AppMode::Procurement => {
            procurement_view::render(frame, frame.area(), world, &mut app.procurement)
        }
        AppMode::LoadingDock => {
            loading_dock_view::render(frame, frame.area(), world, &mut app.loading_dock)
        }
        AppMode::Server {
            rack_id,
            selected_node_index,
        } => server_view::render(
            frame,
            frame.area(),
            world,
            rack_id,
            selected_node_index,
            &mut app.server,
        ),
        AppMode::SwitchInspect { rack_id, switch_id } => {
            if let Some(quick) = app.switch_inspect.quick_cable.as_mut() {
                quick_cable_view::render(frame, frame.area(), world, quick);
            } else {
                switch_view::render(
                    frame,
                    frame.area(),
                    world,
                    rack_id,
                    switch_id,
                    &mut app.switch_inspect,
                );
            }
        }
        AppMode::CustomerInspect => {
            if let Some(quick) = app.customer.quick_cable.as_mut() {
                quick_cable_view::render(frame, frame.area(), world, quick);
            } else {
                customer_view::render(frame, frame.area(), world, &mut app.customer);
            }
        }
        AppMode::Repair {
            rack_id,
            selected_node_index,
        } => repair_view::render(
            frame,
            frame.area(),
            world,
            rack_id,
            selected_node_index,
            app.repair_selected,
            &app.repair_message,
        ),
    }
    if let Some(notice) = &app.notice {
        let area = frame.area();
        if area.height > 0 {
            let line = Rect::new(area.x, area.y + area.height - 1, area.width, 1);
            frame.render_widget(Clear, line);
            frame.render_widget(
                Paragraph::new(notice.as_str())
                    .style(ratatui::style::Style::default().fg(ratatui::style::Color::Yellow)),
                line,
            );
        }
    }
}

struct DashboardAreas {
    header: Rect,
    rack: Rect,
    telemetry: Rect,
    inspect: Rect,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::RackId;
    use ratatui::{Terminal, backend::TestBackend};

    fn screen(terminal: &Terminal<TestBackend>) -> String {
        let buffer = terminal.backend().buffer();
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn customer_view_selects_ports_connects_and_returns_to_panel() {
        use crate::sim::{DeviceId, SwitchId};
        use crossterm::event::{
            KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
        };
        let mut world = WorldState::demo();
        let mut app = AppState {
            mode: AppMode::CustomerInspect,
            ..AppState::default()
        };
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        let mouse = |kind, rect: Rect| MouseEvent {
            kind,
            column: rect.x,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        };
        let mut terminal = Terminal::new(TestBackend::new(150, 40)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let text = screen(&terminal);
        for expected in [
            "10.0.0.100/24",
            "10.0.0.0/24",
            "10.0.0.254",
            "CLIENT PORT-MENY",
            "cust0",
            "cust1",
            "cust-oob",
            "[F] Extern",
            "[Enter] Portpanel",
            "[X] Koppla",
            "[G] Transceiver",
            "[C] Rengör",
            "[A] Admin",
        ] {
            assert!(text.contains(expected), "missing {expected}");
        }
        let row = app
            .customer
            .port_rects
            .iter()
            .find(|(index, _)| *index == 1)
            .unwrap()
            .1;
        app.handle_mouse(&mut world, mouse(MouseEventKind::Moved, row));
        assert_eq!(app.customer.selected_port, 1);
        let source = world.customer_demarc.as_ref().unwrap().ports[1].id;
        app.handle_key(&mut world, key(KeyCode::Enter));
        assert!(matches!(app.mode, AppMode::Network { .. }));
        assert_eq!(world.ports().nth(app.network.selected).unwrap().id, source);
        assert_eq!(app.network.source, None);
        app.handle_key(&mut world, key(KeyCode::Esc));
        assert!(matches!(app.mode, AppMode::CustomerInspect));

        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let button = app
            .customer
            .action_rects
            .iter()
            .find(|(code, _)| *code == KeyCode::Char('f'))
            .unwrap()
            .1;
        app.handle_mouse(
            &mut world,
            mouse(MouseEventKind::Down(MouseButton::Left), button),
        );
        assert!(
            app.customer
                .quick_cable
                .as_ref()
                .unwrap()
                .external_picker_open
        );
        assert_eq!(
            app.customer.quick_cable.as_ref().unwrap().source_port_id,
            source
        );
        app.handle_key(&mut world, key(KeyCode::Esc));
        assert!(app.customer.quick_cable.is_none());
        app.handle_key(&mut world, key(KeyCode::Char('f')));
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("CUST-DEMARC-01 (cust1)"));
        let position = world.rack_position(RackId(0)).unwrap();
        let tile = app
            .customer
            .quick_cable
            .as_ref()
            .unwrap()
            .hitboxes
            .picker_tiles
            .iter()
            .find(|(pos, _)| *pos == position)
            .unwrap()
            .1;
        app.handle_mouse(
            &mut world,
            mouse(MouseEventKind::Down(MouseButton::Left), tile),
        );
        assert!(
            !app.customer
                .quick_cable
                .as_ref()
                .unwrap()
                .external_picker_open
        );
        assert!(!app.handle_key(&mut world, key(KeyCode::Char('q'))));
        // Q changes rack; choose rack 0 again before selecting its switch.
        app.handle_key(&mut world, key(KeyCode::Char('e')));
        for _ in 0..10 {
            if app.customer.quick_cable.as_ref().unwrap().selected_device
                == Some(DeviceId::Switch(SwitchId(0)))
            {
                break;
            }
            app.handle_key(&mut world, key(KeyCode::Char('s')));
        }
        assert_eq!(
            app.customer.quick_cable.as_ref().unwrap().selected_device,
            Some(DeviceId::Switch(SwitchId(0)))
        );
        app.handle_key(&mut world, key(KeyCode::Tab));
        assert_eq!(
            app.customer.quick_cable.as_ref().unwrap().source_port_id,
            source
        );
        let stock = world.player_gear.spare_parts.len();
        app.handle_key(&mut world, key(KeyCode::Enter));
        assert!(
            world.port(source).unwrap().connected_cable.is_some(),
            "{}",
            app.customer.quick_cable.as_ref().unwrap().message
        );
        assert_eq!(world.player_gear.spare_parts.len(), stock - 1);
        app.handle_key(&mut world, key(KeyCode::Esc));
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("TOR-SW-01 (sw1)"));
        app.handle_key(&mut world, key(KeyCode::Char('x')));
        assert!(world.port(source).unwrap().connected_cable.is_none());
        assert_eq!(world.player_gear.spare_parts.len(), stock);
        app.handle_key(&mut world, key(KeyCode::Char('a')));
        assert!(!world.port(source).unwrap().admin_up);
    }

    #[test]
    fn customer_view_handles_small_terminals_and_invalid_ip() {
        let mut world = WorldState::demo();
        world.contracts[0].customer_ip_cidr = "10.0.0.1/33".into();
        let mut app = AppState {
            mode: AppMode::CustomerInspect,
            ..AppState::default()
        };
        let mut terminal = Terminal::new(TestBackend::new(150, 40)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("SAKNAS / OGILTIGT"));
        for (width, height) in [(1, 1), (12, 4), (40, 10)] {
            let mut small = Terminal::new(TestBackend::new(width, height)).unwrap();
            small.draw(|frame| draw(frame, &world, &mut app)).unwrap();
        }
    }

    #[test]
    fn procurement_and_dock_support_mouse_keyboard_and_small_screens() {
        use crate::sim::{CableType, Direction, OrderStatus};
        use crossterm::event::{
            KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
        };
        let mut world = WorldState::demo();
        world.player.x = 24;
        world.player.y = 3;
        world.player.facing = Direction::North;
        let mut app = AppState::default();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        let click = |rect: Rect| MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        };
        app.handle_key(&mut world, key(KeyCode::Char('e')));
        assert!(matches!(app.mode, AppMode::Procurement));
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("BESTÄLLNINGSKONTOR"));
        let tab = app
            .procurement
            .tabs
            .iter()
            .find(|(index, _)| *index == 3)
            .unwrap()
            .1;
        app.handle_mouse(&mut world, click(tab));
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let index = app
            .procurement
            .entries()
            .iter()
            .position(|entry| entry.name == "MMF OM4")
            .unwrap();
        let row = app
            .procurement
            .items
            .iter()
            .find(|(item, _)| *item == index)
            .unwrap()
            .1;
        app.handle_mouse(&mut world, click(row));
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("MMF OM4"));
        let plus = app.procurement.plus_button.unwrap();
        app.handle_mouse(&mut world, click(plus));
        assert_eq!(app.procurement.quantity, 5);
        let money = world.balance;
        let order_button = app.procurement.order_button.unwrap();
        app.handle_mouse(&mut world, click(order_button));
        assert_eq!(world.balance, money - 800.0);
        assert_eq!(world.pending_orders.len(), 1);
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("Anländer om 8s"));
        let empty = floor_view::pixel(&world, 24, 9, 3, 6, true);
        for _ in 0..8 {
            world.tick();
        }
        assert_eq!(world.pending_orders[0].status, OrderStatus::ReadyAtDock);
        assert_ne!(floor_view::pixel(&world, 24, 9, 3, 6, true), empty);
        app.handle_key(&mut world, key(KeyCode::Esc));
        world.player.x = 24;
        world.player.y = 8;
        world.player.facing = Direction::South;
        app.handle_key(&mut world, key(KeyCode::Char('e')));
        assert!(matches!(app.mode, AppMode::LoadingDock));
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("REDO ATT HÄMTA"));
        let stock = world.player_gear.count_cables(CableType::MmfOm4);
        let claim = app.loading_dock.claim_button.unwrap();
        app.handle_mouse(&mut world, click(claim));
        assert_eq!(world.player_gear.count_cables(CableType::MmfOm4), stock + 5);
        assert!(app.loading_dock.message.contains("Hämtade 5"));
        assert!(world.pending_orders.is_empty());
        world
            .place_order(crate::sim::CatalogItemKind::CoolingFan, 1)
            .unwrap();
        world
            .place_order(crate::sim::CatalogItemKind::Cable(CableType::Cat6A), 1)
            .unwrap();
        for _ in 0..8 {
            world.tick();
        }
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let all = app.loading_dock.claim_all_button.unwrap();
        app.handle_mouse(&mut world, click(all));
        assert!(world.pending_orders.is_empty());
        assert!(app.loading_dock.message.contains("Hämtade 2 leveranser"));
        for mode in [AppMode::Procurement, AppMode::LoadingDock] {
            app.mode = mode;
            for (width, height) in [(1, 1), (25, 8), (80, 24)] {
                let mut small = Terminal::new(TestBackend::new(width, height)).unwrap();
                small.draw(|frame| draw(frame, &world, &mut app)).unwrap();
            }
        }
    }

    #[test]
    fn floor_placement_prompt_and_controls_track_stock() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut world = WorldState::demo();
        world.player.x = 4;
        world.player.y = 5;
        world.player.facing = crate::sim::Direction::South;
        let mut app = AppState::default();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        let mut terminal = Terminal::new(TestBackend::new(150, 40)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("Placera rack (Lager: 3)"));
        app.handle_key(&mut world, key(KeyCode::Char('p')));
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("RACK-04"));
        assert!(screen(&terminal).contains("Rack i lager: 2"));
        app.handle_key(&mut world, key(KeyCode::Char('e')));
        assert!(matches!(
            app.mode,
            AppMode::Inspect {
                rack_id: RackId(3),
                ..
            }
        ));
        app.handle_key(&mut world, key(KeyCode::Char('b')));
        assert!(matches!(
            app.mode,
            AppMode::Repair {
                rack_id: RackId(3),
                ..
            }
        ));
        app.handle_key(&mut world, key(KeyCode::Enter));
        assert!(
            world.racks[3]
                .slots
                .iter()
                .any(|slot| matches!(slot, crate::sim::RackSlot::BlankingPanel))
        );
        app.handle_key(&mut world, key(KeyCode::Esc));
        app.handle_key(&mut world, key(KeyCode::Esc));
        world.player.x = 9;
        world.player.y = 5;
        world.player.facing = crate::sim::Direction::South;
        world.player_gear.racks_in_inventory = 0;
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("Inga rack kvar i lager"));
        app.handle_key(&mut world, key(KeyCode::Char('p')));
        assert!(app.notice.as_ref().unwrap().contains("inga rack kvar"));
        app.handle_key(&mut world, key(KeyCode::Char('i')));
        app.inventory_category = 2;
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("Rackskåp"));
        assert!(screen(&terminal).contains("x0"));
        app.handle_key(&mut world, key(KeyCode::Esc));
        world.player_gear.racks_in_inventory = 1;
        app.handle_key(&mut world, key(KeyCode::Char('p')));
        assert!(app.notice.as_ref().unwrap().contains("placerat"));
        assert!(matches!(
            world.floor.tile(9, 6),
            Some(crate::sim::Tile::Rack(_))
        ));
        assert_eq!(world.player_gear.racks_in_inventory, 0);
    }

    #[test]
    fn floor_pickup_shows_context_and_updates_inventory() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut world = WorldState::demo();
        let mut app = AppState::default();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        let mut terminal = Terminal::new(TestBackend::new(150, 40)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(!screen(&terminal).contains("[U] Plocka upp rack"));
        app.handle_key(&mut world, key(KeyCode::Char('u')));
        assert!(app.notice.as_ref().unwrap().contains("monterad hårdvara"));
        world.player.x = 4;
        world.player.y = 5;
        world.player.facing = crate::sim::Direction::South;
        app.handle_key(&mut world, key(KeyCode::Char('p')));
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("[U] Plocka upp rack"));
        app.handle_key(&mut world, key(KeyCode::Char('u')));
        assert!(app.notice.as_ref().unwrap().contains("RACK-04"));
        app.handle_key(&mut world, key(KeyCode::Char('i')));
        app.inventory_category = 2;
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(
            screen(&terminal)
                .lines()
                .any(|line| line.contains("Rackskåp") && line.contains("x3"))
        );
        app.handle_key(&mut world, key(KeyCode::Esc));
        app.handle_key(&mut world, key(KeyCode::Char('p')));
        assert!(world.interactable_in_front().is_some());
    }

    #[test]
    fn repair_view_mounts_from_inventory_and_unmounts_with_u() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut world = WorldState::demo();
        world.player.x = 4;
        world.player.y = 5;
        world.player.facing = crate::sim::Direction::South;
        let mut app = AppState::default();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.handle_key(&mut world, key(KeyCode::Char('p')));
        app.handle_key(&mut world, key(KeyCode::Char('e')));
        app.handle_key(&mut world, key(KeyCode::Char('b')));
        app.handle_key(&mut world, key(KeyCode::Char('m')));
        assert!(app.repair_message.contains("inventariet"));
        app.handle_key(&mut world, key(KeyCode::Char('i')));
        app.handle_key(&mut world, key(KeyCode::Tab));
        app.handle_key(&mut world, key(KeyCode::Tab));
        app.handle_key(&mut world, key(KeyCode::Enter));
        app.handle_key(&mut world, key(KeyCode::Esc));
        assert!(matches!(app.mode, AppMode::Repair { .. }));
        app.handle_key(&mut world, key(KeyCode::Char('m')));
        assert!(world.player_gear.loose_switches.is_empty());
        assert_eq!(
            world.racks[3]
                .slots
                .iter()
                .filter(|s| matches!(s, crate::sim::RackSlot::Occupied { .. }))
                .count(),
            1
        );
        let mut terminal = Terminal::new(TestBackend::new(150, 40)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let last = world.repair_options(RackId(3), 0).len() - 1;
        for _ in 0..60 {
            if app.repair_selected == last {
                break;
            }
            app.handle_key(&mut world, key(KeyCode::Up));
        }
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("LEAF-SW-04 [1U] — [U] ta ut"));
        app.handle_key(&mut world, key(KeyCode::Char('u')));
        assert_eq!(world.player_gear.loose_switches.len(), 1);
    }

    #[test]
    fn inventory_navigation_renders_details_and_restores_rack() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut world = WorldState::demo();
        let mut app = AppState::default();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.handle_key(&mut world, key(KeyCode::Char('i')));
        assert!(matches!(app.mode, AppMode::Inventory));
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("OSKYDDAD"));
        assert!(screen(&terminal).contains("ESD-armband"));
        app.handle_key(&mut world, key(KeyCode::Enter));
        assert!(world.player_gear.esd_wrist_strap_equipped);
        app.handle_key(&mut world, key(KeyCode::Char('w')));
        assert!(!world.player_gear.esd_wrist_strap_equipped);
        app.handle_key(&mut world, key(KeyCode::Tab));
        app.handle_key(&mut world, key(KeyCode::Tab));
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("LEAF-SW-04"));
        assert!(screen(&terminal).contains("NODE-05-APP"));
        assert!(screen(&terminal).contains("LeafToR"));
        app.handle_key(&mut world, key(KeyCode::Enter));
        assert!(app.inventory_choice.is_some());
        assert!(app.notice.as_ref().unwrap().contains("[M]"));
        app.handle_key(&mut world, key(KeyCode::Esc));
        assert!(matches!(app.mode, AppMode::Default));
        app.handle_key(&mut world, key(KeyCode::Char('e')));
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
            app.handle_key(&mut world, key(KeyCode::Down));
        }
        app.rack_scroll = Some(8);
        app.handle_key(&mut world, key(KeyCode::Char('i')));
        app.handle_key(&mut world, key(KeyCode::Char('i')));
        assert!(matches!(
            app.mode,
            AppMode::Inspect {
                rack_id: RackId(0),
                selected_node_index: 1
            }
        ));
        assert_eq!(app.rack_scroll, Some(8));
        for (w, h) in [(1, 1), (20, 8), (80, 24)] {
            app.handle_key(&mut world, key(KeyCode::Char('i')));
            let mut t = Terminal::new(TestBackend::new(w, h)).unwrap();
            t.draw(|frame| draw(frame, &world, &mut app)).unwrap();
            app.handle_key(&mut world, key(KeyCode::Esc));
        }
    }

    #[test]
    fn inventory_hover_updates_preview_and_keeps_keyboard_selection_working() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
        let mut world = WorldState::demo();
        let mut app = AppState::default();
        app.handle_key(
            &mut world,
            KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE),
        );
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let image = |terminal: &Terminal<TestBackend>| {
            let buffer = terminal.backend().buffer();
            (7..15)
                .flat_map(|y| {
                    (80..96).map(move |x| {
                        let cell = &buffer[(x, y)];
                        (cell.fg, cell.bg)
                    })
                })
                .collect::<Vec<_>>()
        };
        let esd_image = image(&terminal);
        let rect = app.inventory_hitboxes[1].1;
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::Moved,
                column: rect.x,
                row: rect.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert_eq!(app.inventory_selected, 1);
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("Optisk effektmätare"));
        assert_ne!(esd_image, image(&terminal));
        app.handle_key(&mut world, KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        assert_eq!(app.inventory_selected, 2);
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("One-Click Cleaner"));
        assert_ne!(
            app.inventory_choice.as_ref().map(|entry| entry.kind),
            Some(crate::sim::InventoryItemKind::OneClickCleaner)
        );
    }

    #[test]
    fn inventory_hover_respects_scrolling_and_small_screen_fallback() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};
        let mut world = WorldState::demo();
        let mut app = AppState::default();
        app.handle_key(
            &mut world,
            KeyEvent::new(KeyCode::Char('i'), KeyModifiers::NONE),
        );
        let mut terminal = Terminal::new(TestBackend::new(80, 21)).unwrap();
        for _ in 0..15 {
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
            app.handle_key(&mut world, KeyEvent::new(KeyCode::Down, KeyModifiers::NONE));
        }
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(app.inventory_scroll > 0);
        assert!(!screen(&terminal).contains(" ITEM "));
        let (index, rect) = app.inventory_hitboxes[0];
        let scroll = app.inventory_scroll;
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::Moved,
                column: rect.x,
                row: rect.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert_eq!(app.inventory_selected, index);
        assert_eq!(app.inventory_scroll, scroll);
        assert!(screen(&terminal).contains("Antal: x"));
    }

    #[test]
    fn rack_mount_switch_preview_shows_inventory_sprite_and_hovered_item() {
        use crate::{
            app::{MountCategory, RackPlaceModeState},
            sim::{InventoryItemKind, SwitchId},
            ui::item_sprites::{render_sprite_lines, sprite_for_item},
        };
        use crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind};
        use ratatui::{style::Color, widgets::Paragraph};

        let mut world = WorldState::demo();
        world.player_gear.loose_switches[0].hostname = "TEST-SW-A".into();
        let mut second = world.player_gear.loose_switches[0].clone();
        second.id = SwitchId(999);
        second.hostname = "TEST-SW-B".into();
        world.player_gear.loose_switches.push(second);

        let mut app = AppState {
            mode: AppMode::Inspect {
                rack_id: RackId(1),
                selected_node_index: 0,
            },
            selected_u_slot: Some(0),
            rack_place: RackPlaceModeState {
                active: true,
                active_category: Some(MountCategory::Switches),
                ..RackPlaceModeState::default()
            },
            ..AppState::default()
        };
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("1U • TEST-SW-A"));

        let inspect = layout::split(Rect::new(0, 0, 120, 39), true).inspect;
        let sprite_x = inspect.right() - 1 - 20 + 2;
        let sprite_y = inspect.y + 2;
        let mut reference = Terminal::new(TestBackend::new(16, 8)).unwrap();
        reference
            .draw(|frame| {
                frame.render_widget(
                    Paragraph::new(render_sprite_lines(
                        &sprite_for_item(InventoryItemKind::LooseSwitch),
                        Color::Rgb(26, 30, 40),
                    )),
                    frame.area(),
                );
            })
            .unwrap();
        for y in 0..8 {
            for x in 0..16 {
                assert_eq!(
                    terminal.backend().buffer()[(sprite_x + x, sprite_y + y)],
                    reference.backend().buffer()[(x, y)]
                );
            }
        }

        let rect = app.rack_place.place_item_rects[1].1;
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::Moved,
                column: rect.x,
                row: rect.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert_eq!(app.rack_place.selected_item_index, 1);
        assert!(screen(&terminal).contains("1U • TEST-SW-B"));
        assert!(screen(&terminal).contains("[PREVIEW] TEST-SW-B"));

        let mut narrow = Terminal::new(TestBackend::new(80, 40)).unwrap();
        narrow.draw(|frame| draw(frame, &world, &mut app)).unwrap();
        assert!(!screen(&narrow).contains("FÖRHANDSVISNING"));
        assert!(screen(&narrow).contains("TEST-SW-B"));
        assert!(screen(&narrow).contains("Place out"));
    }

    #[test]
    fn quick_cabling_connects_with_mouse_and_advances_source() {
        use crate::{
            app::SwitchSide,
            sim::{CableType, PortKind, SwitchId},
        };
        use crossterm::event::{
            KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
        };

        let mut world = WorldState::demo();
        let target = world.nodes[0].nics[1].id;
        world.disconnect_port(target).unwrap();
        let mut app = AppState {
            mode: AppMode::SwitchInspect {
                rack_id: RackId(0),
                switch_id: SwitchId(0),
            },
            ..AppState::default()
        };
        app.switch_inspect.side = SwitchSide::Rear;
        app.switch_inspect.selected_port_idx = 1;
        let mut terminal = Terminal::new(TestBackend::new(140, 40)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let button = app.switch_inspect.hitboxes.quick_cable.unwrap();
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: button.x,
                row: button.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let quick = app.switch_inspect.quick_cable.as_ref().unwrap();
        assert_eq!(quick.selected_device, Some(target.owner));
        assert_eq!(quick.source_port_id.kind, PortKind::Switch(1));
        let rack_rect = quick.hitboxes.rack_list.unwrap();
        let cable_rect = quick.hitboxes.cable_list.unwrap();
        let body = Rect::new(1, 2, 138, 37);
        let [left, right] =
            Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)])
                .areas(body);
        let [cables, target_panel] =
            Layout::vertical([Constraint::Percentage(30), Constraint::Percentage(70)]).areas(right);
        let inner = |rect: Rect| Rect::new(rect.x + 1, rect.y + 1, rect.width - 2, rect.height - 2);
        assert_eq!(rack_rect, inner(left));
        let cable_inner = inner(cables);
        assert_eq!(
            cable_rect,
            Rect::new(
                cable_inner.x,
                cable_inner.y + 1,
                cable_inner.width,
                cable_inner.height - 1
            )
        );
        assert_eq!(quick.hitboxes.ports[0].1.y, inner(target_panel).y);
        assert!(screen(&terminal).contains("MMF OM4"));
        let port_rect = quick
            .hitboxes
            .ports
            .iter()
            .find(|(id, _)| *id == target)
            .unwrap()
            .1;
        let stock = world.player_gear.count_cables(CableType::MmfOm4);
        let cable_count = world.cables.len();
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: port_rect.x,
                row: port_rect.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert_eq!(world.player_gear.count_cables(CableType::MmfOm4), stock - 1);
        assert_eq!(world.cables.len(), cable_count + 1);
        let cable = world.cables.last().unwrap();
        assert_eq!(
            (cable.end_a.kind, cable.end_b),
            (PortKind::Switch(1), target)
        );
        assert!(cable.is_neatly_routed);

        app.handle_key(&mut world, KeyEvent::new(KeyCode::Tab, KeyModifiers::NONE));
        assert_eq!(
            app.switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .source_port_id
                .kind,
            PortKind::Switch(0)
        );
        app.handle_key(&mut world, KeyEvent::new(KeyCode::Esc, KeyModifiers::NONE));
        assert!(app.switch_inspect.quick_cable.is_none());
        assert_eq!(app.switch_inspect.side, SwitchSide::Rear);
        assert_eq!(app.switch_inspect.selected_port_idx, 0);
    }

    #[test]
    fn quick_cabling_layout_and_controls_handle_small_terminals() {
        use crate::{app::SwitchSide, sim::SwitchId};
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};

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
        app.handle_key(
            &mut world,
            KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE),
        );
        for (width, height) in [(140, 40), (80, 24), (40, 12), (1, 1)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
            if width == 40 {
                assert!(screen(&terminal).contains("MMF OM4"));
                assert!(
                    !app.switch_inspect
                        .quick_cable
                        .as_ref()
                        .unwrap()
                        .hitboxes
                        .ports
                        .is_empty()
                );
            }
        }
        let mut terminal = Terminal::new(TestBackend::new(140, 40)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let quick = app.switch_inspect.quick_cable.as_ref().unwrap();
        let rack_row = quick
            .hitboxes
            .devices
            .iter()
            .find(|(id, _)| Some(*id) != quick.selected_device)
            .unwrap()
            .1;
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::Moved,
                column: rack_row.x,
                row: rack_row.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let quick = app.switch_inspect.quick_cable.as_ref().unwrap();
        assert_eq!(
            quick.selected_device,
            quick
                .hitboxes
                .devices
                .iter()
                .find(|(_, rect)| rect.y == rack_row.y)
                .map(|(id, _)| *id)
        );
        let old_index = quick.selected_cable_index;
        let cable_list = quick.hitboxes.cable_list.unwrap();
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::ScrollDown,
                column: cable_list.x,
                row: cable_list.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert_ne!(
            app.switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .selected_cable_index,
            old_index
        );
    }

    #[test]
    fn external_rack_picker_preserves_state_and_selects_compatible_device() {
        use crate::{app::SwitchSide, sim::SwitchId};
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

        let mut world = WorldState::demo();
        let spine_port = world.switches[4].ports[0].id;
        world.disconnect_port(spine_port).unwrap();
        let mut app = AppState {
            mode: AppMode::SwitchInspect {
                rack_id: RackId(0),
                switch_id: SwitchId(0),
            },
            ..AppState::default()
        };
        app.switch_inspect.side = SwitchSide::Rear;
        app.switch_inspect.selected_port_idx = 1;
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.handle_key(&mut world, key(KeyCode::Char('f')));
        let source = app
            .switch_inspect
            .quick_cable
            .as_ref()
            .unwrap()
            .source_port_id;
        let cable = app
            .switch_inspect
            .quick_cable
            .as_ref()
            .unwrap()
            .cable_type();
        let player = (world.player.x, world.player.y, world.player.facing);
        app.handle_key(&mut world, key(KeyCode::Char('x')));
        assert!(
            app.switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .external_picker_open
        );
        app.handle_key(&mut world, key(KeyCode::Char('d')));
        app.handle_key(&mut world, key(KeyCode::Enter));
        assert!(
            app.switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .external_picker_open
        );
        assert_eq!(
            app.switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .target_rack_id,
            RackId(0)
        );
        app.handle_key(&mut world, key(KeyCode::Esc));
        let quick = app.switch_inspect.quick_cable.as_ref().unwrap();
        assert!(!quick.external_picker_open);
        assert_eq!(quick.target_rack_id, RackId(0));
        assert_eq!(quick.source_port_id, source);
        assert_eq!(quick.cable_type(), cable);
        assert_eq!(
            (world.player.x, world.player.y, world.player.facing),
            player
        );

        app.handle_key(&mut world, key(KeyCode::Char('x')));
        for _ in 0..5 {
            assert!(!app.handle_key(&mut world, key(KeyCode::Char('d'))));
        }
        let quick = app.switch_inspect.quick_cable.as_ref().unwrap();
        assert_eq!(quick.external_picker_cursor, (10, 3));
        assert_eq!(quick.external_picker_hovered_rack, Some(RackId(1)));
        app.handle_key(&mut world, key(KeyCode::Enter));
        let quick = app.switch_inspect.quick_cable.as_ref().unwrap();
        assert!(!quick.external_picker_open);
        assert_eq!(quick.target_rack_id, RackId(1));
        assert_eq!(quick.selected_device, Some(spine_port.owner));
        assert_eq!(quick.source_port_id, source);
        assert_eq!(quick.cable_type(), cable);
        assert_eq!(
            (world.player.x, world.player.y, world.player.facing),
            player
        );
        let stock = world.player_gear.count_cables(cable);
        app.handle_key(&mut world, key(KeyCode::Enter));
        assert_eq!(world.player_gear.count_cables(cable), stock - 1);
        assert_eq!(
            world.port(source).unwrap().connected_cable,
            world.port(spine_port).unwrap().connected_cable
        );
        assert!(world.port(source).unwrap().connected_cable.is_some());
    }

    #[test]
    fn external_rack_picker_map_mouse_and_responsive_layout() {
        use crate::{app::SwitchSide, sim::SwitchId};
        use crossterm::event::{
            KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
        };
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
        app.handle_key(
            &mut world,
            KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE),
        );
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let button = app
            .switch_inspect
            .quick_cable
            .as_ref()
            .unwrap()
            .hitboxes
            .external_button
            .unwrap();
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: button.x,
                row: button.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let quick = app.switch_inspect.quick_cable.as_ref().unwrap();
        let [left, right] =
            Layout::horizontal([Constraint::Percentage(35), Constraint::Percentage(65)])
                .areas(Rect::new(1, 1, 118, 38));
        let map = quick.hitboxes.picker_map.unwrap();
        assert_eq!(map.x, right.x + 1);
        assert_eq!(quick.hitboxes.picker_back.unwrap().x, left.x + 1);
        assert!(screen(&terminal).contains("RACK-01"));
        let empty = quick
            .hitboxes
            .picker_tiles
            .iter()
            .find(|(pos, _)| *pos == (6, 3))
            .unwrap()
            .1;
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::Moved,
                column: empty.x,
                row: empty.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(
            app.switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .external_picker_hovered_rack
                .is_none()
        );
        assert!(screen(&terminal).contains("Flytta markören"));
        let target = app
            .switch_inspect
            .quick_cable
            .as_ref()
            .unwrap()
            .hitboxes
            .picker_tiles
            .iter()
            .find(|(pos, _)| *pos == (15, 3))
            .unwrap()
            .1;
        assert_eq!((target.width, target.height), (4, 2));
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::Moved,
                column: target.x,
                row: target.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("RACK-03"));
        let target_after_hover = app
            .switch_inspect
            .quick_cable
            .as_ref()
            .unwrap()
            .hitboxes
            .picker_tiles
            .iter()
            .find(|(pos, _)| *pos == (15, 3))
            .unwrap()
            .1;
        assert_eq!(target_after_hover, target);
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: target.x,
                row: target.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert_eq!(
            app.switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .target_rack_id,
            RackId(2)
        );
        app.handle_key(
            &mut world,
            KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE),
        );
        for (width, height) in [(80, 24), (40, 12), (1, 1)] {
            let mut small = Terminal::new(TestBackend::new(width, height)).unwrap();
            small.draw(|frame| draw(frame, &world, &mut app)).unwrap();
        }
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let back = app
            .switch_inspect
            .quick_cable
            .as_ref()
            .unwrap()
            .hitboxes
            .picker_back
            .unwrap();
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: back.x,
                row: back.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        let quick = app.switch_inspect.quick_cable.as_ref().unwrap();
        assert!(!quick.external_picker_open);
        assert_eq!(quick.target_rack_id, RackId(2));
    }

    #[test]
    fn enlarged_external_map_scrolls_and_keeps_hovered_tile_stationary() {
        use crate::{app::SwitchSide, sim::SwitchId};
        use crossterm::event::{
            KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
        };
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
        app.handle_key(
            &mut world,
            KeyEvent::new(KeyCode::Char('f'), KeyModifiers::NONE),
        );
        app.handle_key(
            &mut world,
            KeyEvent::new(KeyCode::Char('x'), KeyModifiers::NONE),
        );
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        for _ in 0..10 {
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
            let map = app
                .switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .hitboxes
                .picker_map
                .unwrap();
            app.handle_mouse(
                &mut world,
                MouseEvent {
                    kind: MouseEventKind::ScrollDown,
                    column: map.x,
                    row: map.y,
                    modifiers: KeyModifiers::SHIFT,
                },
            );
        }
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let quick = app.switch_inspect.quick_cable.as_ref().unwrap();
        assert_eq!(quick.external_picker_cursor, (15, 3));
        let rect = quick
            .hitboxes
            .picker_tiles
            .iter()
            .find(|(pos, _)| *pos == (15, 3))
            .unwrap()
            .1;
        assert_eq!((rect.width, rect.height), (4, 2));
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::Moved,
                column: rect.x,
                row: rect.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let after = app
            .switch_inspect
            .quick_cable
            .as_ref()
            .unwrap()
            .hitboxes
            .picker_tiles
            .iter()
            .find(|(pos, _)| *pos == (15, 3))
            .unwrap()
            .1;
        assert_eq!(rect, after);
        app.handle_mouse(
            &mut world,
            MouseEvent {
                kind: MouseEventKind::Down(MouseButton::Left),
                column: rect.x,
                row: rect.y,
                modifiers: KeyModifiers::NONE,
            },
        );
        assert_eq!(
            app.switch_inspect
                .quick_cable
                .as_ref()
                .unwrap()
                .target_rack_id,
            RackId(2)
        );
    }

    #[test]
    fn server_mouse_controls_edit_selected_port_and_power() {
        use crossterm::event::{
            KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
        };
        let mut world = WorldState::demo();
        let mut app = AppState::default();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        let click = |rect: Rect| MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: rect.x,
            row: rect.y,
            modifiers: KeyModifiers::NONE,
        };
        app.handle_key(&mut world, key(KeyCode::Char('e')));
        app.handle_key(&mut world, key(KeyCode::Char('n')));
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("FRAMSIDA"));
        app.handle_key(&mut world, key(KeyCode::Down));
        app.handle_mouse(&mut world, click(app.server.hitboxes.lcd.unwrap()));
        assert_eq!(
            app.server.input.as_ref().unwrap().port,
            world.nodes[0].nics[0].id
        );
        app.handle_key(
            &mut world,
            KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL),
        );
        for ch in "invalid".chars() {
            app.handle_key(&mut world, key(KeyCode::Char(ch)));
        }
        app.handle_key(&mut world, key(KeyCode::Enter));
        assert!(app.server.input.is_some());
        assert!(app.server.message.contains("Ogiltig"));
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("invalid_"));
        app.handle_key(
            &mut world,
            KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL),
        );
        for ch in "10.0.0.55/24,10".chars() {
            app.handle_key(&mut world, key(KeyCode::Char(ch)));
        }
        app.handle_key(&mut world, key(KeyCode::Enter));
        assert!(app.server.input.is_none());
        assert_eq!(
            world.nodes[0].nics[0].ip_config.as_ref().unwrap().address,
            "10.0.0.55"
        );
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        app.handle_mouse(&mut world, click(app.server.hitboxes.lcd.unwrap()));
        app.handle_key(&mut world, key(KeyCode::Esc));
        assert!(app.server.input.is_none());
        assert!(matches!(app.mode, AppMode::Server { .. }));
        app.handle_mouse(&mut world, click(app.server.hitboxes.power.unwrap()));
        assert_eq!(world.nodes[0].power_state, crate::sim::PowerState::Off);
        app.handle_mouse(&mut world, click(app.server.hitboxes.flip.unwrap()));
        assert_eq!(app.server.side, crate::app::ServerViewSide::Rear);
        assert!(app.server.hitboxes.ports.is_empty());
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("BAKSIDA"));
        let expected = crate::app::server_ports(&world, RackId(0), 0);
        assert_eq!(
            app.server
                .hitboxes
                .ports
                .iter()
                .map(|(id, _)| *id)
                .collect::<Vec<_>>(),
            expected
        );
        let (_, rect) = app.server.hitboxes.ports[2];
        app.handle_mouse(&mut world, click(rect));
        assert_eq!(app.server.selected, 2);
        app.handle_key(&mut world, key(KeyCode::Tab));
        assert_eq!(app.server.side, crate::app::ServerViewSide::Front);
        assert!(app.server.hitboxes.ports.is_empty());
    }

    #[test]
    fn server_layout_centers_editable_lcd_and_enlarges_rear_sockets() {
        use crossterm::event::{
            KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
        };
        for (width, height) in [(80, 24), (120, 30)] {
            let mut world = WorldState::demo();
            let mut app = AppState::default();
            let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
            app.handle_key(&mut world, key(KeyCode::Char('e')));
            app.handle_key(&mut world, key(KeyCode::Char('n')));
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
            let flip = app.server.hitboxes.flip.unwrap();
            assert_eq!(flip.y, 0);
            assert_eq!(flip.right(), width - 1);
            let lcd = app.server.hitboxes.lcd.unwrap();
            assert!(lcd.width >= width * 3 / 5 && lcd.height >= 9);
            let front = screen(&terminal);
            assert!(front.contains("FRAMSIDA"));
            assert!(front.contains("[I / klick] REDIGERA IP"));
            let ip_line: Vec<_> = front
                .lines()
                .find(|line| line.contains("IP: "))
                .unwrap()
                .chars()
                .skip(usize::from(lcd.x + 1))
                .take(usize::from(lcd.width - 2))
                .collect();
            let ip_start = ip_line.iter().position(|ch| !ch.is_whitespace()).unwrap();
            let ip_end = ip_line.iter().rposition(|ch| !ch.is_whitespace()).unwrap() + 1;
            assert!((ip_start + ip_end).abs_diff(ip_line.len()) <= 1);
            app.handle_key(&mut world, key(KeyCode::Tab));
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
            let rear = screen(&terminal);
            assert!(rear.contains("BAKSIDA"));
            assert!(rear.contains("┌──────────┐"));
            assert!(rear.contains("██████"));
            assert_eq!(app.server.hitboxes.flip.unwrap().y, 0);
            assert!(
                app.server
                    .hitboxes
                    .ports
                    .iter()
                    .all(|(_, rect)| rect.width >= 28)
            );
            app.handle_key(&mut world, key(KeyCode::Right));
            app.handle_key(&mut world, key(KeyCode::Right));
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
            assert_eq!(
                app.server.hitboxes.ports.last().unwrap().0,
                world.nodes[0].nics[1].id
            );
            let rect = app.server.hitboxes.ports[0].1;
            app.handle_mouse(
                &mut world,
                MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column: rect.x + rect.width / 2,
                    row: rect.y + 2,
                    modifiers: KeyModifiers::NONE,
                },
            );
            assert_ne!(app.server.selected, 2);
        }
    }

    #[test]
    fn front_fills_chassis_and_has_clickable_power_button() {
        use crossterm::event::{
            KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
        };
        for (width, height) in [(80, 24), (120, 30), (200, 40)] {
            let mut world = WorldState::demo();
            let mut app = AppState::default();
            let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
            app.handle_key(&mut world, key(KeyCode::Char('e')));
            app.handle_key(&mut world, key(KeyCode::Char('n')));
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
            let lcd = app.server.hitboxes.lcd.unwrap();
            let power = app.server.hitboxes.power.unwrap();
            assert_eq!(lcd.y, 4);
            assert_eq!(lcd.height, height - 10);
            assert_eq!(power.height, 3);
            assert!(power.x >= lcd.right());
            let front = screen(&terminal);
            assert!(front.contains("◆ MANAGEMENT ◆"));
            assert!(front.contains("[I / klick] REDIGERA IP"));
            assert!(front.contains("[ PWR ]"));
            assert!(front.contains("[●] ON"));
            let ip = world.nodes[0].bmc.oob_port.ip_config.as_ref().unwrap();
            let value = format!("IP: {}/{}  VLAN {}", ip.address, ip.cidr, ip.vlan.unwrap());
            let value_chars: Vec<_> = value.chars().collect();
            let line: Vec<_> = front
                .lines()
                .find(|line| line.contains(&value))
                .unwrap()
                .chars()
                .collect();
            let start = line
                .windows(value_chars.len())
                .position(|chars| chars == value_chars)
                .unwrap();
            let value_center = start * 2 + value_chars.len();
            let lcd_center = usize::from(lcd.x * 2 + lcd.width);
            assert!(value_center.abs_diff(lcd_center) <= 1);

            app.handle_mouse(
                &mut world,
                MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column: power.x + power.width / 2,
                    row: power.y + 1,
                    modifiers: KeyModifiers::NONE,
                },
            );
            assert_eq!(world.nodes[0].power_state, crate::sim::PowerState::Off);
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
            assert!(screen(&terminal).contains("[●] OFF"));
            app.handle_key(&mut world, key(KeyCode::Char('i')));
            for _ in 0..100 {
                app.handle_key(&mut world, key(KeyCode::Char('1')));
            }
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
            assert!(screen(&terminal).contains('_'));
        }
        for (width, height) in [(1, 1), (20, 8), (40, 14)] {
            let world = WorldState::demo();
            let mut app = AppState {
                mode: AppMode::Server {
                    rack_id: RackId(0),
                    selected_node_index: 0,
                },
                ..AppState::default()
            };
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
        }
    }

    #[test]
    fn server_view_handles_small_terminals_and_keyboard_target_selection() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut world = WorldState::demo();
        let mut app = AppState::default();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.handle_key(&mut world, key(KeyCode::Char('e')));
        app.handle_key(&mut world, key(KeyCode::Char('n')));
        app.handle_key(&mut world, key(KeyCode::Tab));
        for (width, height) in [(1, 1), (20, 8), (40, 24), (80, 24)] {
            let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
        }
        app.handle_key(&mut world, key(KeyCode::Right));
        app.handle_key(&mut world, key(KeyCode::Char('p')));
        assert!(matches!(app.mode, AppMode::Network { .. }));
        assert_eq!(app.network.ping_source, Some(world.nodes[0].nics[0].id));
        app.handle_key(&mut world, key(KeyCode::Esc));
        assert!(matches!(app.mode, AppMode::Server { .. }));
        assert_eq!(app.server.side, crate::app::ServerViewSide::Rear);
    }

    #[test]
    fn network_view_shows_fault_and_cleaning_result() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut world = WorldState::demo();
        let mut app = AppState::default();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.handle_key(&mut world, key(KeyCode::Char('e')));
        app.handle_key(&mut world, key(KeyCode::Char('n')));
        app.handle_key(&mut world, key(KeyCode::Tab));
        app.handle_key(&mut world, key(KeyCode::Right));
        app.handle_key(&mut world, key(KeyCode::Char('l')));
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let before = screen(&terminal);
        assert!(before.contains("NODE-01"));
        assert!(before.contains("25G-SR"));
        assert!(before.contains("smutsig fiber"));
        assert!(before.contains("dBm"));
        assert!(before.contains("rengörare: 5"));
        app.handle_key(&mut world, key(KeyCode::Char('c')));
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let after = screen(&terminal);
        assert!(after.contains("Fibern rengjord"));
        assert!(after.contains("UP: 25 Gb/s"));
        assert!(after.contains("rengörare: 4"));
    }

    #[test]
    fn repair_ui_warns_then_allows_fault_recovery() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut world = WorldState::demo();
        let mut app = AppState::default();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.handle_key(&mut world, key(KeyCode::Char('e')));
        app.handle_key(&mut world, key(KeyCode::Char('b')));
        app.handle_key(&mut world, key(KeyCode::Enter));
        assert_eq!(world.nodes[0].power_state, crate::sim::PowerState::Running);
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let warning = screen(&terminal);
        assert!(warning.contains("RAM skadas"));
        assert!(warning.contains("ESD: AV"));
        app.handle_key(&mut world, key(KeyCode::Enter));
        assert_eq!(world.nodes[0].power_state, crate::sim::PowerState::Fault);
        app.handle_key(&mut world, key(KeyCode::Esc));
        app.handle_key(&mut world, key(KeyCode::Char(' ')));
        app.handle_key(&mut world, key(KeyCode::Char('b')));
        app.handle_key(&mut world, key(KeyCode::Char('w')));
        app.handle_key(&mut world, key(KeyCode::Enter));
        assert!(world.nodes[0].dimm_slots[0].is_some());
        assert_eq!(world.nodes[0].power_state, crate::sim::PowerState::Off);
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("Åtgärden slutförd"));
    }

    #[test]
    fn load_requires_confirmation_and_can_be_cancelled() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut world = WorldState::demo();
        let mut app = AppState::default();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.handle_key(&mut world, key(KeyCode::F(9)));
        assert!(app.confirm_load);
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("Tryck F9 igen"));
        app.handle_key(&mut world, key(KeyCode::Esc));
        assert!(!app.confirm_load);
        assert_eq!(world.tick, 0);
    }

    #[test]
    fn configures_ip_and_pings_through_two_spines_in_ui() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut world = WorldState::demo();
        let mut app = AppState::default();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.handle_key(&mut world, key(KeyCode::Char('e')));
        app.handle_key(&mut world, key(KeyCode::Char('n')));
        app.handle_key(&mut world, key(KeyCode::Tab));
        app.handle_key(&mut world, key(KeyCode::Right));
        app.handle_key(&mut world, key(KeyCode::Char('l')));
        app.handle_key(&mut world, key(KeyCode::Down));
        app.handle_key(&mut world, key(KeyCode::Char('i')));
        app.handle_key(
            &mut world,
            KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL),
        );
        for ch in "10.0.0.20/24,10".chars() {
            app.handle_key(&mut world, key(KeyCode::Char(ch)));
        }
        app.handle_key(&mut world, key(KeyCode::Enter));
        assert_eq!(
            world.nodes[0].nics[1].ip_config.as_ref().unwrap().address,
            "10.0.0.20"
        );
        app.handle_key(&mut world, key(KeyCode::Char('p')));
        for _ in 0..4 {
            app.handle_key(&mut world, key(KeyCode::Down));
        }
        app.handle_key(&mut world, key(KeyCode::Char('p')));
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let panel = screen(&terminal);
        assert!(panel.contains("PING OK"));
        assert!(panel.contains("2 ECMP"));
        assert!(panel.contains("SPINE-"));
    }

    #[test]
    fn rack_view_displays_switch_and_active_ports() {
        let world = WorldState::demo();
        let mut app = AppState {
            mode: AppMode::Inspect {
                rack_id: RackId(0),
                selected_node_index: 0,
            },
            ..AppState::default()
        };
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let panel = screen(&terminal);
        assert!(panel.contains("U42 │ [TOR-SW-01]"));
        assert!(panel.contains("3/4P"));
    }

    #[test]
    fn draws_floor_and_inspected_rack_without_showing_other_racks_nodes() {
        let world = WorldState::demo();
        let mut app = AppState::default();
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let floor = screen(&terminal);
        assert!(floor.contains("DATACENTERGOLV"));
        assert!(floor.contains("RACK-01"));
        assert!(floor.contains("[E] Öppna rack-konsol"));
        assert!(floor.contains("R01"));

        app.mode = AppMode::Inspect {
            rack_id: RackId(1),
            selected_node_index: 0,
        };
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let inspect = screen(&terminal);
        assert!(inspect.contains("RACK-02"));
        assert!(inspect.contains("NODE-03"));
        assert!(!inspect.contains("NODE-01"));
    }

    #[test]
    fn floor_view_tracks_player_on_narrow_terminal() {
        let mut world = WorldState::demo();
        world.player.x = 14;
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        let mut app = AppState::default();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("R03"));
    }

    #[test]
    fn floor_view_shows_direction_and_object_details() {
        use crate::sim::Direction;

        let mut world = WorldState::demo();
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        let mut app = AppState::default();
        for facing in [
            Direction::North,
            Direction::South,
            Direction::East,
            Direction::West,
        ] {
            world.player.facing = facing;
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
            assert!(screen(&terminal).contains(facing.label()));
        }

        world.player.facing = Direction::East;
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let rack = screen(&terminal);
        assert!(rack.contains("2 noder | 2 ON / 0 OFF"));
        assert!(rack.contains("Max temp: 58.0°C"));

        world.player.x = 1;
        world.player.y = 1;
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let crac = screen(&terminal);
        assert!(crac.contains("CRAC-kylenhet"));
        assert!(!crac.contains("Öppna rack-konsol"));
        assert!(crac.contains("[E] Öppna kylpanel"));
    }

    #[test]
    fn cooling_panel_shows_live_unit_values_and_controls() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
        let mut world = WorldState::demo();
        world.tick();
        let initial_capacity = world.cooling_units[0].cooling_capacity_kw;
        world.player.x = 1;
        world.player.y = 1;
        world.player.facing = crate::sim::Direction::East;
        world.cooling_units[0].filter_clog_pct = 50.0;
        let mut app = AppState::default();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        app.handle_key(&mut world, key(KeyCode::Char('e')));
        app.handle_key(&mut world, key(KeyCode::Down));
        app.handle_key(&mut world, key(KeyCode::Right));
        app.handle_key(&mut world, key(KeyCode::Char('r')));
        world.tick();
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let panel = screen(&terminal);
        assert!(panel.contains("KYL-01"));
        assert!(panel.contains("CRAC (kompressor)"));
        assert!(panel.contains("Aktuell kyleffekt:"));
        assert!(panel.contains("Elförbrukning:"));
        assert!(panel.contains("[R] Byt filter"));
        assert!(panel.contains("19.0 °C"));
        assert!(panel.contains("80 %"));
        assert!(world.cooling_units[0].filter_clog_pct < 0.01);
        assert!(world.cooling_units[0].cooling_capacity_kw > initial_capacity);
    }

    #[test]
    fn floor_camera_keeps_complete_player_sprite_visible_near_map_edges() {
        let mut world = WorldState::demo();
        let mut terminal = Terminal::new(TestBackend::new(60, 12)).unwrap();
        for (x, y) in [(1, 1), (18, 1), (1, 10), (18, 10)] {
            world.player.x = x;
            world.player.y = y;
            let mut app = AppState::default();
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
            let buffer = terminal.backend().buffer();
            assert!(
                buffer
                    .content
                    .iter()
                    .any(|cell| cell.fg == ratatui::style::Color::Rgb(246, 192, 73)
                        || cell.bg == ratatui::style::Color::Rgb(246, 192, 73))
            );
        }
    }

    #[test]
    fn rack_sprite_reflects_node_status_and_highlights_target() {
        use ratatui::style::Color;

        let mut world = WorldState::demo();
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        for (powered_on, temperature, expected) in [
            (true, 51.0, Color::Rgb(99, 195, 129)),
            (false, 51.0, Color::Rgb(239, 191, 81)),
            (true, 80.0, Color::Rgb(235, 97, 88)),
        ] {
            world.nodes[0].power_state = if powered_on {
                crate::sim::PowerState::Running
            } else {
                crate::sim::PowerState::Off
            };
            world.nodes[0].cpu_temp_c = temperature;
            let mut app = AppState::default();
            terminal
                .draw(|frame| draw(frame, &world, &mut app))
                .unwrap();
            let buffer = terminal.backend().buffer();
            let label = (0..buffer.area.height)
                .flat_map(|y| (0..buffer.area.width - 3).map(move |x| (x, y)))
                .find(|&(x, y)| {
                    buffer[(x, y)].symbol() == "R"
                        && buffer[(x + 1, y)].symbol() == "0"
                        && buffer[(x + 2, y)].symbol() == "1"
                })
                .expect("target rack label is visible");
            let color_cell = &buffer[(label.0 - 1, label.1)];
            assert!(color_cell.fg == expected || color_cell.bg == expected);
            assert!(
                buffer
                    .content
                    .iter()
                    .any(|cell| cell.symbol() == "┌" && cell.fg == Color::Rgb(239, 191, 81))
            );
        }
    }

    #[test]
    fn rack_view_scrolls_to_blanking_panels_and_shows_server_sel() {
        use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

        let mut world = WorldState::demo();
        let mut app = AppState {
            mode: AppMode::Inspect {
                rack_id: RackId(0),
                selected_node_index: 0,
            },
            ..AppState::default()
        };
        world.toggle_server_power(RackId(0), 0);
        let mut terminal = Terminal::new(TestBackend::new(120, 40)).unwrap();
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let inspect = screen(&terminal);
        assert!(inspect.contains("EFFEKT:"));
        assert!(inspect.contains("PSU A:"));
        assert!(inspect.contains("Server powered off"));
        app.handle_key(&mut world, KeyEvent::new(KeyCode::End, KeyModifiers::NONE));
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        assert!(screen(&terminal).contains("U01 │"));
        assert!(screen(&terminal).contains("BLANKNINGSPANEL"));
        assert!(screen(&terminal).contains("Blankningspanel (U01)"));
    }
}
