use crate::{
    app::quick_cable::{QuickCableState, device_name, device_ports},
    sim::{CableType, DeviceId, RackId, RackSlot, Tile, WorldState},
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph},
};

fn distance_status(world: &WorldState, state: &QuickCableState, rack: RackId) -> String {
    let Some((min, max)) = world.estimate_rack_distance_meters(state.source_port_id, rack) else {
        return "Avstånd: okänt".into();
    };
    let cable = state.cable_type();
    let reach =
        if cable == CableType::DacTwinax && world.source_rack(state.source_port_id) != Some(rack) {
            "DAC ej mellan rack"
        } else if min > cable.max_length() {
            "för långt"
        } else if max > cable.max_length() {
            "beror på U-plats"
        } else {
            "inom räckvidd"
        };
    format!("~{min:.1}–{max:.1} m • {cable}: {reach}")
}

pub fn render(frame: &mut Frame, area: Rect, world: &WorldState, state: &mut QuickCableState) {
    let source = world.source_rack(state.source_port_id);
    let source_label = if matches!(state.source_port_id.owner, DeviceId::Customer(_)) {
        "kund-demarc"
    } else {
        source
            .and_then(|id| world.racks.iter().find(|rack| rack.id == id))
            .map_or("okänt rack", |rack| rack.label.as_str())
    };
    let name = device_name(world, state.source_port_id.owner).unwrap_or("okänd källa");
    let port = world
        .port(state.source_port_id)
        .map_or("?", |port| port.name.as_str());
    let block = Block::default()
        .title(format!(
            " KOPPLA TILL EXTERN // KÄLLA: {source_label} • {name} ({port}) "
        ))
        .borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [preview, map] =
        Layout::horizontal([Constraint::Percentage(35), Constraint::Percentage(65)]).areas(inner);
    render_preview(frame, preview, world, state);
    render_map(frame, map, world, state, source);
}

fn render_preview(frame: &mut Frame, area: Rect, world: &WorldState, state: &mut QuickCableState) {
    let block = Block::default()
        .title(" RACK-PREVIEW ")
        .borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [content, back] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(inner);
    frame.render_widget(
        Paragraph::new("[ Esc / Tillbaka ]").style(Style::default().fg(Color::Cyan)),
        back,
    );
    state.hitboxes.picker_back = Some(back);

    let Some(rack) = state
        .external_picker_hovered_rack
        .and_then(|id| world.racks.iter().find(|rack| rack.id == id))
    else {
        frame.render_widget(
            Paragraph::new("Flytta markören eller hovra över ett rack för att förhandsgranska.")
                .wrap(ratatui::widgets::Wrap { trim: true }),
            content,
        );
        return;
    };
    let (x, y) = state.external_picker_cursor;
    let mut lines = vec![
        Line::styled(
            rack.label.as_str(),
            Style::default()
                .fg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
        ),
        Line::from(format!("Position: ({x}, {y})")),
        Line::from(distance_status(world, state, rack.id)),
        Line::from(""),
    ];
    for (index, slot) in rack.slots.iter().enumerate().rev() {
        if let RackSlot::Occupied {
            device_id,
            is_bottom_u: true,
        } = slot
        {
            let ports = device_ports(world, *device_id);
            let free = ports
                .iter()
                .filter(|port| port.connected_cable.is_none())
                .count();
            let compatible = ports
                .iter()
                .filter(|port| {
                    world
                        .can_connect_ports(state.source_port_id, port.id, state.cable_type())
                        .is_ok()
                })
                .count();
            let name = device_name(world, *device_id).unwrap_or("Okänd enhet");
            lines.push(Line::from(format!(
                "U{:02} {name} • {free} led / {compatible} komp",
                index + 1
            )));
        }
    }
    frame.render_widget(Paragraph::new(lines), content);
}

