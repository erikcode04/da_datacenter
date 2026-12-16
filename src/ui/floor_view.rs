use std::time::Instant;

use crate::{
    app::CameraState,
    sim::{
        Direction as Facing, OrderStatus, PowerState, RackId, RoomKind, SHUTDOWN_TEMP_C, Tile,
        WARNING_TEMP_C, WorldState,
    },
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph},
};

const TILE_WIDTH: usize = 8;
const TILE_HEIGHT: usize = 4;
const OUTLINE: Color = Color::Rgb(18, 20, 28);
const FLOOR_A: Color = Color::Rgb(42, 48, 60);
const FLOOR_B: Color = Color::Rgb(48, 55, 68);
const GROUT: Color = Color::Rgb(32, 36, 46);
const COLD: Color = Color::Rgb(45, 72, 95);
const HOT: Color = Color::Rgb(78, 52, 48);
const WALL_TOP: Color = Color::Rgb(110, 118, 132);
const WALL: Color = Color::Rgb(76, 82, 94);
const WALL_SHADOW: Color = Color::Rgb(28, 32, 40);
const RACK_BODY: Color = Color::Rgb(35, 39, 48);
const GOOD: Color = Color::Rgb(99, 195, 129);
const WARNING: Color = Color::Rgb(239, 191, 81);
const ERROR: Color = Color::Rgb(235, 97, 88);
const CYAN: Color = Color::Rgb(105, 220, 218);
const LIGHT_BLUE: Color = Color::Rgb(180, 215, 235);
pub fn render(frame: &mut Frame, area: Rect, world: &WorldState, camera: &mut CameraState) {
    let [header, main, footer] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(1),
        ])
        .areas(area);
    let [map, overview] = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(70), Constraint::Percentage(30)])
        .areas(main);

    frame.render_widget(
        Paragraph::new(
            "◈ DWARF-RACK MONITOR v2.6 | CLUSTER: SE-KATRINEHOLM-01 | LÄGE: GOLVÖVERSIKT",
        )
        .block(Block::default().borders(Borders::ALL)),
        header,
    );
    render_map(frame, map, world, camera);
    render_overview(frame, overview, world);
    frame.render_widget(
        Paragraph::new(
            "[WASD/Pilar] Gå [E] Inspektera [P] Placera [U] Plocka upp [I] Inventory [F5/F9] Spara/ladda [Q] Avsluta",
        ),
        footer,
    );
}

fn camera_axis(
    current: f64,
    target: usize,
    player: usize,
    visible: usize,
    total: usize,
    alpha: f64,
) -> f64 {
    let max = total.saturating_sub(visible);
    let eased = current + (target as f64 - current) * alpha;
    // Keep the entire player tile visible even if input arrives faster than the camera.
    let min_visible = player
        .saturating_add(if total == 0 { 0 } else { 1 })
        .saturating_sub(visible);
    eased.clamp(min_visible.min(max) as f64, player.min(max) as f64)
}

