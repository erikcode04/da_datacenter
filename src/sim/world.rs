use serde::{Deserialize, Serialize};

use super::{Cable, Direction, FloorMap, NetworkPort, PlayerState, PortState, ThermalGrid, Tile};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RackId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(pub usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CableId(pub usize);

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Rack {
    pub id: RackId,
    pub name: String,
    pub total_units: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerNode {
    pub id: NodeId,
    pub name: String,
    pub role: String,
    pub rack_id: RackId,
    pub unit_start: u8,
    pub unit_height: u8,
    pub powered_on: bool,
    pub cpu_percent: u8,
    pub memory_percent: u8,
    pub temperature_celsius: u8,
    pub ports: Vec<NetworkPort>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WorldState {
    pub tick: u64,
    pub floor: FloorMap,
    pub player: PlayerState,
    pub racks: Vec<Rack>,
    pub nodes: Vec<ServerNode>,
    pub cables: Vec<Cable>,
    pub thermal: ThermalGrid,
    pub event_log: Vec<String>,
}

impl WorldState {
    pub fn demo() -> Self {
        let rack_id = RackId(0);
        let width = 20;
        let height = 12;
        let mut tiles = vec![Tile::Floor; width * height];
        for y in 0..height {
            for x in 0..width {
                if x == 0 || y == 0 || x == width - 1 || y == height - 1 {
                    tiles[y * width + x] = Tile::Wall;
                }
            }
        }
        for (x, y, tile) in [
            (5, 3, Tile::Rack(RackId(0))),
            (10, 3, Tile::Rack(RackId(1))),
            (15, 3, Tile::Rack(RackId(2))),
            (2, 1, Tile::CracUnit),
            (17, 1, Tile::CracUnit),
        ] {
            tiles[y * width + x] = tile;
        }
        Self {
            tick: 0,
            floor: FloorMap {
                width,
                height,
                tiles,
            },
            player: PlayerState {
                x: 4,
                y: 3,
                facing: Direction::East,
            },
            racks: (0..3)
                .map(|index| Rack {
                    id: RackId(index),
                    name: format!("RACK-{:02}", index + 1),
                    total_units: 42,
                })
                .collect(),
            nodes: vec![
                ServerNode {
                    id: NodeId(0),
                    name: "NODE-01".to_string(),
                    role: "CORE".to_string(),
                    rack_id,
                    unit_start: 34,
                    unit_height: 2,
                    powered_on: true,
                    cpu_percent: 42,
                    memory_percent: 68,
                    temperature_celsius: 51,
                    ports: vec![NetworkPort {
                        name: "eth0".to_string(),
                        state: PortState::LinkUp {
                            speed_gbps: 10,
                            rx_bps: 820_000_000,
                        },
                    }],
                },
                ServerNode {
                    id: NodeId(1),
                    name: "NODE-02".to_string(),
                    role: "DB".to_string(),
                    rack_id,
                    unit_start: 30,
                    unit_height: 2,
                    powered_on: true,
                    cpu_percent: 78,
                    memory_percent: 89,
                    temperature_celsius: 58,
                    ports: vec![],
                },
                ServerNode {
                    id: NodeId(2),
                    name: "NODE-03".to_string(),
                    role: "NAS".to_string(),
                    rack_id: RackId(1),
                    unit_start: 26,
                    unit_height: 2,
                    powered_on: true,
                    cpu_percent: 15,
                    memory_percent: 52,
                    temperature_celsius: 43,
                    ports: vec![],
                },
                ServerNode {
                    id: NodeId(3),
                    name: "NODE-04".to_string(),
                    role: "EDGE".to_string(),
                    rack_id: RackId(2),
                    unit_start: 22,
                    unit_height: 2,
                    powered_on: false,
                    cpu_percent: 0,
                    memory_percent: 0,
                    temperature_celsius: 22,
                    ports: vec![],
                },
            ],
            cables: vec![],
            thermal: ThermalGrid::default(),
            event_log: vec![
                "[ERR] Heartbeat lost from NODE-04 (10.0.0.14)".to_string(),
                "[WARN] High memory pressure on NODE-02 (89%)".to_string(),
                "[OK] ZFS scrub completed on NODE-03 (0 errors)".to_string(),
            ],
        }
    }

    pub fn try_move_player(&mut self, direction: Direction) {
        self.player.facing = direction;
        if let Some((x, y)) = direction.adjacent(self.player.x, self.player.y) {
            if self.floor.tile(x, y) == Some(Tile::Floor) {
                self.player.x = x;
                self.player.y = y;
            }
        }
    }

    pub fn interactable_in_front(&self) -> Option<RackId> {
        let (x, y) = self.player.facing.adjacent(self.player.x, self.player.y)?;
        match self.floor.tile(x, y)? {
            Tile::Rack(id) => Some(id),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(world.player.facing, Direction::East);
        world.player.x = 0;
        world.try_move_player(Direction::West);
        assert_eq!((world.player.x, world.player.y), (0, 1));
    }

    #[test]
    fn floor_and_player_survive_serialization() {
        let world = WorldState::demo();
        let json = serde_json::to_string(&world).unwrap();
        let restored: WorldState = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.interactable_in_front(), Some(RackId(0)));
        assert_eq!(restored.floor.tile(10, 3), Some(Tile::Rack(RackId(1))));
        assert_eq!(restored.floor.tile(20, 0), None);
        assert_eq!(restored.player.facing, Direction::East);
    }
}
