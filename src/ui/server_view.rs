use crate::{
    app::{ServerHitboxes, ServerUi, ServerViewSide},
    sim::{CableType, DeviceId, LinkState, PowerState, RackId, ServerNode, WorldState},
};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};

struct CableGraphic {
    wire: &'static str,
    end: &'static str,
    cable_color: Color,
    wire_color: Color,
    status_color: Color,
    status: String,
}

fn cable_graphic(cable: Option<CableType>, state: &LinkState) -> CableGraphic {
    let (wire, end, cable_color) = match cable {
        None => ("", "", Color::DarkGray),
        Some(CableType::Cat6A) => ("│", "└──▶", Color::Cyan),
        Some(CableType::DacTwinax) => ("│", "└──▶", Color::Rgb(220, 140, 70)),
        Some(CableType::MmfOm4) => ("║", "╚══▶", Color::Rgb(75, 220, 210)),
        Some(CableType::SmfOs2) => ("║", "╚══▶", Color::Yellow),
        Some(CableType::MpoTrunk) => ("║", "╚══▶", Color::Magenta),
    };
    let (wire, end, status_color, status) = match state {
        LinkState::Up { speed_gbps } => (wire, end, Color::Green, format!("UP: {speed_gbps} Gb/s")),
        LinkState::DownNoCable => ("", "", Color::DarkGray, "DOWN: ingen kabel".into()),
        LinkState::DownDirtyFiber => ("┆", "┊", Color::Yellow, "DOWN: smutsig fiber (C)".into()),
        _ => (
            if cable.is_some() { "╳" } else { "" },
            "",
            Color::Red,
            state.to_string(),
        ),
    };
    let wire_color = if matches!(state, LinkState::Up { .. }) {
        cable_color
    } else {
        status_color
    };
    CableGraphic {
        wire,
        end,
        cable_color,
        wire_color,
        status_color,
        status,
    }
}