fn render_map(
    frame: &mut Frame,
    area: Rect,
    world: &WorldState,
    state: &mut QuickCableState,
    source: Option<RackId>,
) {
    let block = Block::default()
        .title(" DATACENTERGOLV (S=Källa @=Spelare) ")
        .borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [map, status, controls] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    state.hitboxes.picker_map = Some(map);
    let status_text = if let Some(id) = state.external_picker_hovered_rack {
        let label = world
            .racks
            .iter()
            .find(|rack| rack.id == id)
            .map_or("Okänt rack", |rack| rack.label.as_str());
        format!("{label} • {}", distance_status(world, state, id))
    } else if !state.external_picker_message.is_empty() {
        state.external_picker_message.clone()
    } else {
        "Markera ett rack.".into()
    };
    frame.render_widget(Paragraph::new(status_text), status);
    frame.render_widget(
        Paragraph::new("[WASD/Pilar/Hjul] Markör [Shift+Hjul] Sidled [Enter/Klick] Välj [Esc]"),
        controls,
    );
    if map.width == 0 || map.height == 0 || world.floor.width == 0 || world.floor.height == 0 {
        return;
    }

    let (tile_w, tile_h) = if map.width >= 4 && map.height >= 2 {
        (4u16, 2u16)
    } else if map.width >= 2 {
        (2u16, 1u16)
    } else {
        (1u16, 1u16)
    };
    let columns = (usize::from(map.width / tile_w)).min(usize::from(world.floor.width));
    let rows = (usize::from(map.height / tile_h)).min(usize::from(world.floor.height));
    if columns == 0 || rows == 0 {
        return;
    }

    let (cursor_x, cursor_y) = state.external_picker_cursor;
    let (mut origin_x, mut origin_y) = state.external_picker_viewport;
    origin_x = origin_x.min(usize::from(world.floor.width).saturating_sub(columns));
    origin_y = origin_y.min(usize::from(world.floor.height).saturating_sub(rows));
    if cursor_x < origin_x {
        origin_x = cursor_x;
    } else if cursor_x >= origin_x + columns {
        origin_x = cursor_x + 1 - columns;
    }
    if cursor_y < origin_y {
        origin_y = cursor_y;
    } else if cursor_y >= origin_y + rows {
        origin_y = cursor_y + 1 - rows;
    }
    state.external_picker_viewport = (origin_x, origin_y);
    let padding_x = (map.width - columns as u16 * tile_w) / 2;
    let padding_y = (map.height - rows as u16 * tile_h) / 2;
    for row in 0..rows {
        for col in 0..columns {
            let (x, y) = (origin_x + col, origin_y + row);
            let rect = Rect::new(
                map.x + padding_x + col as u16 * tile_w,
                map.y + padding_y + row as u16 * tile_h,
                tile_w,
                tile_h,
            );
            state.hitboxes.picker_tiles.push(((x, y), rect));
            for py in 0..tile_h {
                for px in 0..tile_w {
                    let sample_x = usize::from(px) * 8 / usize::from(tile_w);
                    let sample_y = usize::from(py) * 8 / usize::from(tile_h);
                    let color = super::floor_view::pixel(world, x, y, sample_x, sample_y, false);
                    frame.buffer_mut()[(rect.x + px, rect.y + py)].set_bg(color);
                }
            }
            let tile = world.floor.tile(x, y);
            let is_source = matches!(tile, Some(Tile::Rack(id)) if Some(id) == source)
                || (matches!(state.source_port_id.owner, DeviceId::Customer(_))
                    && world.source_position(state.source_port_id) == Some((x, y)));
            let cursor = (x, y) == state.external_picker_cursor;
            let label = if is_source && source.is_none() {
                "S".into()
            } else if (x, y) == (world.player.x, world.player.y) {
                "@".to_string()
            } else {
                match tile {
                    Some(Tile::Rack(id)) if is_source && tile_w > 1 => format!("S{}", id.0 + 1),
                    Some(Tile::Rack(_)) if is_source => "S".into(),
                    Some(Tile::Rack(id)) => format!("{}", id.0 + 1),
                    Some(Tile::CracUnit(_)) => "C".into(),
                    Some(Tile::CustomerDemarc) => "D".into(),
                    Some(Tile::ProcurementTerminal) => "T".into(),
                    Some(Tile::LoadingPallet) => "P".into(),
                    Some(Tile::Wall) => "#".into(),
                    Some(Tile::Door) => "+".into(),
                    _ => " ".into(),
                }
            };
            let style = Style::default()
                .fg(if cursor {
                    Color::Black
                } else if is_source {
                    Color::Cyan
                } else {
                    Color::White
                })
                .bg(if cursor {
                    Color::Yellow
                } else {
                    super::floor_view::pixel(world, x, y, 4, 4, false)
                })
                .add_modifier(Modifier::BOLD);
            frame.render_widget(
                Paragraph::new(label).style(style),
                Rect::new(rect.x, rect.y, rect.width, 1),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::{PortId, PortKind, SwitchId};

    #[test]
    fn reach_status_respects_cable_type_and_dac_topology() {
        let world = WorldState::demo();
        let source = PortId {
            owner: DeviceId::Switch(SwitchId(0)),
            kind: PortKind::Switch(1),
        };
        let mut state = QuickCableState::new(&world, RackId(0), SwitchId(0), source);
        assert!(distance_status(&world, &state, RackId(2)).contains("inom räckvidd"));
        state.selected_cable_index = 1;
        assert!(distance_status(&world, &state, RackId(2)).contains("DAC ej mellan rack"));
        assert!(distance_status(&world, &state, RackId(1)).contains("DAC ej mellan rack"));
        for cable in [2, 4] {
            state.selected_cable_index = cable;
            assert!(distance_status(&world, &state, RackId(2)).contains("inom räckvidd"));
        }
    }
}
