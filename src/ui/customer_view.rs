use std::net::Ipv4Addr;

use crossterm::event::KeyCode;
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph, Wrap},
};

use crate::{
    app::{CustomerUi, quick_cable::device_name},
    sim::{ContractStatus, NetworkPort, PowerState, RackSlot, WorldState},
};

fn subnet(address: &str, prefix: u8) -> Option<(Ipv4Addr, u8)> {
    let address: Ipv4Addr = address.parse().ok()?;
    let mask = u32::MAX
        .checked_shl(u32::from(32u8.checked_sub(prefix)?))
        .unwrap_or(0);
    Some((Ipv4Addr::from(u32::from(address) & mask), prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subnet_handles_prefix_boundaries_and_invalid_values() {
        assert_eq!(
            subnet("10.0.0.101", 24),
            Some(("10.0.0.0".parse().unwrap(), 24))
        );
        assert_eq!(
            subnet("10.0.0.101", 0),
            Some(("0.0.0.0".parse().unwrap(), 0))
        );
        assert_eq!(
            subnet("10.0.0.101", 32),
            Some(("10.0.0.101".parse().unwrap(), 32))
        );
        assert_eq!(subnet("10.0.0.101", 33), None);
        assert_eq!(subnet("not-an-ip", 24), None);
    }
}

fn peer_description(world: &WorldState, port: &NetworkPort) -> String {
    let Some(cable_id) = port.connected_cable else {
        return "Ledig (redo att kopplas in)".into();
    };
    let Some(cable) = world.cables.iter().find(|cable| cable.id == cable_id) else {
        return "Fel: kabelreferensen saknas".into();
    };
    let peer = if cable.end_a == port.id {
        cable.end_b
    } else if cable.end_b == port.id {
        cable.end_a
    } else {
        return "Fel: kabeln är inte ansluten till porten".into();
    };
    let rack = world
        .racks
        .iter()
        .find(|rack| {
            rack.slots.iter().any(|slot| {
        matches!(slot, RackSlot::Occupied { device_id, .. } if *device_id == peer.owner)
    })
        })
        .map_or("Okänt rack", |rack| rack.label.as_str());
    let name = device_name(world, peer.owner).unwrap_or("Okänd enhet");
    let port_name = world
        .port(peer)
        .map_or("okänd port", |port| port.name.as_str());
    format!(
        "{rack} • {name} ({port_name}) • {} {:.1} m",
        cable.cable_type, cable.length_meters
    )
}

pub fn render(frame: &mut Frame, area: Rect, world: &WorldState, ui: &mut CustomerUi) {
    ui.port_rects.clear();
    ui.action_rects.clear();
    ui.port_list_rect = None;
    let title = world.customer_demarc.as_ref().map_or_else(
        || " CLIENT // DEMARC SAKNAS ".into(),
        |demarc| {
            format!(
                " CLIENT // {} ({}, {}) ",
                demarc.label, demarc.grid_pos.0, demarc.grid_pos.1
            )
        },
    );
    let block = Block::default().title(title).borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [body, footer] = Layout::vertical([Constraint::Min(0), Constraint::Length(2)]).areas(inner);
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)]).areas(body);

    let mut lines = Vec::new();
    if let Some(contract) = world.contracts.get(ui.contract_idx) {
        let (status, color) = match &contract.status {
            ContractStatus::PendingLink => ("VÄNTAR PÅ LÄNK", Color::Yellow),
            ContractStatus::PendingServer => ("VÄNTAR PÅ SERVER", Color::Yellow),
            ContractStatus::Active => ("AKTIV", Color::Green),
            ContractStatus::Breached(_) => ("BRUTEN", Color::Red),
        };
        lines.push(Line::from(format!("Kund: {}", contract.customer_name)));
        lines.push(Line::styled(
            format!(
                "Status: [{status}] ({:.1} kr/tick)",
                contract.payout_per_tick
            ),
            Style::default().fg(color),
        ));
        if let ContractStatus::Breached(reason) = &contract.status {
            lines.push(Line::styled(
                format!("Orsak: {reason}"),
                Style::default().fg(Color::Red),
            ));
        }

        lines.push(Line::from(""));
        lines.push(Line::from("Hårdvaru- & SLA-krav:"));
        lines.push(Line::from(format!(
            "Roll: {} | RAM: {} GB",
            contract.required_role, contract.min_ram_gb
        )));
        lines.push(Line::from(format!(
            "Lagring: {} GB",
            contract.min_storage_gb
        )));
        let node = contract
            .assigned_node
            .and_then(|id| world.nodes.iter().find(|node| node.id == id));
        if let Some(node) = node {
            let ram = node
                .dimm_slots
                .iter()
                .flatten()
                .map(|module| module.capacity_gb)
                .sum::<u32>();
            let storage = node
                .storage_bays
                .iter()
                .flatten()
                .map(|disk| disk.capacity_gb)
                .sum::<u32>();
            lines.push(Line::from(format!(
                "Server: {} | {}",
                node.hostname, node.power_state
            )));
            lines.push(Line::from(format!(
                "Roll {} | RAM {} | Disk {} | Ström {}",
                if node.role == contract.required_role {
                    "OK"
                } else {
                    "FEL"
                },
                if ram >= contract.min_ram_gb {
                    "OK"
                } else {
                    "FEL"
                },
                if storage >= contract.min_storage_gb {
                    "OK"
                } else {
                    "FEL"
                },
                if node.power_state == PowerState::Running {
                    "OK"
                } else {
                    "FEL"
                }
            )));
        } else {
            lines.push(Line::from("Server: ingen tilldelad eller server saknas"));
        }
        lines.push(Line::from(""));
        lines.push(Line::from("Nätverk & IP att konfigurera mot:"));
        let target = contract
            .customer_ip_cidr
            .split_once('/')
            .and_then(|(ip, cidr)| {
                cidr.parse::<u8>()
                    .ok()
                    .and_then(|prefix| subnet(ip, prefix))
            });
        lines.push(Line::from(format!(
            "Kund-IP: {}",
            if contract.customer_ip_cidr.is_empty() {
                "SAKNAS"
            } else {
                &contract.customer_ip_cidr
            }
        )));
        lines.push(Line::from(format!(
            "Målsubnät: {} • VLAN {}",
            target.map_or_else(
                || "SAKNAS / OGILTIGT".into(),
                |(ip, prefix)| format!("{ip}/{prefix}")
            ),
            contract.required_vlan
        )));
        lines.push(Line::from(format!(
            "Gateway: {}",
            contract.gateway_ip.as_deref().unwrap_or("Ingen angiven")
        )));
        lines.push(Line::from(format!(
            "Kundport: {}",
            contract
                .target_port_name
                .as_deref()
                .unwrap_or("Valfri på VLAN")
        )));
        if let Some(node) = node {
            let matching = node
                .nics
                .iter()
                .filter_map(|nic| nic.ip_config.as_ref())
                .find(|ip| {
                    target.is_some()
                        && subnet(&ip.address, ip.cidr) == target
                        && ip.vlan == Some(contract.required_vlan)
                });
            let configured =
                matching.or_else(|| node.nics.iter().find_map(|nic| nic.ip_config.as_ref()));
            let (text, color) = match configured {
                Some(ip) if matching.is_some() => (
                    format!(
                        "{}/{} • VLAN {} [OK]",
                        ip.address, ip.cidr, contract.required_vlan
                    ),
                    Color::Green,
                ),
                Some(ip) => (
                    format!(
                        "{}/{} • VLAN {} [FEL SUBNÄT / VLAN]",
                        ip.address,
                        ip.cidr,
                        ip.vlan
                            .map_or_else(|| "saknas".into(), |vlan| vlan.to_string())
                    ),
                    Color::Red,
                ),
                None => ("SAKNAR IP".into(), Color::Yellow),
            };
            lines.push(Line::styled(
                format!("Din server: {text}"),
                Style::default().fg(color),
            ));
        } else {
            lines.push(Line::styled(
                "Din server: SAKNAS",
                Style::default().fg(Color::Yellow),
            ));
        }
        lines.push(Line::from("[Space/T] Byt server • [W/S] Kontrakt"));
    } else {
        lines.push(Line::from("Inga kontrakt"));
    }
    frame.render_widget(
        Paragraph::new(lines)
            .block(Block::default().title(" KONTRAKT ").borders(Borders::ALL))
            .wrap(Wrap { trim: false }),
        left,
    );

    let [list_area, actions] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(6)]).areas(right);
    let list_block = Block::default()
        .title(" CLIENT PORT-MENY [↑↓ / klick] ")
        .borders(Borders::ALL);
    let list = list_block.inner(list_area);
    frame.render_widget(list_block, list_area);
    ui.port_list_rect = Some(list);
    let ports = world
        .customer_demarc
        .as_ref()
        .map(|demarc| demarc.ports.as_slice())
        .unwrap_or_default();
    if !ports.is_empty() {
        ui.selected_port = ui.selected_port.min(ports.len() - 1);
        let visible = (usize::from(list.height) / 3).max(1);
        if ui.selected_port < ui.port_scroll {
            ui.port_scroll = ui.selected_port;
        } else if ui.selected_port >= ui.port_scroll + visible {
            ui.port_scroll = ui.selected_port + 1 - visible;
        }
        ui.port_scroll = ui.port_scroll.min(ports.len() - 1);
        for (row, (index, port)) in ports
            .iter()
            .enumerate()
            .skip(ui.port_scroll)
            .take(visible)
            .enumerate()
        {
            let y = list.y.saturating_add((row * 3) as u16);
            if y >= list.bottom() {
                break;
            }
            let rect = Rect::new(list.x, y, list.width, (list.bottom() - y).min(3));
            ui.port_rects.push((index, rect));
            let ip = port.ip_config.as_ref().map_or_else(
                || "IP: saknas".into(),
                |ip| {
                    format!(
                        "IP: {}/{} GW: {} VLAN {}",
                        ip.address,
                        ip.cidr,
                        ip.gateway.as_deref().unwrap_or("ingen"),
                        ip.vlan.map_or_else(|| "saknas".into(), |v| v.to_string())
                    )
                },
            );
            let optic = port
                .transceiver
                .as_ref()
                .map_or("Ingen", |optic| optic.model.as_str());
            let text = vec![
                Line::from(format!(
                    "{} [{}] {} • {} • {}",
                    if index == ui.selected_port {
                        "▶"
                    } else {
                        " "
                    },
                    port.name,
                    port.form_factor,
                    port.link_state,
                    optic
                )),
                Line::from(format!("  {ip}")),
                Line::from(format!("  └─ {}", peer_description(world, port))),
            ];
            let style = if index == ui.selected_port {
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            frame.render_widget(Paragraph::new(text).style(style), rect);
        }
    } else {
        frame.render_widget(Paragraph::new("Inga kundportar"), list);
    }
    let block = Block::default().title(" ÅTGÄRDER ").borders(Borders::ALL);
    let inner = block.inner(actions);
    frame.render_widget(block, actions);
    let rows = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .split(inner);
    let selected = ports
        .get(ui.selected_port)
        .map_or("Ingen vald port".into(), |port| {
            format!(
                "Vald: {} • {} • {} • {}",
                port.name,
                port.form_factor,
                port.transceiver
                    .as_ref()
                    .map_or("Ingen", |optic| optic.model.as_str()),
                port.ip_config.as_ref().map_or_else(
                    || "IP saknas".into(),
                    |ip| format!("{}/{}", ip.address, ip.cidr)
                )
            )
        });
    frame.render_widget(Paragraph::new(selected), rows[0]);
    for (row, buttons) in [
        [
            (KeyCode::Char('f'), "[F] Extern rackväljare"),
            (KeyCode::Enter, "[Enter] Portpanel"),
        ]
        .as_slice(),
        [
            (KeyCode::Char('x'), "[X] Koppla loss"),
            (KeyCode::Char('g'), "[G] Transceiver"),
        ]
        .as_slice(),
        [
            (KeyCode::Char('c'), "[C] Rengör"),
            (KeyCode::Char('a'), "[A] Admin"),
        ]
        .as_slice(),
    ]
    .iter()
    .enumerate()
    {
        let columns = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(rows[row + 1]);
        for ((key, label), rect) in buttons.iter().zip(columns.iter()) {
            if rect.width > 0 && rect.height > 0 {
                ui.action_rects.push((*key, *rect));
                frame.render_widget(
                    Paragraph::new(*label).style(Style::default().fg(Color::Cyan)),
                    *rect,
                );
            }
        }
    }
    frame.render_widget(
        Paragraph::new(format!(
            "Saldo: {:.2} kr • Netto/tick: {:+.2} kr | [Esc/E] Tillbaka\n{}",
            world.balance,
            world.last_revenue_per_tick - world.last_power_cost_per_tick,
            ui.message
        )),
        footer,
    );
}
