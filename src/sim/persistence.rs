use std::{
    collections::HashSet,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

use anyhow::{Context, Result, bail, ensure};
use directories::ProjectDirs;

use super::{DeviceId, RackSlot, Tile, WorldState};

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

impl WorldState {
    fn save_path() -> Result<PathBuf> {
        let dirs = ProjectDirs::from("io", "DwarfRack", "DwarfRack")
            .context("operativsystemets datamapp kunde inte fastställas")?;
        Ok(dirs.data_local_dir().join("save.json"))
    }

    pub fn save_to_disk(&self) -> Result<PathBuf> {
        let path = Self::save_path()?;
        self.save_to_path(&path)?;
        Ok(path)
    }

    pub fn load_from_disk() -> Result<Self> {
        let path = Self::save_path()?;
        Self::load_from_path(&path)
    }

    pub fn save_to_path(&self, path: &Path) -> Result<()> {
        self.validate_save()?;
        let json = serde_json::to_string_pretty(self).context("kunde inte serialisera spelet")?;
        let _: WorldState =
            serde_json::from_str(&json).context("spelet innehåller ogiltiga värden")?;
        let parent = path.parent().context("sparfilens mapp saknas")?;
        fs::create_dir_all(parent)
            .with_context(|| format!("kunde inte skapa {}", parent.display()))?;
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .context("systemklockan är ogiltig")?
            .as_nanos();
        let name = path
            .file_name()
            .context("sparfilens namn saknas")?
            .to_string_lossy();
        let temp = parent.join(format!(
            ".{name}.{}.{time}.{}.tmp",
            std::process::id(),
            TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)
            .with_context(|| format!("kunde inte skapa temporär sparfil i {}", parent.display()))?;
        let result = (|| -> Result<()> {
            file.write_all(json.as_bytes())
                .context("kunde inte skriva sparfilen")?;
            file.sync_all()
                .context("kunde inte synkronisera sparfilen")?;
            drop(file);
            fs::rename(&temp, path)
                .with_context(|| format!("kunde inte ersätta {}", path.display()))?;
            Ok(())
        })();
        if let Err(error) = result {
            if let Err(cleanup) = fs::remove_file(&temp) {
                if cleanup.kind() != std::io::ErrorKind::NotFound {
                    bail!(
                        "{error:#}; kunde inte ta bort {}: {cleanup}",
                        temp.display()
                    );
                }
            }
            return Err(error);
        }
        Ok(())
    }

    pub fn load_from_path(path: &Path) -> Result<Self> {
        let contents = fs::read_to_string(path)
            .with_context(|| format!("kunde inte läsa {}", path.display()))?;
        let mut world: Self =
            serde_json::from_str(&contents).context("sparfilen är inte giltig speldata")?;
        world
            .floor
            .ensure_zones_initialized()
            .context("sparfilens zoner är ogiltiga")?;
        world
            .validate_save()
            .context("sparfilens spelvärld är ogiltig")?;
        world.update_cable_airflow();
        world.update_network();
        Ok(world)
    }

    fn validate_save(&self) -> Result<()> {
        ensure!(
            self.floor.width > 0
                && self.floor.height > 0
                && usize::from(self.floor.width) * usize::from(self.floor.height)
                    == self.floor.tiles.len(),
            "ogiltig golvkarta"
        );
        self.floor.validate_zones().context("ogiltiga golvzoner")?;
        let mut order_ids = HashSet::new();
        for order in &self.pending_orders {
            ensure!(
                order_ids.insert(order.order_id)
                    && order.order_id < self.next_order_id
                    && order.quantity > 0
                    && order.total_cost.is_finite()
                    && order.total_cost > 0.0
                    && match order.status {
                        super::OrderStatus::InTransit => order.ticks_remaining > 0,
                        super::OrderStatus::ReadyAtDock => order.ticks_remaining == 0,
                    },
                "ogiltig beställning"
            );
        }
        ensure!(
            self.floor
                .tile(self.player.x, self.player.y)
                .is_some_and(Tile::is_walkable),
            "ogiltig spelarposition"
        );
        let rack_ids: HashSet<_> = self.racks.iter().map(|rack| rack.id).collect();
        let node_ids: HashSet<_> = self.nodes.iter().map(|node| node.id).collect();
        let switch_ids: HashSet<_> = self.switches.iter().map(|switch| switch.id).collect();
        ensure!(
            rack_ids.len() == self.racks.len()
                && node_ids.len() == self.nodes.len()
                && switch_ids.len() == self.switches.len(),
            "dubbla enhets-ID:n"
        );
        ensure!(
            self.player_gear
                .loose_servers
                .iter()
                .all(|node| !node_ids.contains(&node.id))
                && self
                    .player_gear
                    .loose_switches
                    .iter()
                    .all(|switch| !switch_ids.contains(&switch.id)),
            "lös enhet har samma ID som en monterad enhet"
        );
        for rack in &self.racks {
            ensure!(
                rack.slots.len() == usize::from(rack.total_u),
                "ogiltigt antal U-platser"
            );
            for slot in &rack.slots {
                if let RackSlot::Occupied { device_id, .. } = slot {
                    ensure!(
                        match device_id {
                            DeviceId::Server(id) => node_ids.contains(id),
                            DeviceId::Switch(id) => switch_ids.contains(id),
                            DeviceId::Customer(_) => false,
                        },
                        "rack innehåller okänd enhet"
                    );
                }
            }
        }
        for tile in &self.floor.tiles {
            if let Tile::Rack(id) = tile {
                ensure!(rack_ids.contains(id), "golvet refererar till okänt rack");
            }
        }
        let ports: Vec<_> = self.ports().collect();
        let port_ids: HashSet<_> = ports.iter().map(|port| port.id).collect();
        ensure!(port_ids.len() == ports.len(), "dubbla port-ID:n");
        let cable_ids: HashSet<_> = self.cables.iter().map(|cable| cable.id).collect();
        ensure!(cable_ids.len() == self.cables.len(), "dubbla kabel-ID:n");
        for cable in &self.cables {
            ensure!(
                cable.id.0 < self.next_cable_id && cable.end_a != cable.end_b,
                "ogiltigt kabel-ID eller ändpunkt"
            );
            ensure!(
                self.port(cable.end_a).and_then(|port| port.connected_cable) == Some(cable.id)
                    && self.port(cable.end_b).and_then(|port| port.connected_cable)
                        == Some(cable.id),
                "ofullständig kabelanslutning"
            );
        }
        for port in ports {
            if let Some(id) = port.connected_cable {
                ensure!(
                    self.cables.iter().any(|cable| cable.id == id
                        && (cable.end_a == port.id || cable.end_b == port.id)),
                    "porten refererar till fel kabel"
                );
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::SparePart;

    #[test]
    fn orders_and_new_tiles_survive_save_and_old_saves_still_load() {
        use crate::sim::{CableType, CatalogItemKind, FloorMap, OrderStatus, ZoneInfo};
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder =
            std::env::temp_dir().join(format!("dwarf-rack-orders-{}-{unique}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("save.json");
        let mut world = WorldState::demo();
        let id = world
            .place_order(CatalogItemKind::Cable(CableType::MmfOm4), 2)
            .unwrap();
        for _ in 0..3 {
            world.tick();
        }
        world.save_to_path(&path).unwrap();
        let mut loaded = WorldState::load_from_path(&path).unwrap();
        assert_eq!(loaded.pending_orders[0].order_id, id);
        assert_eq!(loaded.pending_orders[0].ticks_remaining, 5);
        assert_eq!(loaded.floor.tile(24, 2), Some(Tile::ProcurementTerminal));
        assert_eq!(loaded.floor.tile(24, 9), Some(Tile::LoadingPallet));
        for _ in 0..5 {
            loaded.tick();
        }
        assert_eq!(loaded.pending_orders[0].status, OrderStatus::ReadyAtDock);
        loaded.save_to_path(&path).unwrap();
        let mut restored = WorldState::load_from_path(&path).unwrap();
        restored.claim_ready_order(id).unwrap();
        assert!(restored.pending_orders.is_empty());
        restored
            .place_order(
                CatalogItemKind::Server1U(crate::sim::ServerRole::Compute),
                1,
            )
            .unwrap();
        restored
            .place_order(CatalogItemKind::SwitchLeafToR, 1)
            .unwrap();
        for _ in 0..12 {
            restored.tick();
        }
        assert_eq!(restored.claim_all_ready_orders().unwrap(), 2);
        restored.save_to_path(&path).unwrap();
        let persisted = WorldState::load_from_path(&path).unwrap();
        assert_eq!(persisted.player_gear.loose_servers.len(), 2);
        assert_eq!(persisted.player_gear.loose_switches.len(), 2);

        let mut old = FloorMap::new_empty(20, 12, ZoneInfo::server_hall());
        for y in 0..12 {
            for x in 0..20 {
                old.set_tile(x, y, world.floor.tile_at(x, y).unwrap())
                    .unwrap();
            }
        }
        old.set_tile(19, 3, Tile::Wall).unwrap();
        old.set_tile(19, 8, Tile::Wall).unwrap();
        world.floor = old;
        let mut legacy = serde_json::to_value(&world).unwrap();
        let object = legacy.as_object_mut().unwrap();
        object.remove("next_order_id");
        object.remove("pending_orders");
        object.remove("delivery_events");
        fs::write(&path, serde_json::to_vec(&legacy).unwrap()).unwrap();
        let loaded = WorldState::load_from_path(&path).unwrap();
        assert!(loaded.pending_orders.is_empty());
        assert_eq!(loaded.floor.width, 20);
        fs::remove_file(path).unwrap();
        fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn legacy_floor_zones_are_initialized_and_door_position_loads() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder =
            std::env::temp_dir().join(format!("dwarf-rack-zones-{}-{unique}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("save.json");
        let world = WorldState::demo();
        let mut save = serde_json::to_value(&world).unwrap();
        let floor = save["floor"].as_object_mut().unwrap();
        floor.remove("zones");
        floor.remove("zone_defs");
        fs::write(&path, serde_json::to_vec(&save).unwrap()).unwrap();
        let mut loaded = WorldState::load_from_path(&path).unwrap();
        assert_eq!(loaded.floor.zones.len(), loaded.floor.tiles.len());
        assert!(
            loaded
                .floor
                .zones
                .iter()
                .all(|id| *id == crate::sim::ZoneId(0))
        );
        assert_eq!(
            loaded.floor.room_kind_at(4, 3),
            crate::sim::RoomKind::ServerHall
        );
        loaded.floor.set_tile(4, 3, Tile::Door).unwrap();
        loaded.save_to_path(&path).unwrap();
        assert_eq!(
            WorldState::load_from_path(&path).unwrap().floor.tile(4, 3),
            Some(Tile::Door)
        );
        save["floor"]["zones"] = serde_json::json!([0]);
        fs::write(&path, serde_json::to_vec(&save).unwrap()).unwrap();
        let repaired = WorldState::load_from_path(&path).unwrap();
        assert_eq!(repaired.floor.zones.len(), repaired.floor.tiles.len());
        assert!(
            repaired
                .floor
                .zones
                .iter()
                .all(|id| *id == crate::sim::ZoneId(0))
        );
        fs::remove_file(path).unwrap();
        fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn legacy_single_customer_port_loads_and_round_trips() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder = std::env::temp_dir().join(format!(
            "dwarf-rack-customer-{}-{unique}",
            std::process::id()
        ));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("save.json");
        let world = WorldState::demo();
        let mut save = serde_json::to_value(&world).unwrap();
        let demarc = save["customer_demarc"].as_object_mut().unwrap();
        let ports = demarc.remove("ports").unwrap();
        demarc.insert("port".into(), ports[0].clone());
        let contract = save["contracts"][0].as_object_mut().unwrap();
        for field in ["target_port_name", "customer_ip_cidr", "gateway_ip"] {
            contract.remove(field);
        }
        fs::write(&path, serde_json::to_vec(&save).unwrap()).unwrap();
        let loaded = WorldState::load_from_path(&path).unwrap();
        assert_eq!(loaded.customer_demarc.as_ref().unwrap().ports.len(), 1);
        assert_eq!(
            loaded.customer_demarc.as_ref().unwrap().ports[0].id,
            world.customer_demarc.as_ref().unwrap().ports[0].id
        );
        assert_eq!(loaded.contracts[0].target_port_name, None);
        assert!(loaded.contracts[0].customer_ip_cidr.is_empty());
        assert_eq!(loaded.contracts[0].gateway_ip, None);
        let round_trip: WorldState =
            serde_json::from_value(serde_json::to_value(&loaded).unwrap()).unwrap();
        assert_eq!(round_trip.customer_demarc.unwrap().ports.len(), 1);
        save["customer_demarc"]["ports"] = ports;
        assert!(serde_json::from_value::<WorldState>(save).is_err());
        fs::remove_file(path).unwrap();
        fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn legacy_rack_pad_tile_loads_as_floor() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder =
            std::env::temp_dir().join(format!("dwarf-rack-legacy-{}-{unique}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("save.json");
        let world = WorldState::demo();
        let mut save = serde_json::to_value(&world).unwrap();
        save["floor"]["tiles"][2 * usize::from(world.floor.width) + 2] =
            serde_json::json!("RackPad");
        fs::write(&path, serde_json::to_vec(&save).unwrap()).unwrap();

        let loaded = WorldState::load_from_path(&path).unwrap();
        assert_eq!(loaded.floor.tile(2, 2), Some(crate::sim::Tile::Floor));
        fs::remove_file(path).unwrap();
        fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn moved_devices_survive_save_load() {
        use crate::sim::{PortId, PortKind};
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder =
            std::env::temp_dir().join(format!("dwarf-rack-mount-{}-{unique}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("save.json");
        let mut world = WorldState::demo();
        let device = DeviceId::Server(crate::sim::world::NodeId(3));
        for kind in [PortKind::Nic(0), PortKind::Bmc] {
            world
                .disconnect_port(PortId {
                    owner: device,
                    kind,
                })
                .unwrap();
        }
        let slot = world.racks[2]
            .slots
            .iter()
            .position(|s| matches!(s, RackSlot::Occupied { device_id, .. } if *device_id == device))
            .unwrap();
        world
            .unmount_device_from_rack(crate::sim::RackId(2), slot)
            .unwrap();
        world
            .mount_device_in_rack(crate::sim::RackId(0), device, 10)
            .unwrap();
        world.save_to_path(&path).unwrap();
        let loaded = WorldState::load_from_path(&path).unwrap();
        assert!(matches!(
            loaded.racks[0].slots[9],
            RackSlot::Occupied { device_id, is_bottom_u: true } if device_id == device
        ));
        assert!(matches!(loaded.racks[2].slots[slot], RackSlot::Empty));
        assert_eq!(loaded.nodes.len(), world.nodes.len());
        fs::remove_file(path).unwrap();
        fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn placed_rack_and_standing_on_floor_survive_save_load() {
        use crate::sim::{Direction, RackId, Tile};
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder =
            std::env::temp_dir().join(format!("dwarf-rack-floor-{}-{unique}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("save.json");
        let mut world = WorldState::demo();
        world.player.x = 4;
        world.player.y = 5;
        world.player.facing = Direction::South;
        let id = world.place_rack_in_front_of_player().unwrap();
        world.pickup_rack_in_front().unwrap();
        let id_again = world.place_rack_in_front_of_player().unwrap();
        assert_eq!(id_again, id);
        world.player.x = 9;
        world.player.y = 6;
        world.save_to_path(&path).unwrap();
        let loaded = WorldState::load_from_path(&path).unwrap();
        assert_eq!(id, RackId(3));
        assert_eq!(loaded.floor.tile(4, 6), Some(Tile::Rack(id)));
        assert_eq!(loaded.floor.tile(9, 6), Some(Tile::Floor));
        assert_eq!(loaded.player_gear.racks_in_inventory, 2);
        assert_eq!((loaded.player.x, loaded.player.y), (9, 6));
        fs::remove_file(path).unwrap();
        fs::remove_dir(folder).unwrap();
    }

    #[test]
    fn save_round_trip_overwrite_and_invalid_data_protect_existing_file() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let folder =
            std::env::temp_dir().join(format!("dwarf-rack-test-{}-{unique}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let path = folder.join("save.json");
        let mut world = WorldState::demo();
        world.player_gear.esd_wrist_strap_equipped = true;
        world.player_gear.one_click_cleaners = 2;
        world.save_to_path(&path).unwrap();
        world.player_gear.one_click_cleaners = 1;
        world.tick();
        world.save_to_path(&path).unwrap();
        let loaded = WorldState::load_from_path(&path).unwrap();
        assert_eq!(
            serde_json::to_value(&loaded).unwrap(),
            serde_json::to_value(&world).unwrap()
        );
        assert_eq!(loaded.tick, world.tick);
        assert_eq!(loaded.racks.len(), world.racks.len());
        assert_eq!(loaded.switches.len(), world.switches.len());
        assert_eq!(loaded.cables.len(), world.cables.len());
        assert_eq!(
            loaded.cables[0].contamination,
            world.cables[0].contamination
        );
        assert!(loaded.player_gear.esd_wrist_strap_equipped);
        assert_eq!(loaded.player_gear.one_click_cleaners, 1);
        assert_eq!(
            loaded
                .player_gear
                .count(|part| matches!(part, SparePart::Ram(_))),
            world
                .player_gear
                .count(|part| matches!(part, SparePart::Ram(_)))
        );
        let original = fs::read_to_string(&path).unwrap();
        world.floor.width = 0;
        assert!(world.save_to_path(&path).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), original);
        fs::write(&path, "invalid json").unwrap();
        assert!(WorldState::load_from_path(&path).is_err());
        fs::remove_file(&path).unwrap();
        fs::remove_dir(&folder).unwrap();
    }

    #[test]
    fn old_gear_json_loads_without_loose_devices() {
        let world = WorldState::demo();
        let mut json = serde_json::to_value(&world).unwrap();
        let gear = json["player_gear"].as_object_mut().unwrap();
        gear.remove("loose_servers");
        gear.remove("loose_switches");
        gear.remove("racks_in_inventory");
        let loaded: WorldState = serde_json::from_value(json).unwrap();
        assert!(loaded.player_gear.loose_servers.is_empty());
        assert!(loaded.player_gear.loose_switches.is_empty());
        assert_eq!(loaded.player_gear.racks_in_inventory, 0);
        assert_eq!(
            loaded.player_gear.spare_parts.len(),
            world.player_gear.spare_parts.len()
        );
        loaded.validate_save().unwrap();
    }
}