fn render_map(frame: &mut Frame, area: Rect, world: &WorldState, camera: &mut CameraState) {
    let block = Block::default()
        .title(" DATACENTERGOLV (ROW-A) ")
        .borders(Borders::ALL)
        .border_style(Style::default().fg(WALL_TOP));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width == 0 || inner.height == 0 {
        return;
    }

    let width = usize::from(inner.width);
    let height = usize::from(inner.height);
    let map_width = usize::from(world.floor.width).saturating_mul(TILE_WIDTH);
    let map_height = usize::from(world.floor.height).saturating_mul(TILE_HEIGHT);
    let player_x = world.player.x.saturating_mul(TILE_WIDTH);
    let player_y = world.player.y.saturating_mul(TILE_HEIGHT);
    let target_x = player_x
        .saturating_add(TILE_WIDTH / 2)
        .saturating_sub(width / 2)
        .min(map_width.saturating_sub(width));
    let target_y = player_y
        .saturating_add(TILE_HEIGHT / 2)
        .saturating_sub(height / 2)
        .min(map_height.saturating_sub(height));
    let now = Instant::now();
    let start = *camera.animation_start.get_or_insert(now);
    let phase = (now.duration_since(start).as_millis() / 400) % 2 == 0;
    if let Some(last) = camera.last_frame {
        let alpha = 1.0 - (-12.0 * now.duration_since(last).as_secs_f64()).exp();
        camera.x = camera_axis(
            camera.x,
            target_x,
            player_x + TILE_WIDTH - 1,
            width,
            map_width,
            alpha,
        )
        .min(player_x as f64);
        camera.y = camera_axis(
            camera.y,
            target_y,
            player_y + TILE_HEIGHT - 1,
            height,
            map_height,
            alpha,
        )
        .min(player_y as f64);
    } else {
        camera.x = target_x as f64;
        camera.y = target_y as f64;
    }
    camera.last_frame = Some(now);
    let offset_x = camera.x.round() as usize;
    let offset_y = camera.y.round() as usize;
    let padding_x = width.saturating_sub(map_width) / 2;
    let padding_y = height.saturating_sub(map_height) / 2;
    let target = world.interactable_in_front().is_some()
        || world.cooling_in_front().is_some()
        || world
            .player
            .facing
            .adjacent(world.player.x, world.player.y)
            .and_then(|(x, y)| world.floor.tile(x, y))
            .is_some_and(|tile| matches!(tile, Tile::ProcurementTerminal | Tile::LoadingPallet));
    let buffer = frame.buffer_mut();

    for sy in 0..height {
        for sx in 0..width {
            let cell = &mut buffer[(inner.x + sx as u16, inner.y + sy as u16)];
            let color = wall_pixel(sx % 8, (sy * 2) % 8);
            let lower = wall_pixel(sx % 8, (sy * 2 + 1) % 8);
            cell.set_symbol("▀").set_fg(color).set_bg(lower);
        }
    }
    let (x_start, x_end) = visible_tiles(
        offset_x,
        width.saturating_sub(padding_x),
        TILE_WIDTH,
        usize::from(world.floor.width),
    );
    let (y_start, y_end) = visible_tiles(
        offset_y,
        height.saturating_sub(padding_y),
        TILE_HEIGHT,
        usize::from(world.floor.height),
    );
    for ty in y_start..y_end {
        for tx in x_start..x_end {
            for tile_y in 0..TILE_HEIGHT {
                for px in 0..TILE_WIDTH {
                    let mx = tx * TILE_WIDTH + px;
                    let my = ty * TILE_HEIGHT + tile_y;
                    let Some(sx) = mx
                        .checked_sub(offset_x)
                        .and_then(|x| x.checked_add(padding_x))
                        .filter(|x| *x < width)
                    else {
                        continue;
                    };
                    let Some(sy) = my
                        .checked_sub(offset_y)
                        .and_then(|y| y.checked_add(padding_y))
                        .filter(|y| *y < height)
                    else {
                        continue;
                    };
                    let py = tile_y * 2;
                    let cell = &mut buffer[(inner.x + sx as u16, inner.y + sy as u16)];
                    let top = pixel(world, tx, ty, px, py, phase);
                    let bottom = pixel(world, tx, ty, px, py + 1, phase);
                    cell.set_symbol("▀").set_fg(top).set_bg(bottom);

                    if let Some(Tile::Rack(id)) = world.floor.tile(tx, ty) {
                        if py == 4 && (2..5).contains(&px) {
                            let label = rack_label(world, id);
                            cell.set_char(label.as_bytes()[px - 2] as char)
                                .set_fg(LIGHT_BLUE)
                                .set_bg(RACK_BODY);
                        }
                    }
                    if target && (tx, ty) == (world.player.x, world.player.y) {
                        let corner = match (px, py) {
                            (0, 0) => Some('┌'),
                            (7, 0) => Some('┐'),
                            (0, 6) => Some('└'),
                            (7, 6) => Some('┘'),
                            _ => None,
                        };
                        if let Some(corner) = corner {
                            cell.set_char(corner).set_fg(WARNING).set_bg(bottom);
                        }
                    }
                }
            }
        }
    }
}

fn visible_tiles(offset: usize, extent: usize, tile_size: usize, total: usize) -> (usize, usize) {
    let start = (offset / tile_size).min(total);
    let end = offset.saturating_add(extent).div_ceil(tile_size).min(total);
    (start, end.max(start))
}

fn wall_pixel(x: usize, y: usize) -> Color {
    match y {
        0 => WALL_TOP,
        1..=5 if (x + y * 3) % 7 == 0 => WALL_TOP,
        1..=5 => WALL,
        _ => WALL_SHADOW,
    }
}

