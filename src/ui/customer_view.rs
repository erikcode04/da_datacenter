use crate::{
    app::CustomerUi,
    sim::{ContractStatus, PowerState, WorldState},
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
};

pub fn render(frame: &mut Frame, area: Rect, world: &WorldState, ui: &CustomerUi) {
    let demarc = world.customer_demarc.as_ref();
    let demarc_label = demarc.map(|d| d.label.as_str()).unwrap_or("OKÄND DEMARC");
    let port_status = demarc
        .map(|d| d.port.link_state.to_string())
        .unwrap_or_else(|| "Ingen port".into());
    let peer = demarc
        .and_then(|d| d.port.connected_cable)
        .and_then(|cable_id| world.cables.iter().find(|c| c.id == cable_id))
        .map(|cable| {
            let peer_id = if demarc.is_some_and(|d| cable.end_a == d.port.id) {
                cable.end_b
            } else {
                cable.end_a
            };
            match peer_id.owner {
                crate::sim::DeviceId::Server(id) => world
                    .nodes
                    .iter()
                    .find(|node| node.id == id)
                    .map(|node| {
                        format!(
                            "{} ({})",
                            node.hostname,
                            world
                                .port(peer_id)
                                .map(|p| p.name.as_str())
                                .unwrap_or("port")
                        )
                    })
                    .unwrap_or_else(|| "Okänd server".into()),
                crate::sim::DeviceId::Switch(id) => world
                    .switches
                    .iter()
                    .find(|switch| switch.id == id)
                    .map(|switch| {
                        format!(
                            "{} ({})",
                            switch.hostname,
                            world
                                .port(peer_id)
                                .map(|p| p.name.as_str())
                                .unwrap_or("port")
                        )
                    })
                    .unwrap_or_else(|| "Okänd switch".into()),
                crate::sim::DeviceId::Customer(_) => "Kundport".into(),
            }
        })
        .unwrap_or_else(|| "Ingen kabel ansluten".into());

    let [header, body, footer] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(4),
        ])
        .areas(area);
    frame.render_widget(
        Paragraph::new(format!(
            "KUND-DEMARC // {demarc_label} (1, 4) | PORT: cust0 | {port_status} | Kabel: {peer}"
        ))
        .block(Block::default().borders(Borders::ALL)),
        header,
    );

    let [left, right] = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(62), Constraint::Percentage(38)])
        .areas(body);

    let mut contract_lines = vec![];
    if let Some(contract) = world.contracts.get(ui.contract_idx) {
        let (status_label, status_color) = match &contract.status {
            ContractStatus::PendingLink => ("VÄNTAR PÅ LÄNK", Color::Yellow),
            ContractStatus::PendingServer => ("VÄNTAR PÅ SERVER", Color::Yellow),
            ContractStatus::Active => ("AKTIV", Color::Green),
            ContractStatus::Breached(_) => ("BRUTEN", Color::Red),
        };
        contract_lines.push(Line::from(vec![Span::styled(
            format!("[{}]", status_label),
            Style::default()
                .fg(status_color)
                .add_modifier(Modifier::BOLD),
        )]));
        contract_lines.push(Line::from(contract.customer_name.clone()));
        contract_lines.push(Line::from(format!("Roll: {}", contract.required_role)));
        contract_lines.push(Line::from(format!("Min RAM: {} GB", contract.min_ram_gb)));
        contract_lines.push(Line::from(format!(
            "Min lagring: {} GB",
            contract.min_storage_gb
        )));
        contract_lines.push(Line::from(format!("VLAN: {}", contract.required_vlan)));
        contract_lines.push(Line::from(format!(
            "Ersättning/tick: {:.1} kr",
            contract.payout_per_tick
        )));
        if let ContractStatus::Breached(reason) = &contract.status {
            contract_lines.push(Line::styled(
                format!("Orsak: {reason}"),
                Style::default().fg(Color::Red),
            ));
        }
        if let Some(node_id) = contract.assigned_node {
            if let Some(node) = world.nodes.iter().find(|node| node.id == node_id) {
                let ram_ok = node
                    .dimm_slots
                    .iter()
                    .filter_map(|m| m.as_ref())
                    .map(|m| m.capacity_gb)
                    .sum::<u32>()
                    >= contract.min_ram_gb;
                let storage_ok = node
                    .storage_bays
                    .iter()
                    .filter_map(|d| d.as_ref())
                    .map(|d| d.capacity_gb)
                    .sum::<u32>()
                    >= contract.min_storage_gb;
                let role_ok = node.role == contract.required_role;
                let running_ok = node.power_state == PowerState::Running;
                contract_lines.push(Line::from(format!(
                    "Tilldelad: {} {}",
                    node.hostname,
                    if role_ok && ram_ok && storage_ok && running_ok {
                        "[OK]"
                    } else {
                        "[SAKNAS]"
                    }
                )));
                contract_lines.push(Line::from(format!(
                    "Roll {} | RAM {} | Lagring {} | Ström {}",
                    if role_ok { "[OK]" } else { "[SAKNAS]" },
                    if ram_ok { "[OK]" } else { "[SAKNAS]" },
                    if storage_ok { "[OK]" } else { "[SAKNAS]" },
                    if running_ok { "[OK]" } else { "[SAKNAS]" },
                )));
            } else {
                contract_lines.push(Line::from("Tilldelad server saknas"));
            }
        } else {
            contract_lines.push(Line::from("Ingen server tilldelad [SAKNAS]"));
        }
    } else {
        contract_lines.push(Line::from("Inga kontrakt"));
    }
    frame.render_widget(
        Paragraph::new(contract_lines)
            .block(Block::default().title(" KONTRAKT ").borders(Borders::ALL))
            .wrap(Wrap { trim: false }),
        left,
    );

    let mut server_lines = vec![Line::from("SERVERVAL")];
    for node in world.nodes.iter() {
        let marker = if world
            .contracts
            .get(ui.contract_idx)
            .and_then(|c| c.assigned_node)
            == Some(node.id)
        {
            "▶"
        } else {
            " "
        };
        server_lines.push(Line::from(format!(
            "{marker} {} | {} | {} | {:.0}% CPU",
            node.hostname, node.role, node.power_state, node.cpu_load
        )));
    }
    frame.render_widget(
        Paragraph::new(server_lines).block(
            Block::default()
                .title(" TILLDELNING ")
                .borders(Borders::ALL),
        ),
        right,
    );

    frame.render_widget(
        Paragraph::new(format!(
            "Saldo: {:.2} kr | Netto/tick: {:+.2} kr (intäkt {:.2}, elkostnad {:.2})\n{}",
            world.balance,
            world.last_revenue_per_tick - world.last_power_cost_per_tick,
            world.last_revenue_per_tick,
            world.last_power_cost_per_tick,
            ui.message,
        ))
        .block(
            Block::default()
                .title(" EKONOMI / STATUS ")
                .borders(Borders::ALL),
        ),
        footer,
    );
}
