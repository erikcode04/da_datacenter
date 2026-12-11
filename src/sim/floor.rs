use serde::{Deserialize, Serialize};

use super::{CoolingId, RackId};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Direction {
    North,
    South,
    East,
    West,
}

impl Direction {
    pub fn adjacent(self, x: usize, y: usize) -> Option<(usize, usize)> {
        match self {
            Self::North => Some((x, y.checked_sub(1)?)),
            Self::South => Some((x, y.checked_add(1)?)),
            Self::East => Some((x.checked_add(1)?, y)),
            Self::West => Some((x.checked_sub(1)?, y)),
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::North => "Norr",
            Self::South => "Söder",
            Self::East => "Öster",
            Self::West => "Väster",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerState {
    pub x: usize,
    pub y: usize,
    pub facing: Direction,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Tile {
    Floor,
    Wall,
    Rack(RackId),
    CracUnit(CoolingId),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloorMap {
    pub width: usize,
    pub height: usize,
    pub tiles: Vec<Tile>,
}

impl FloorMap {
    pub fn tile(&self, x: usize, y: usize) -> Option<Tile> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let index = y.checked_mul(self.width)?.checked_add(x)?;
        self.tiles.get(index).copied()
    }
}