fn floor_pixel(world: &WorldState, x: usize, y: usize, px: usize, py: usize) -> Color {
    if px == 0 || py == 0 {
        return GROUT;
    }
    match world.floor.room_kind_at(x, y) {
        RoomKind::Office => {
            return if (x + y) % 2 == 0 {
                Color::Rgb(84, 70, 57)
            } else {
                Color::Rgb(92, 77, 62)
            };
        }
        RoomKind::LoadingDock => {
            return if px == 6 && py >= 2 {
                Color::Rgb(172, 145, 54)
            } else {
                Color::Rgb(76, 80, 82)
            };
        }
        RoomKind::ServerHall => {}
    }
    let cold = y
        .checked_sub(1)
        .and_then(|row| world.floor.tile(x, row))
        .is_some_and(|tile| matches!(tile, Tile::Rack(_)));
    let hot = y
        .checked_add(1)
        .and_then(|row| world.floor.tile(x, row))
        .is_some_and(|tile| matches!(tile, Tile::Rack(_)));
    if cold && (px == 2 || px == 5) && (py == 2 || py == 4 || py == 6) {
        return GROUT;
    }
    if cold {
        COLD
    } else if hot {
        HOT
    } else if (x + y) % 2 == 0 {
        FLOOR_A
    } else {
        FLOOR_B
    }
}

pub(super) fn pixel(
    world: &WorldState,
    x: usize,
    y: usize,
    px: usize,
    py: usize,
    phase: bool,
) -> Color {
    let tile = world.floor.tile(x, y);
    let base = floor_pixel(world, x, y, px, py);
    if (x, y) == (world.player.x, world.player.y) {
        let east = [
            "..OYYO..", ".OYYYYO.", ".OSSSOOY", ".OSSKSO.", ".OBVVBO.", ".OBVVBO.", "..OPPO..",
            ".OO..OO.",
        ];
        let face = match world.player.facing {
            Facing::South => [
                "..OYYO..", ".OYYYYO.", ".OSSSSO.", ".OSKSKO.", ".OBVVBO.", ".OBVVBO.", "..OPPO..",
                ".OO..OO.",
            ],
            Facing::North => [
                "..OYYO..", ".OYYYYO.", ".ODDDDO.", ".ODDDDO.", ".OBBBBO.", ".OBPPBO.", "..OPPO..",
                ".OO..OO.",
            ],
            Facing::East | Facing::West => east,
        };
        let sx = if world.player.facing == Facing::West {
            7 - px
        } else {
            px
        };
        return match face[py].as_bytes()[sx] {
            b'O' | b'K' => OUTLINE,
            b'Y' => Color::Rgb(246, 192, 73),
            b'S' => Color::Rgb(224, 172, 132),
            b'B' => Color::Rgb(44, 80, 110),
            b'V' => Color::Rgb(238, 137, 64),
            b'P' | b'D' => Color::Rgb(35, 51, 72),
            _ if py == 7 && (1..=6).contains(&px) => WALL_SHADOW,
            _ => base,
        };
    }
    match tile {
        Some(Tile::Wall) => wall_pixel(px, py),
        Some(Tile::Door) => {
            if px == 0 || px == 7 {
                WALL_SHADOW
            } else if py == 3 || py == 4 {
                Color::Rgb(159, 119, 68)
            } else {
                base
            }
        }
        Some(Tile::ProcurementTerminal) => {
            let rows = [
                "........", ".OOOOOO.", ".OCCCCO.", ".OCCCCO.", "..OBBO..", ".OOOOOO.", ".O....O.",
                ".O....O.",
            ];
            match rows[py].as_bytes()[px] {
                b'O' => OUTLINE,
                b'C' => CYAN,
                b'B' => Color::Rgb(106, 73, 47),
                _ => base,
            }
        }
        Some(Tile::LoadingPallet) => {
            let ready = world
                .pending_orders
                .iter()
                .any(|order| order.status == OrderStatus::ReadyAtDock);
            let rows = if ready {
                [
                    "........", "..OOO...", ".OBBBOO.", ".OBBBOB.", ".OBBBOB.", ".OOOOOO.",
                    ".WWLWWW.", ".O.O.O..",
                ]
            } else {
                [
                    "........", "........", "........", "........", "........", ".OOOOOO.",
                    ".WWLWWW.", ".O.O.O..",
                ]
            };
            match rows[py].as_bytes()[px] {
                b'O' => OUTLINE,
                b'B' => Color::Rgb(157, 111, 62),
                b'W' => Color::Rgb(126, 87, 47),
                b'L' if ready && phase => GOOD,
                b'L' if ready => Color::Rgb(43, 110, 63),
                b'L' => Color::Rgb(68, 74, 61),
                _ => base,
            }
        }
        Some(Tile::Rack(id)) => {
            let rows = [
                "OOCCCCOO", "OSSSSSSO", "OSDDDDSO", "OSLLLLSO", "OSDDDDSO", "OSLLLLSO", "OSDDDDSO",
                ".OOOOOO.",
            ];
            match rows[py].as_bytes()[px] {
                b'O' => OUTLINE,
                b'C' => RACK_BODY,
                b'S' => rack_color(world, id),
                b'D' => Color::Rgb(45, 61, 71),
                b'L' if world.rack_nodes(id).is_empty() => WALL_SHADOW,
                b'L' if (px + py + usize::from(phase)) % 3 == 0 => CYAN,
                b'L' => GOOD,
                _ => base,
            }
        }
        Some(Tile::CracUnit(id)) => {
            let unit = world.cooling_units.iter().find(|unit| unit.id == id);
            let running = unit.is_some_and(|unit| unit.fan_speed_pct > 0.0);
            let rows = [
                ".OOOOOO.", "OBBBBBBO", "OBDDDBBO", "OBDDBBBO", "OBBBBBBO", "OBDBDBBO", ".OOOOOO.",
                ".A.W.A..",
            ];
            match rows[py].as_bytes()[px] {
                b'O' => OUTLINE,
                b'B' => {
                    if unit.is_none() {
                        ERROR
                    } else if running {
                        LIGHT_BLUE
                    } else {
                        WALL
                    }
                }
                b'D' => Color::Rgb(63, 94, 112),
                b'A' if phase && running => CYAN,
                b'W' if !phase && running => CYAN,
                _ => base,
            }
        }
        Some(Tile::CustomerDemarc) => {
            let led = world
                .contracts
                .first()
                .map(|contract| match contract.status {
                    crate::sim::ContractStatus::Active => GOOD,
                    crate::sim::ContractStatus::PendingLink
                    | crate::sim::ContractStatus::PendingServer => WARNING,
                    crate::sim::ContractStatus::Breached(_) => ERROR,
                })
                .unwrap_or(ERROR);
            let rows = [
                ".OOOOOO.", "OBBBBBBO", "OBFLLLBO", "OBLCCLBO", "OBLCCLBO", "OBLLLLBO", ".OOOOOO.",
                "..L..L..",
            ];
            match rows[py].as_bytes()[px] {
                b'O' => OUTLINE,
                b'B' => WALL,
                b'F' => led,
                b'C' => CYAN,
                b'L' => LIGHT_BLUE,
                _ => base,
            }
        }
        Some(Tile::Floor) => base,
        None => ERROR,
    }
}

