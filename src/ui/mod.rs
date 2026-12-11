mod floor_view;
mod layout;
mod rack_view;
mod telemetry;

use crate::{
    app::{AppMode, AppState},
    sim::WorldState,
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    widgets::Paragraph,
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
            let areas = layout::split(dashboard);
            rack_view::render(frame, areas.rack, world, rack_id, selected_node_index);
            telemetry::render(frame, areas.telemetry, world, rack_id, selected_node_index);
            frame.render_widget(
                Paragraph::new("[↑/↓/j/k] Välj nod  [Space] Ström  [Esc/E] Tillbaka  [Q] Avsluta"),
                footer,
            );
        }
    }
}

struct DashboardAreas {
    rack: Rect,
    telemetry: Rect,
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
        assert!(rack.contains("Max temp: 58°C"));

        world.player.x = 1;
        world.player.y = 1;
        terminal
            .draw(|frame| draw(frame, &world, &mut app))
            .unwrap();
        let crac = screen(&terminal);
        assert!(crac.contains("CRAC-kylenhet"));
        assert!(!crac.contains("Öppna rack-konsol"));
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
            (true, 51, Color::Rgb(99, 195, 129)),
            (false, 51, Color::Rgb(239, 191, 81)),
            (true, 80, Color::Rgb(235, 97, 88)),
        ] {
            world.nodes[0].powered_on = powered_on;
            world.nodes[0].temperature_celsius = temperature;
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
}