pub fn render(
    frame: &mut Frame,
    area: Rect,
    world: &WorldState,
    rack_id: RackId,
    selected_node: usize,
    ui: &mut ServerUi,
) {
    ui.hitboxes = ServerHitboxes::default();
    let nodes = world.rack_nodes(rack_id);
    let Some(node) = nodes.get(selected_node) else {
        frame.render_widget(Paragraph::new("Servern finns inte. [Esc] Tillbaka"), area);
        return;
    };
    let [header, body, status, help] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(3),
            Constraint::Length(2),
        ])
        .areas(area);
    let (badge, badge_color) = match node.power_state {
        PowerState::Running => ("ON", Color::Green),
        PowerState::BootingPost(_) => ("POST", Color::Yellow),
        PowerState::Off => ("OFF", Color::DarkGray),
        PowerState::ThermalShutdown => ("THRM", Color::Red),
        PowerState::Fault => ("FAULT", Color::Red),
    };
    let temp_color = if node.cpu_temp_c >= 80.0 {
        Color::Red
    } else if node.cpu_temp_c >= 65.0 {
        Color::Yellow
    } else {
        Color::Green
    };
    let header_text = Line::from(vec![
        Span::styled(
            format!(" {} [{}]  ", node.hostname, node.role),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled("● ", Style::default().fg(badge_color)),
        Span::styled("● ", Style::default().fg(temp_color)),
        Span::styled(
            format!(
                "{} ",
                if node.fans.iter().all(|fan| fan.health > 0.3) {
                    "●"
                } else {
                    "○"
                }
            ),
            Style::default().fg(Color::Green),
        ),
        Span::styled(
            format!(" [{badge}]  {:.1}°C", node.cpu_temp_c),
            Style::default().fg(badge_color),
        ),
    ]);
    let label = match (ui.side, header.width >= 50) {
        (ServerViewSide::Front, true) => "[ Kolla på baksidan ]",
        (ServerViewSide::Rear, true) => "[ Kolla framifrån ]",
        (_, false) => "[Tab] Vänd",
    };
    let title = match (ui.side, header.width >= 50) {
        (ServerViewSide::Front, true) => " FRAMSIDA (FRONT BEZEL) ",
        (ServerViewSide::Rear, true) => " BAKSIDA (REAR I/O) ",
        (ServerViewSide::Front, false) => " FRONT ",
        (ServerViewSide::Rear, false) => " REAR ",
    };
    frame.render_widget(
        Paragraph::new(header_text).block(Block::default().title(title).borders(Borders::ALL)),
        header,
    );
    let width = (label.chars().count() as u16).min(header.width.saturating_sub(2));
    if width > 0 && header.height > 0 {
        let button = Rect::new(header.right() - width - 1, header.y, width, 1);
        frame.render_widget(
            Paragraph::new(label).style(Style::default().fg(Color::Yellow)),
            button,
        );
        ui.hitboxes.flip = Some(button);
    }
    let ports: Vec<_> = std::iter::once(&node.bmc.oob_port)
        .chain(node.nics.iter())
        .collect();
    let selected = ports.get(ui.selected);
    match ui.side {
        ServerViewSide::Front => {
            let chassis = Block::default()
                .title(" SERVER ")
                .borders(Borders::ALL)
                .border_type(BorderType::Double);
            let inner = chassis.inner(body);
            frame.render_widget(chassis, body);
            let [lcd, right] = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(65), Constraint::Percentage(35)])
                .areas(inner);
            if lcd.width > 1 && lcd.height > 1 {
                let active = ui.input.is_some();
                let port_name = selected
                    .map(|port| port.name.as_str())
                    .unwrap_or("ingen port");
                let lcd_block = Block::default()
                    .title(format!(" LCD // MGMT-IP [{port_name}] "))
                    .borders(Borders::ALL)
                    .border_style(Style::default().fg(if active {
                        Color::Yellow
                    } else {
                        Color::Cyan
                    }));
                let lcd_inner = lcd_block.inner(lcd);
                let value = if let Some(input) = &ui.input {
                    let border_width = if lcd_inner.height >= 9 && lcd_inner.width >= 28 {
                        2
                    } else {
                        0
                    };
                    let width = lcd_inner.width.saturating_sub(2 + border_width) as usize;
                    let text = format!("{}_", input.buffer);
                    let tail: String = text
                        .chars()
                        .rev()
                        .take(width)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect();
                    format!("> {tail}")
                } else {
                    selected
                        .and_then(|port| port.ip_config.as_ref())
                        .map(|ip| {
                            format!(
                                "IP: {}/{}  VLAN {}",
                                ip.address,
                                ip.cidr,
                                ip.vlan.map(|v| v.to_string()).unwrap_or_else(|| "-".into())
                            )
                        })
                        .unwrap_or_else(|| "IP: ej konfigurerad".into())
                };
                frame.render_widget(lcd_block, lcd);
                let action = if active {
                    "[Enter] Spara  [Esc] Avbryt"
                } else {
                    "[I / klick] REDIGERA IP"
                };
                let value_style = Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD);
                let action_style = Style::default()
                    .fg(Color::Yellow)
                    .bg(Color::Rgb(0, 100, 110))
                    .add_modifier(Modifier::BOLD);
                if lcd_inner.height >= 9 && lcd_inner.width >= 28 {
                    let content = Rect::new(
                        lcd_inner.x,
                        lcd_inner.y + (lcd_inner.height - 9) / 2,
                        lcd_inner.width,
                        9,
                    );
                    let [heading, _, ip_box, action_box, port_help] = Layout::vertical([
                        Constraint::Length(1),
                        Constraint::Length(1),
                        Constraint::Length(3),
                        Constraint::Length(3),
                        Constraint::Length(1),
                    ])
                    .areas(content);
                    frame.render_widget(
                        Paragraph::new("◆ MANAGEMENT ◆")
                            .alignment(Alignment::Center)
                            .style(Style::default().fg(Color::Cyan)),
                        heading,
                    );
                    frame.render_widget(
                        Paragraph::new(value)
                            .alignment(Alignment::Center)
                            .style(value_style)
                            .block(
                                Block::default()
                                    .borders(Borders::ALL)
                                    .border_style(value_style),
                            ),
                        ip_box,
                    );
                    frame.render_widget(
                        Paragraph::new(action)
                            .alignment(Alignment::Center)
                            .style(action_style)
                            .block(
                                Block::default()
                                    .borders(Borders::ALL)
                                    .border_style(action_style),
                            ),
                        action_box,
                    );
                    frame.render_widget(
                        Paragraph::new("[↑/↓] Välj port").alignment(Alignment::Center),
                        port_help,
                    );
                } else {
                    let content_height = lcd_inner.height.min(3);
                    let content = Rect::new(
                        lcd_inner.x,
                        lcd_inner.y + lcd_inner.height.saturating_sub(content_height) / 2,
                        lcd_inner.width,
                        content_height,
                    );
                    frame.render_widget(
                        Paragraph::new(vec![
                            Line::styled(value, value_style),
                            Line::styled(action, action_style),
                            Line::from("[↑/↓] Välj port"),
                        ])
                        .alignment(Alignment::Center),
                        content,
                    );
                }
                ui.hitboxes.lcd = Some(lcd);
            }
            let [drives, _, power] = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(4),
                    Constraint::Min(0),
                    Constraint::Length(3),
                ])
                .areas(right);
            let drive_text = node
                .storage_bays
                .iter()
                .enumerate()
                .map(|(index, bay)| {
                    let pattern = match bay {
                        None => "░░░",
                        Some(drive) if drive.health_percent < 80 => "▓▓░",
                        Some(_) => "▓▓▓",
                    };
                    format!("{}:[{pattern}]", index + 1)
                })
                .collect::<Vec<_>>()
                .join(" ");
            frame.render_widget(
                Paragraph::new(drive_text)
                    .wrap(Wrap { trim: false })
                    .block(Block::default().title(" DISKFACK ").borders(Borders::ALL)),
                drives,
            );
            if power.width > 0 && power.height > 0 {
                let power_text = Line::from(vec![
                    Span::styled(
                        "[ PWR ]",
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(format!("  [●] {badge}"), Style::default().fg(badge_color)),
                ]);
                frame.render_widget(
                    Paragraph::new(power_text)
                        .alignment(Alignment::Center)
                        .block(
                            Block::default()
                                .title(" STRÖM ")
                                .borders(Borders::ALL)
                                .border_style(Style::default().fg(Color::Yellow)),
                        ),
                    power,
                );
                ui.hitboxes.power = Some(power);
            }
        }
        ServerViewSide::Rear => render_rear(frame, body, world, rack_id, node, &ports, ui),
    }
    let status_text = if ui.message.is_empty() {
        selected
            .map(|port| format!("{}: {}", port.name, port.link_state))
            .unwrap_or_else(|| "Servern saknar portar.".into())
    } else {
        ui.message.clone()
    };
    frame.render_widget(
        Paragraph::new(status_text)
            .wrap(Wrap { trim: false })
            .block(Block::default().title(" STATUS ").borders(Borders::ALL)),
        status,
    );
    let help_text = match ui.side {
        ServerViewSide::Front => {
            "[Tab/klick] Vänd  [↑/↓] Port  [I/klick] IP  [Space/klick] Ström\n[Esc] Rack  [F5/F9] Spara/ladda  [Q] Avsluta"
        }
        ServerViewSide::Rear => {
            "[←/→/klick] Port [Enter] Kabelmål [P] Ping [L] Portlista [Tab] Vänd\n[X] Loss [C] Rengör [G] Optik [V] Dra om [A] Admin [Esc] Rack"
        }
    };
    frame.render_widget(Paragraph::new(help_text), help);
}