fn rack_label(world: &WorldState, id: RackId) -> String {
    world
        .racks
        .iter()
        .find(|rack| rack.id == id)
        .and_then(|_| (id.0 < 99).then_some(format!("R{:02}", id.0 + 1)))
        .unwrap_or_else(|| "R??".to_string())
}

fn rack_color(world: &WorldState, id: RackId) -> Color {
    let Some(rack) = world.racks.iter().find(|rack| rack.id == id) else {
        return ERROR;
    };
    let nodes = world.rack_nodes(id);
    if nodes.is_empty() {
        return WALL;
    }
    let mut color = GOOD;
    for node in nodes {
        if node.cpu_temp_c >= SHUTDOWN_TEMP_C
            || matches!(
                node.power_state,
                PowerState::ThermalShutdown | PowerState::Fault
            )
        {
            return ERROR;
        }
        if !node.power_state.is_powered()
            || node.cpu_temp_c >= WARNING_TEMP_C
            || node.throttled
            || !rack.pdu_a.active
            || !rack.pdu_b.active
            || !node.psu_a.connected
            || !node.psu_a.healthy
            || !node.psu_b.connected
            || !node.psu_b.healthy
        {
            color = WARNING;
        }
    }
    color
}

fn render_overview(frame: &mut Frame, area: Rect, world: &WorldState) {
    let warnings = world
        .racks
        .iter()
        .filter(|rack| matches!(rack_color(world, rack.id), WARNING | ERROR))
        .count();
    let total_power = world
        .racks
        .iter()
        .map(|rack| rack.pdu_a.load_w + rack.pdu_b.load_w)
        .sum::<f32>()
        / 1000.0
        + world.thermal.cooling_power_kw;
    let zone = world.floor.zone_at(world.player.x, world.player.y);
    let room_temp = zone
        .filter(|zone| zone.kind != RoomKind::ServerHall)
        .map_or(world.thermal.room_temp_c, |zone| zone.ambient_temp_c);
    let mut lines = vec![
        Line::from("OMRÅDESSTATUS"),
        Line::from(format!("Rumstemp: {room_temp:.1}°C")),
        Line::from(format!(
            "ZON: {}",
            zone.map_or("Serverhall", |zone| zone.name.as_str())
        )),
        Line::from(format!("Total effekt: {total_power:.2} kW")),
        Line::from(format!(
            "Saldo: {:.2} kr | Netto/tick: {:+.2}",
            world.balance,
            world.last_revenue_per_tick - world.last_power_cost_per_tick
        )),
        Line::from(
            world
                .thermal
                .pue()
                .map(|pue| format!("PUE: {pue:.2}"))
                .unwrap_or_else(|| "PUE: -- (ingen IT-last)".to_string()),
        ),
        Line::from(format!("Rack med varning: {warnings}")),
        Line::from(format!(
            "Rack i lager: {}",
            world.player_gear.racks_in_inventory
        )),
        Line::from(""),
        Line::from(format!(
            "Pos: {}, {} | {}",
            world.player.x,
            world.player.y,
            world.player.facing.label()
        )),
        Line::from(""),
        Line::from("FRAMFÖR DIG"),
    ];
    let ready = world
        .pending_orders
        .iter()
        .filter(|order| order.status == OrderStatus::ReadyAtDock)
        .count();
    let transit: Vec<_> = world
        .pending_orders
        .iter()
        .filter(|order| order.status == OrderStatus::InTransit)
        .collect();
    if ready > 0 {
        lines.insert(
            1,
            Line::styled(
                format!("LEVERANS: {ready} redo vid lastkaj!"),
                Style::default().fg(Color::Green),
            ),
        );
    } else if let Some(next) = transit.iter().map(|order| order.ticks_remaining).min() {
        lines.insert(
            1,
            Line::from(format!("LEVERANS: {} på väg ({next}s)", transit.len())),
        );
    }
    if let Some(event) = world.delivery_events.last() {
        lines.insert(
            2,
            Line::styled(event.as_str(), Style::default().fg(Color::Green)),
        );
    }
    let in_front = world
        .player
        .facing
        .adjacent(world.player.x, world.player.y)
        .and_then(|(x, y)| world.floor.tile(x, y));
    match in_front {
        Some(Tile::Floor) => {
            if world.player_gear.racks_in_inventory == 0 {
                lines.push(Line::styled(
                    "Inga rack kvar i lager",
                    Style::default().fg(WARNING),
                ));
            } else {
                lines.push(Line::styled(
                    format!(
                        "[P] Placera rack (Lager: {})",
                        world.player_gear.racks_in_inventory
                    ),
                    Style::default().fg(WARNING).add_modifier(Modifier::BOLD),
                ));
            }
        }
        Some(Tile::Rack(id)) => {
            if let Some(rack) = world.racks.iter().find(|rack| rack.id == id) {
                let nodes = world.rack_nodes(id);
                let on = nodes
                    .iter()
                    .filter(|node| node.power_state.is_powered())
                    .count();
                let max_temp = nodes.iter().map(|node| node.cpu_temp_c).reduce(f32::max);
                lines.push(Line::from(format!("{} | {}U", rack.label, rack.total_u)));
                lines.push(Line::from(format!(
                    "{} noder | {} ON / {} OFF",
                    nodes.len(),
                    on,
                    nodes.len() - on
                )));
                lines.push(Line::from(
                    max_temp
                        .map(|temp| format!("Max temp: {temp:.1}°C"))
                        .unwrap_or_else(|| "Max temp: --".to_string()),
                ));
                lines.push(Line::styled(
                    "[E] Öppna rack-konsol",
                    Style::default().fg(WARNING).add_modifier(Modifier::BOLD),
                ));
                if !rack
                    .slots
                    .iter()
                    .any(|slot| matches!(slot, crate::sim::RackSlot::Occupied { .. }))
                {
                    lines.push(Line::styled(
                        "[U] Plocka upp rack",
                        Style::default().fg(WARNING).add_modifier(Modifier::BOLD),
                    ));
                }
            } else {
                lines.push(Line::from("Okänt rack"));
            }
        }
        Some(Tile::CracUnit(id)) => {
            if let Some(unit) = world.cooling_units.iter().find(|unit| unit.id == id) {
                lines.push(Line::from(format!("CRAC-kylenhet {:02}", id.0 + 1)));
                lines.push(Line::from(format!(
                    "Kyla: {:.2} kW",
                    unit.cooling_capacity_kw
                )));
                lines.push(Line::from(
                    unit.fault
                        .as_ref()
                        .map(|fault| format!("FEL: {fault}"))
                        .unwrap_or_else(|| format!("Filter: {:.1}%", unit.filter_clog_pct)),
                ));
                lines.push(Line::styled(
                    "[E] Öppna kylpanel",
                    Style::default().fg(WARNING).add_modifier(Modifier::BOLD),
                ));
            } else {
                lines.push(Line::from("Okänd kylenhet"));
            }
        }
        Some(Tile::CustomerDemarc) => {
            lines.push(Line::from("KUND-DEMARC (1,4)"));
            lines.push(Line::styled(
                "[E] Inspektera kund & kontrakt",
                Style::default().fg(WARNING).add_modifier(Modifier::BOLD),
            ));
        }
        Some(Tile::ProcurementTerminal) => {
            lines.push(Line::from("INKÖPSTERMINAL"));
            lines.push(Line::styled(
                "[E] Öppna beställningskatalog",
                Style::default().fg(WARNING),
            ));
        }
        Some(Tile::LoadingPallet) => {
            lines.push(Line::from("VARUMOTTAGNING"));
            lines.push(Line::styled(
                format!("[E] Hämta leveranser ({ready} st redo)"),
                Style::default().fg(WARNING),
            ));
        }
        _ => lines.push(Line::from("Inget objekt")),
    }
    lines.extend([
        Line::from(""),
        Line::from("Grön/gul/röd: rack"),
        Line::from("Blå: CRAC"),
    ]);
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::default()
                .title(" SITUATIONSÖVERSIKT & INSPEKTION ")
                .borders(Borders::ALL),
        ),
        area,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    #[test]
    fn former_rack_plot_uses_regular_floor_pixels() {
        let world = WorldState::demo();
        assert_eq!(world.floor.tile(4, 6), Some(Tile::Floor));
        for y in 0..8 {
            for x in 0..8 {
                assert_eq!(
                    pixel(&world, 4, 6, x, y, false),
                    floor_pixel(&world, 4, 6, x, y)
                );
            }
        }
    }

    #[test]
    fn sprites_have_distinct_directions_and_animated_details() {
        let mut world = WorldState::demo();
        let mut directions = Vec::new();
        for direction in [Facing::North, Facing::South, Facing::East, Facing::West] {
            world.player.facing = direction;
            let pixels: Vec<_> = (0..8)
                .flat_map(|y| (0..8).map(move |x| (x, y)))
                .map(|(x, y)| pixel(&world, world.player.x, world.player.y, x, y, true))
                .collect();
            assert!(!directions.contains(&pixels));
            directions.push(pixels);
        }
        assert_ne!(
            pixel(&world, 5, 3, 2, 3, true),
            pixel(&world, 5, 3, 2, 3, false)
        );
        assert_ne!(
            pixel(&world, 2, 1, 1, 7, true),
            pixel(&world, 2, 1, 1, 7, false)
        );
    }

    #[test]
    fn floor_uses_hot_and_cold_aisle_colors() {
        let world = WorldState::demo();
        assert_eq!(floor_pixel(&world, 5, 2, 3, 3), HOT);
        assert_eq!(floor_pixel(&world, 5, 4, 3, 3), COLD);
        assert_eq!(floor_pixel(&world, 5, 4, 2, 2), GROUT);
    }

    #[test]
    fn renders_eight_by_eight_pixels_with_half_block_color_pairs() {
        let world = WorldState::demo();
        let mut camera = CameraState::default();
        let mut terminal = Terminal::new(TestBackend::new(162, 50)).unwrap();
        terminal
            .draw(|frame| render_map(frame, frame.area(), &world, &mut camera))
            .unwrap();
        let buffer = terminal.backend().buffer();
        // The entire 160x48-character map is centered in this 160x48 inner area.
        let cell = &buffer[(1 + 5 * 8 + 2, 1 + 4 * 4 + 1)];
        assert_eq!(cell.symbol(), "▀");
        assert_eq!(cell.fg, pixel(&world, 5, 4, 2, 2, true));
        assert_eq!(cell.bg, pixel(&world, 5, 4, 2, 3, true));
        assert_ne!(cell.fg, cell.bg);
        let rack_label = &buffer[(1 + 5 * 8 + 2, 1 + 3 * 4 + 2)];
        assert_eq!(rack_label.symbol(), "R");
    }

    #[test]
    fn camera_eases_and_keeps_player_visible() {
        assert_eq!(camera_axis(20.0, 12, 31, 24, 160, 0.5), 16.0);
        assert_eq!(camera_axis(0.0, 40, 47, 24, 160, 0.1), 24.0);
    }

    #[test]
    fn large_zoned_map_draws_only_visible_tiles_and_shows_zone() {
        use crate::sim::{FloorMap, ZoneId, ZoneInfo};
        let mut world = WorldState::demo();
        let old = world.floor.clone();
        let mut floor = FloorMap::new_empty(32, 16, ZoneInfo::server_hall());
        for y in 0..old.height {
            for x in 0..old.width {
                floor.set_tile(x, y, old.tile_at(x, y).unwrap()).unwrap();
            }
        }
        let office = ZoneInfo {
            id: ZoneId(1),
            name: "Kontor".into(),
            kind: RoomKind::Office,
            ambient_temp_c: 21.0,
        };
        floor.add_room(19, 0, 13, 12, office).unwrap();
        floor.add_door(19, 5).unwrap();
        world.floor = floor;
        world.player.x = 18;
        world.player.y = 5;
        world.try_move_player(Facing::East);
        assert_eq!((world.player.x, world.player.y), (19, 5));
        world.try_move_player(Facing::East);
        assert_eq!((world.player.x, world.player.y), (20, 5));
        assert_ne!(
            floor_pixel(&world, 21, 5, 3, 3),
            floor_pixel(&world, 18, 5, 3, 3)
        );
        assert_ne!(
            pixel(&world, 19, 5, 3, 3, false),
            pixel(&world, 18, 5, 3, 3, false)
        );
        let mut camera = CameraState::default();
        let mut terminal = Terminal::new(TestBackend::new(80, 24)).unwrap();
        terminal
            .draw(|frame| render_map(frame, frame.area(), &world, &mut camera))
            .unwrap();
        let (start, end) = visible_tiles(camera.x.round() as usize, 78, TILE_WIDTH, 32);
        let (top, bottom) = visible_tiles(camera.y.round() as usize, 22, TILE_HEIGHT, 16);
        assert!(start > 0 && end < 32);
        assert!(end - start <= 80 / TILE_WIDTH + 2);
        assert!(bottom - top <= 24 / TILE_HEIGHT + 2);
        let sx = 1 + 21 * TILE_WIDTH + 3 - camera.x.round() as usize;
        let sy = 1 + 5 * TILE_HEIGHT + 1 - camera.y.round() as usize;
        let cell = &terminal.backend().buffer()[(sx as u16, sy as u16)];
        assert_eq!(cell.fg, pixel(&world, 21, 5, 3, 2, false));
        assert_eq!(cell.bg, pixel(&world, 21, 5, 3, 3, false));
        let mut overview = Terminal::new(TestBackend::new(45, 24)).unwrap();
        overview
            .draw(|frame| render_overview(frame, frame.area(), &world))
            .unwrap();
        let buffer = overview.backend().buffer();
        let text = (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n");
        assert!(text.contains("ZON: Kontor"));
        assert!(text.contains("Rumstemp: 21.0"));
    }

    #[test]
    fn oversized_viewport_is_filled_with_wall_texture() {
        let world = WorldState::demo();
        let mut camera = CameraState::default();
        let mut terminal = Terminal::new(TestBackend::new(180, 60)).unwrap();
        terminal
            .draw(|frame| render_map(frame, frame.area(), &world, &mut camera))
            .unwrap();
        let cell = &terminal.backend().buffer()[(1, 1)];
        assert_eq!(cell.symbol(), "▀");
        assert_eq!(cell.fg, WALL_TOP);
        assert_eq!(cell.bg, WALL);
    }
}
