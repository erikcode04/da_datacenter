use serde::{Deserialize, Deserializer, Serialize};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Tile {
    Floor,
    Door,
    Wall,
    Rack(RackId),
    CracUnit(CoolingId),
    CustomerDemarc,
    ProcurementTerminal,
    LoadingPallet,
}

impl<'de> Deserialize<'de> for Tile {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        enum SerializedTile {
            Floor,
            Door,
            RackPad,
            Wall,
            Rack(RackId),
            CracUnit(CoolingId),
            CustomerDemarc,
            ProcurementTerminal,
            LoadingPallet,
        }

        Ok(match SerializedTile::deserialize(deserializer)? {
            SerializedTile::Floor | SerializedTile::RackPad => Self::Floor,
            SerializedTile::Door => Self::Door,
            SerializedTile::Wall => Self::Wall,
            SerializedTile::Rack(id) => Self::Rack(id),
            SerializedTile::CracUnit(id) => Self::CracUnit(id),
            SerializedTile::CustomerDemarc => Self::CustomerDemarc,
            SerializedTile::ProcurementTerminal => Self::ProcurementTerminal,
            SerializedTile::LoadingPallet => Self::LoadingPallet,
        })
    }
}

impl Tile {
    pub fn is_walkable(self) -> bool {
        matches!(self, Self::Floor | Self::Door)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ZoneId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoomKind {
    ServerHall,
    Office,
    LoadingDock,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneInfo {
    pub id: ZoneId,
    pub name: String,
    pub kind: RoomKind,
    pub ambient_temp_c: f32,
}

impl ZoneInfo {
    pub fn server_hall() -> Self {
        Self {
            id: ZoneId(0),
            name: "Serverhall".into(),
            kind: RoomKind::ServerHall,
            ambient_temp_c: 22.0,
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum FloorMapError {
    #[error("rummet ligger utanför kartan eller är mindre än 3×3")]
    InvalidRoom,
    #[error("zon-ID används redan för en annan zon")]
    DuplicateZone,
    #[error("dörren måste placeras på en vägg inom kartan")]
    InvalidDoor,
    #[error("rutan ligger utanför kartan")]
    InvalidTile,
    #[error("zonernas antal matchar inte kartan")]
    InvalidZones,
    #[error("kartan refererar till en okänd zon")]
    UnknownZone,
    #[error("zonen har ogiltig temperatur")]
    InvalidTemperature,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FloorMap {
    pub width: u16,
    pub height: u16,
    pub tiles: Vec<Tile>,
    #[serde(default)]
    pub zones: Vec<ZoneId>,
    #[serde(default)]
    pub zone_defs: Vec<ZoneInfo>,
}

impl FloorMap {
    pub fn new_empty(width: u16, height: u16, default_zone: ZoneInfo) -> Self {
        let len = usize::from(width) * usize::from(height);
        Self {
            width,
            height,
            tiles: vec![Tile::Floor; len],
            zones: vec![default_zone.id; len],
            zone_defs: vec![default_zone],
        }
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < i32::from(self.width) && y < i32::from(self.height)
    }

    pub fn tile(&self, x: usize, y: usize) -> Option<Tile> {
        if x >= usize::from(self.width) || y >= usize::from(self.height) {
            return None;
        }
        let index = y.checked_mul(usize::from(self.width))?.checked_add(x)?;
        self.tiles.get(index).copied()
    }

    pub fn tile_at(&self, x: u16, y: u16) -> Option<Tile> {
        self.tile(usize::from(x), usize::from(y))
    }

    pub fn set_tile(&mut self, x: u16, y: u16, tile: Tile) -> Result<(), FloorMapError> {
        if !self.in_bounds(i32::from(x), i32::from(y)) {
            return Err(FloorMapError::InvalidTile);
        }
        let index = usize::from(y) * usize::from(self.width) + usize::from(x);
        let target = self
            .tiles
            .get_mut(index)
            .ok_or(FloorMapError::InvalidTile)?;
        *target = tile;
        Ok(())
    }

    pub fn zone_at(&self, x: usize, y: usize) -> Option<&ZoneInfo> {
        self.tile(x, y)?;
        let id = self.zones.get(y * usize::from(self.width) + x)?;
        self.zone_defs.iter().find(|zone| zone.id == *id)
    }

    pub fn room_kind_at(&self, x: usize, y: usize) -> RoomKind {
        self.zone_at(x, y)
            .map_or(RoomKind::ServerHall, |zone| zone.kind)
    }

    pub fn ensure_zones_initialized(&mut self) -> Result<(), FloorMapError> {
        if self.zones.len() != self.tiles.len() {
            self.zones = vec![ZoneId(0); self.tiles.len()];
            if let Some(zone) = self.zone_defs.iter_mut().find(|zone| zone.id == ZoneId(0)) {
                *zone = ZoneInfo::server_hall();
            } else {
                self.zone_defs.push(ZoneInfo::server_hall());
            }
        }
        if self.zone_defs.is_empty() {
            self.zone_defs.push(ZoneInfo::server_hall());
        }
        self.validate_zones()
    }

    pub fn validate_zones(&self) -> Result<(), FloorMapError> {
        if self.zones.len() != self.tiles.len() {
            return Err(FloorMapError::InvalidZones);
        }
        let mut ids = std::collections::HashSet::new();
        if self.zone_defs.iter().any(|zone| !ids.insert(zone.id)) {
            return Err(FloorMapError::DuplicateZone);
        }
        if self
            .zone_defs
            .iter()
            .any(|zone| !zone.ambient_temp_c.is_finite())
        {
            return Err(FloorMapError::InvalidTemperature);
        }
        if self.zones.iter().any(|id| !ids.contains(id)) {
            return Err(FloorMapError::UnknownZone);
        }
        Ok(())
    }

    pub fn add_room(
        &mut self,
        x: u16,
        y: u16,
        w: u16,
        h: u16,
        zone: ZoneInfo,
    ) -> Result<(), FloorMapError> {
        let right = x.checked_add(w).ok_or(FloorMapError::InvalidRoom)?;
        let bottom = y.checked_add(h).ok_or(FloorMapError::InvalidRoom)?;
        if w < 3
            || h < 3
            || right > self.width
            || bottom > self.height
            || self.tiles.len() != usize::from(self.width) * usize::from(self.height)
            || self.zones.len() != self.tiles.len()
        {
            return Err(FloorMapError::InvalidRoom);
        }
        if !zone.ambient_temp_c.is_finite() {
            return Err(FloorMapError::InvalidTemperature);
        }
        self.validate_zones()?;
        if let Some(existing) = self.zone_defs.iter().find(|item| item.id == zone.id) {
            if existing != &zone {
                return Err(FloorMapError::DuplicateZone);
            }
        } else {
            self.zone_defs.push(zone.clone());
        }
        for row in y..bottom {
            for col in x..right {
                let index = usize::from(row) * usize::from(self.width) + usize::from(col);
                if matches!(self.tiles[index], Tile::Floor | Tile::Wall) {
                    self.tiles[index] =
                        if col == x || col == right - 1 || row == y || row == bottom - 1 {
                            Tile::Wall
                        } else {
                            Tile::Floor
                        };
                }
                if self.tiles[index] != Tile::Door {
                    self.zones[index] = zone.id;
                }
            }
        }
        Ok(())
    }

    pub fn add_door(&mut self, x: u16, y: u16) -> Result<(), FloorMapError> {
        if !matches!(self.tile_at(x, y), Some(Tile::Wall | Tile::Door)) {
            return Err(FloorMapError::InvalidDoor);
        }
        self.set_tile(x, y, Tile::Door)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_rack_pad_deserializes_as_floor() {
        let tile: Tile = serde_json::from_str("\"RackPad\"").unwrap();
        assert_eq!(tile, Tile::Floor);
    }

    #[test]
    fn rooms_and_doors_preserve_special_tiles_and_zones() {
        let mut map = FloorMap::new_empty(12, 8, ZoneInfo::server_hall());
        let office = ZoneInfo {
            id: ZoneId(1),
            name: "Kontor".into(),
            kind: RoomKind::Office,
            ambient_temp_c: 21.0,
        };
        map.set_tile(4, 3, Tile::CustomerDemarc).unwrap();
        map.add_room(1, 1, 7, 6, office.clone()).unwrap();
        assert_eq!(map.tile_at(1, 1), Some(Tile::Wall));
        assert_eq!(map.tile_at(2, 2), Some(Tile::Floor));
        assert_eq!(map.tile_at(4, 3), Some(Tile::CustomerDemarc));
        assert_eq!(map.room_kind_at(4, 3), RoomKind::Office);
        assert_eq!(map.zone_at(2, 2), Some(&office));
        assert_eq!(map.room_kind_at(2, 2), RoomKind::Office);
        assert_eq!(map.room_kind_at(0, 0), RoomKind::ServerHall);
        map.add_door(1, 3).unwrap();
        assert!(map.tile_at(1, 3).unwrap().is_walkable());
        assert!(map.tile_at(2, 3).unwrap().is_walkable());
        assert!(!map.tile_at(1, 2).unwrap().is_walkable());
        assert_eq!(
            serde_json::from_str::<Tile>(&serde_json::to_string(&Tile::Door).unwrap()).unwrap(),
            Tile::Door
        );
        assert_eq!(map.add_door(4, 3), Err(FloorMapError::InvalidDoor));
        let before = serde_json::to_value(&map).unwrap();
        assert_eq!(
            map.add_room(10, 4, 4, 5, office),
            Err(FloorMapError::InvalidRoom)
        );
        assert_eq!(serde_json::to_value(&map).unwrap(), before);
        assert!(!map.in_bounds(-1, 0));
        assert!(!map.in_bounds(12, 0));
    }
}