fn render_rear(
    frame: &mut Frame,
    area: Rect,
    world: &WorldState,
    rack_id: RackId,
    node: &ServerNode,
    ports: &[&crate::sim::NetworkPort],
    ui: &mut ServerUi,
) {
    let [hardware, ports_area] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(5), Constraint::Min(0)])
        .areas(area);
    let [psus, fans] = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(45), Constraint::Percentage(55)])
        .areas(hardware);
    let rack = world.racks.iter().find(|rack| rack.id == rack_id);
    let a =
        rack.is_some_and(|rack| rack.pdu_a.active) && node.psu_a.connected && node.psu_a.healthy;
    let b =
        rack.is_some_and(|rack| rack.pdu_b.active) && node.psu_b.connected && node.psu_b.healthy;
    let supplies = u8::from(a) + u8::from(b);
    let power = if supplies > 0 {
        node.power_w / f32::from(supplies)
    } else {
        0.0
    };
    let psu_line = |label: &str, connected: bool, healthy: bool, active: bool| {
        let state = if !connected || !healthy {
            "FAULT"
        } else if !active {
            "NO AC"
        } else {
            "AC IN: OK"
        };
        Line::styled(
            format!(
                "{label} [{state}] {:.0} W",
                if active { power } else { 0.0 }
            ),
            Style::default().fg(if active { Color::Green } else { Color::Red }),
        )
    };
    frame.render_widget(
        Paragraph::new(vec![
            psu_line("PSU-A", node.psu_a.connected, node.psu_a.healthy, a),
            psu_line("PSU-B", node.psu_b.connected, node.psu_b.healthy, b),
        ])
        .block(Block::default().title(" PSU ").borders(Borders::ALL)),
        psus,
    );
    let fan_lines = node
        .fans
        .iter()
        .enumerate()
        .map(|(i, fan)| {
            Span::styled(
                format!(" (⚙{}) {} RPM ", i + 1, fan.rpm),
                Style::default().fg(
                    if fan.health <= 0.3 || (node.power_state.is_powered() && fan.rpm == 0) {
                        Color::Red
                    } else if !node.power_state.is_powered() {
                        Color::DarkGray
                    } else if fan.health < 0.8 {
                        Color::Yellow
                    } else {
                        Color::Green
                    },
                ),
            )
        })
        .collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(Line::from(fan_lines))
            .wrap(Wrap { trim: false })
            .block(Block::default().title(" FLÄKTAR ").borders(Borders::ALL)),
        fans,
    );
    if ports.is_empty() || ports_area.width == 0 || ports_area.height == 0 {
        return;
    }
    let visible = (usize::from(ports_area.width) / 28).max(1).min(ports.len());
    let start = ui
        .selected
        .saturating_add(1)
        .saturating_sub(visible)
        .min(ports.len().saturating_sub(visible));
    let card_width = ports_area.width / visible as u16;
    for (column, (index, port)) in ports
        .iter()
        .enumerate()
        .skip(start)
        .take(visible)
        .enumerate()
    {
        let x = ports_area.x + column as u16 * card_width;
        let width = if column + 1 == visible {
            ports_area.right().saturating_sub(x)
        } else {
            card_width
        };
        let rect = Rect::new(x, ports_area.y, width, ports_area.height);
        if rect.width == 0 || rect.height == 0 {
            continue;
        }
        let cable = port
            .connected_cable
            .and_then(|id| world.cables.iter().find(|cable| cable.id == id));
        let graphic = cable_graphic(cable.map(|cable| cable.cable_type), &port.link_state);
        let target = cable
            .and_then(|cable| {
                let peer = if cable.end_a == port.id {
                    cable.end_b
                } else if cable.end_b == port.id {
                    cable.end_a
                } else {
                    return None;
                };
                match peer.owner {
                    DeviceId::Server(id) => world
                        .nodes
                        .iter()
                        .find(|node| node.id == id)
                        .map(|node| node.hostname.as_str()),
                    DeviceId::Switch(id) => world
                        .switches
                        .iter()
                        .find(|switch| switch.id == id)
                        .map(|switch| switch.hostname.as_str()),
                    DeviceId::Customer(_) => Some("Kunddemarc"),
                }
            })
            .unwrap_or("-");
        let (socket_top, socket_middle, socket_bottom) = if rect.width >= 16 {
            (
                "┌──────────┐",
                if cable.is_some() {
                    "│  ██████  │"
                } else {
                    "│          │"
                },
                "└──────────┘",
            )
        } else {
            (
                "┌──────┐",
                if cable.is_some() {
                    "│ ████ │"
                } else {
                    "│      │"
                },
                "└──────┘",
            )
        };
        let lines = vec![
            Line::from(socket_top),
            Line::styled(socket_middle, Style::default().fg(graphic.cable_color)),
            Line::from(socket_bottom),
            Line::styled(graphic.wire, Style::default().fg(graphic.wire_color)),
            Line::styled(
                format!("   {}", graphic.end),
                Style::default().fg(graphic.wire_color),
            ),
            Line::styled(
                cable
                    .map(|cable| format!("[{}]", cable.cable_type))
                    .unwrap_or_else(|| "[tom]".into()),
                Style::default().fg(graphic.cable_color),
            ),
            Line::from(format!("→ {target}")),
            Line::styled(graphic.status, Style::default().fg(graphic.status_color)),
        ];
        let border = if index == ui.selected {
            Color::Yellow
        } else {
            Color::DarkGray
        };
        frame.render_widget(
            Paragraph::new(lines)
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: false })
                .block(
                    Block::default()
                        .title(format!(" {} {} ", port.name, port.form_factor))
                        .borders(Borders::ALL)
                        .border_style(Style::default().fg(border)),
                ),
            rect,
        );
        ui.hitboxes.ports.push((port.id, rect));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sim::LinkError;

    #[test]
    fn cable_graphics_show_media_and_link_faults() {
        for (cable, wire, end, color) in [
            (CableType::Cat6A, "│", "└──▶", Color::Cyan),
            (CableType::DacTwinax, "│", "└──▶", Color::Rgb(220, 140, 70)),
            (CableType::MmfOm4, "║", "╚══▶", Color::Rgb(75, 220, 210)),
            (CableType::SmfOs2, "║", "╚══▶", Color::Yellow),
            (CableType::MpoTrunk, "║", "╚══▶", Color::Magenta),
        ] {
            let graphic = cable_graphic(Some(cable), &LinkState::Up { speed_gbps: 25 });
            assert_eq!(
                (graphic.wire, graphic.end, graphic.wire_color),
                (wire, end, color)
            );
            assert_eq!(graphic.status_color, Color::Green);
            assert_eq!(graphic.status, "UP: 25 Gb/s");
        }
        let empty = cable_graphic(None, &LinkState::DownNoCable);
        assert_eq!(
            (empty.wire, empty.end, empty.status_color),
            ("", "", Color::DarkGray)
        );
        let dirty = cable_graphic(Some(CableType::MmfOm4), &LinkState::DownDirtyFiber);
        assert_eq!(
            (dirty.wire, dirty.end, dirty.wire_color),
            ("┆", "┊", Color::Yellow)
        );
        let mismatch = cable_graphic(
            Some(CableType::MmfOm4),
            &LinkState::DownMismatch(LinkError::MissingTransceiver),
        );
        assert_eq!((mismatch.wire, mismatch.wire_color), ("╳", Color::Red));
        assert!(mismatch.status.contains("transceiver saknas"));
        for state in [
            LinkState::DownAdmin,
            LinkState::DownPeerAdmin,
            LinkState::DownPower,
        ] {
            let graphic = cable_graphic(Some(CableType::Cat6A), &state);
            assert_eq!((graphic.wire, graphic.wire_color), ("╳", Color::Red));
        }
    }
}
