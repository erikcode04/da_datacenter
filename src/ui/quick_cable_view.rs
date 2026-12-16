use crate::{
    app::quick_cable::{
        CABLE_TYPES, QuickCableHitboxes, QuickCableState, device_name, device_ports,
    },
    sim::{CableError, RackSlot, WorldState},
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Paragraph},
};

fn keep_visible(index: usize, len: usize, visible: usize, offset: &mut usize) {
    *offset = (*offset).min(len.saturating_sub(visible));
    if visible == 0 {
        return;
    }
    if index < *offset {
        *offset = index;
    } else if index >= *offset + visible {
        *offset = index + 1 - visible;
    }
}

pub fn render(frame: &mut Frame, area: Rect, world: &WorldState, state: &mut QuickCableState) {
    state.hitboxes = QuickCableHitboxes::default();
    if state.external_picker_open {
        super::external_rack_picker::render(frame, area, world, state);
        return;
    }
    let source_name = device_name(world, state.source_port_id.owner).unwrap_or("Okänd källa");
    let source_port = world
        .port(state.source_port_id)
        .map_or("?", |port| port.name.as_str());
    let block = Block::default()
        .title(format!(
            " SNABBKABLING // KÄLLA: {source_name} ({source_port}) [Esc] Tillbaka "
        ))
        .borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [header, body] = Layout::vertical([Constraint::Length(1), Constraint::Min(0)]).areas(inner);
    let external_label = if header.width >= 70 {
        "[X] Koppla till extern"
    } else {
        "[X] Extern"
    };
    let [prev, rack, next, external, next_source] = Layout::horizontal([
        Constraint::Length(7),
        Constraint::Min(5),
        Constraint::Length(7),
        Constraint::Length(external_label.chars().count() as u16),
        Constraint::Length(23),
    ])
    .areas(header);
    frame.render_widget(Paragraph::new("[Q <]"), prev);
    frame.render_widget(
        Paragraph::new(
            world
                .racks
                .iter()
                .find(|item| item.id == state.target_rack_id)
                .map_or("Okänt rack", |item| item.label.as_str()),
        ),
        rack,
    );
    frame.render_widget(Paragraph::new("[E >]"), next);
    frame.render_widget(
        Paragraph::new(external_label).style(
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        external,
    );
    frame.render_widget(
        Paragraph::new(
            if matches!(
                state.source_port_id.owner,
                crate::sim::DeviceId::Customer(_)
            ) {
                "Kundporten är låst"
            } else {
                "[Tab] Nästa lediga port"
            },
        ),
        next_source,
    );
    state.hitboxes.previous_rack = Some(prev);
    state.hitboxes.next_rack = Some(next);
    state.hitboxes.external_button = Some(external);
    state.hitboxes.next_source = Some(next_source);

    let [rack_area, right] =
        Layout::horizontal([Constraint::Percentage(40), Constraint::Percentage(60)]).areas(body);
    let [cables, target] =
        Layout::vertical([Constraint::Percentage(30), Constraint::Percentage(70)]).areas(right);
    render_rack(frame, rack_area, world, state);
    render_cables(frame, cables, world, state);
    render_target(frame, target, world, state);
}

fn render_rack(frame: &mut Frame, area: Rect, world: &WorldState, state: &mut QuickCableState) {
    let block = Block::default().title(" RACK [W/S] ").borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    state.hitboxes.rack_list = Some(inner);
    let Some(rack) = world
        .racks
        .iter()
        .find(|rack| rack.id == state.target_rack_id)
    else {
        frame.render_widget(Paragraph::new("Racket finns inte."), inner);
        return;
    };
    let selected_row = state.selected_device.and_then(|selected| {
        rack.slots.iter().rev().position(|slot| {
            matches!(slot, RackSlot::Occupied { device_id, is_bottom_u: true } if *device_id == selected)
        })
    });
    let visible = usize::from(inner.height);
    if let Some(index) = selected_row {
        keep_visible(
            index,
            rack.slots.len(),
            visible,
            &mut state.rack_scroll_offset,
        );
    } else {
        state.rack_scroll_offset = state
            .rack_scroll_offset
            .min(rack.slots.len().saturating_sub(visible));
    }
    for (row, (index, slot)) in rack
        .slots
        .iter()
        .enumerate()
        .rev()
        .skip(state.rack_scroll_offset)
        .take(visible)
        .enumerate()
    {
        let rect = Rect::new(inner.x, inner.y + row as u16, inner.width, 1);
        let (text, style) = match slot {
            RackSlot::Empty => (
                format!("U{:02} │ Tom", index + 1),
                Style::default().fg(Color::DarkGray),
            ),
            RackSlot::BlankingPanel => (
                format!("U{:02} │ Blankningspanel", index + 1),
                Style::default().fg(Color::DarkGray),
            ),
            RackSlot::Occupied {
                device_id,
                is_bottom_u,
            } => {
                let selected = state.selected_device == Some(*device_id);
                let name = device_name(world, *device_id).unwrap_or("Okänd enhet");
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
                state.hitboxes.devices.push((*device_id, rect));
                let text = if *is_bottom_u {
                    format!(
                        "U{:02} {} {} • {free} lediga / {compatible} komp.",
                        index + 1,
                        if selected { "▶" } else { "│" },
                        name
                    )
                } else {
                    format!("U{:02} │ {name} (forts.)", index + 1)
                };
                (
                    text,
                    if selected {
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default()
                    },
                )
            }
        };
        frame.render_widget(Paragraph::new(text).style(style), rect);
    }
}

fn render_cables(frame: &mut Frame, area: Rect, world: &WorldState, state: &mut QuickCableState) {
    let block = Block::default()
        .title(" KABELVÄLJARE [↑/↓, R] ")
        .borders(if area.height >= 3 {
            Borders::ALL
        } else {
            Borders::NONE
        });
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [routing, list] = Layout::vertical([
        Constraint::Length(u16::from(inner.height >= 2)),
        Constraint::Min(0),
    ])
    .areas(inner);
    frame.render_widget(
        Paragraph::new(format!(
            "[R] Dragning: {}",
            if state.neatly_routed {
                "Ordnad"
            } else {
                "Oordnad"
            }
        )),
        routing,
    );
    state.hitboxes.routing = Some(routing);
    state.hitboxes.cable_list = Some(list);
    let visible = usize::from(list.height);
    keep_visible(
        state.selected_cable_index,
        CABLE_TYPES.len(),
        visible,
        &mut state.cable_scroll_offset,
    );
    for (row, (index, cable)) in CABLE_TYPES
        .iter()
        .enumerate()
        .skip(state.cable_scroll_offset)
        .take(visible)
        .enumerate()
    {
        let rect = Rect::new(list.x, list.y + row as u16, list.width, 1);
        let selected = index == state.selected_cable_index;
        let label = format!(
            "{} {cable} • {} st • max {:.0} m • {:?}",
            if selected { "▶" } else { " " },
            world.player_gear.count_cables(*cable),
            cable.max_length(),
            cable.connector(),
        );
        frame.render_widget(
            Paragraph::new(label).style(if selected {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            }),
            rect,
        );
        state.hitboxes.cables.push((index, rect));
    }
}

fn render_target(frame: &mut Frame, area: Rect, world: &WorldState, state: &mut QuickCableState) {
    let title = state
        .selected_device
        .and_then(|device| device_name(world, device))
        .map_or_else(
            || " MÅLENHET ".to_string(),
            |name| format!(" BAKSIDA: {name} [A/D, Enter] "),
        );
    let block = Block::default().title(title).borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [port_area, preview, status] = Layout::vertical([
        Constraint::Min(0),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    frame.render_widget(
        Paragraph::new(state.message.as_str()).style(Style::default().fg(Color::Yellow)),
        status,
    );
    let Some(device) = state.selected_device else {
        frame.render_widget(Paragraph::new("Välj en enhet i racket."), port_area);
        return;
    };
    let ports = device_ports(world, device);
    if ports.is_empty() {
        frame.render_widget(Paragraph::new("Enheten saknar portar."), port_area);
        return;
    }
    state.selected_target_port_index = state.selected_target_port_index.min(ports.len() - 1);
    let compact = port_area.height < 6;
    let width = if compact { 1 } else { 14 };
    let visible = if compact {
        usize::from(port_area.height)
    } else {
        usize::from(port_area.width / width).max(1)
    };
    keep_visible(
        state.selected_target_port_index,
        ports.len(),
        visible,
        &mut state.target_port_scroll_offset,
    );
    for (row, (index, port)) in ports
        .iter()
        .enumerate()
        .skip(state.target_port_scroll_offset)
        .take(visible)
        .enumerate()
    {
        let rect = if compact {
            Rect::new(port_area.x, port_area.y + row as u16, port_area.width, 1)
        } else {
            let x = port_area.x + row as u16 * width;
            Rect::new(
                x,
                port_area.y,
                width.min(port_area.right().saturating_sub(x)),
                port_area.height.min(7),
            )
        };
        let validation = world.can_connect_ports(state.source_port_id, port.id, state.cable_type());
        let color = match &validation {
            Ok(_) => Color::Green,
            Err(CableError::LinkMismatch(_)) => Color::Yellow,
            Err(_) => Color::Red,
        };
        let selected = index == state.selected_target_port_index;
        let style = Style::default().fg(color).add_modifier(if selected {
            Modifier::BOLD
        } else {
            Modifier::empty()
        });
        let optic = port
            .transceiver
            .as_ref()
            .map_or("-", |transceiver| transceiver.model.as_str());
        let label = if port.connected_cable.is_some() {
            "UPPTAGEN"
        } else if validation.is_ok() {
            "LEDIG"
        } else {
            "EJ KOMPATIBEL"
        };
        let text = if compact {
            format!(
                "{} {} {} {label}",
                if selected { "▶" } else { " " },
                port.name,
                port.form_factor
            )
        } else {
            format!(
                "{}\n┌──────────┐\n│ {} │\n└────●─────┘\n{}\n{}",
                port.name, port.form_factor, optic, label
            )
        };
        frame.render_widget(Paragraph::new(text).style(style), rect);
        state.hitboxes.ports.push((port.id, rect));
    }
    let selected = ports[state.selected_target_port_index];
    let description =
        match world.can_connect_ports(state.source_port_id, selected.id, state.cable_type()) {
            Ok(length) => format!(
                "{} → {} • {} • {length:.1} m",
                world
                    .port(state.source_port_id)
                    .map_or("?", |port| port.name.as_str()),
                selected.name,
                state.cable_type()
            ),
            Err(error) => format!("{}: {error}", selected.name),
        };
    frame.render_widget(Paragraph::new(description), preview);
}
