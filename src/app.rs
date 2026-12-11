use crossterm::event::{KeyCode, KeyEvent, KeyEventKind};
use std::time::Instant;

use crate::sim::{Direction, RackId, WorldState};

#[derive(Debug, Default)]
pub enum AppMode {
    #[default]
    Default,
    Inspect {
        rack_id: RackId,
        selected_node_index: usize,
    },
}

#[derive(Debug, Default)]
pub struct AppState {
    pub mode: AppMode,
    pub camera: CameraState,
}

#[derive(Debug, Default)]
pub struct CameraState {
    pub x: f64,
    pub y: f64,
    pub last_frame: Option<Instant>,
    pub animation_start: Option<Instant>,
}

impl AppState {
    pub fn handle_key(&mut self, world: &mut WorldState, key: KeyEvent) -> bool {
        if key.kind == KeyEventKind::Release {
            return false;
        }
        if matches!(key.code, KeyCode::Char('q' | 'Q')) {
            return true;
        }

        match &mut self.mode {
            AppMode::Default => match key.code {
                KeyCode::Up | KeyCode::Char('w' | 'W') => world.try_move_player(Direction::North),
                KeyCode::Down | KeyCode::Char('s' | 'S') => world.try_move_player(Direction::South),
                KeyCode::Left | KeyCode::Char('a' | 'A') => world.try_move_player(Direction::West),
                KeyCode::Right | KeyCode::Char('d' | 'D') => world.try_move_player(Direction::East),
                KeyCode::Char('e' | 'E') => {
                    if let Some(rack_id) = world.interactable_in_front() {
                        self.mode = AppMode::Inspect {
                            rack_id,
                            selected_node_index: 0,
                        };
                    }
                }
                _ => {}
            },
            AppMode::Inspect {
                rack_id,
                selected_node_index,
            } => {
                let count = world
                    .nodes
                    .iter()
                    .filter(|node| node.rack_id == *rack_id)
                    .count();
                match key.code {
                    KeyCode::Esc | KeyCode::Backspace | KeyCode::Char('e' | 'E') => {
                        self.mode = AppMode::Default;
                    }
                    KeyCode::Down | KeyCode::Char('j') if count > 0 => {
                        *selected_node_index = (*selected_node_index + 1) % count;
                    }
                    KeyCode::Up | KeyCode::Char('k') if count > 0 => {
                        *selected_node_index =
                            selected_node_index.checked_sub(1).unwrap_or(count - 1);
                    }
                    KeyCode::Char(' ') => {
                        if let Some(node) = world
                            .nodes
                            .iter_mut()
                            .filter(|node| node.rack_id == *rack_id)
                            .nth(*selected_node_index)
                        {
                            node.powered_on = !node.powered_on;
                        }
                    }
                    _ => {}
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::KeyModifiers;

    fn press(app: &mut AppState, world: &mut WorldState, code: KeyCode) -> bool {
        app.handle_key(world, KeyEvent::new(code, KeyModifiers::NONE))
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
        press(&mut app, &mut world, KeyCode::Down);
        press(&mut app, &mut world, KeyCode::Char(' '));
        assert!(world.nodes[0].powered_on);
        assert!(!world.nodes[1].powered_on);
        assert!(world.nodes[2].powered_on);
        press(&mut app, &mut world, KeyCode::Esc);
        assert!(matches!(app.mode, AppMode::Default));
        assert_eq!((world.player.x, world.player.y), (4, 3));
        assert!(press(&mut app, &mut world, KeyCode::Char('q')));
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
        assert!(!world.nodes[2].powered_on);
        assert!(world.nodes[0].powered_on);
        press(&mut app, &mut world, KeyCode::Backspace);
        assert_eq!((world.player.x, world.player.y), (10, 4));
    }
}
