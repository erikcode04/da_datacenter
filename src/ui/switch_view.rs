use crate::{
    app::{SwitchHitboxes, SwitchInspectUi, SwitchSide},
    sim::{CableType, LinkState, PortVlanMode, RackId, SwitchId, SwitchTier, WorldState},
};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};

fn vlan_label(mode: &Option<PortVlanMode>) -> String {
    match mode {
        Some(PortVlanMode::Access(vlan)) => format!("ACCESS: VLAN {vlan}"),
        Some(PortVlanMode::Trunk(vlans)) => {
            let list = vlans
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(", ");
            format!("TRUNK: [{list}]")
        }
        None => "INGET VLAN-LAGE".into(),
    }
}

fn cable_graphic(
    cable: Option<CableType>,
    state: &LinkState,
) -> (&'static str, Color, &'static str) {
    let cable_symbol = match cable {
        None => ("", Color::DarkGray, "TOM"),
        Some(CableType::Cat6A) => ("│", Color::Cyan, "Cat6A"),
        Some(CableType::DacTwinax) => ("│", Color::Rgb(220, 140, 70), "DAC"),
        Some(CableType::MmfOm4) => ("║", Color::Rgb(75, 220, 210), "OM4"),
        Some(CableType::SmfOs2) => ("║", Color::Yellow, "OS2"),
        Some(CableType::MpoTrunk) => ("║", Color::Magenta, "MPO"),
    };
    match state {
        LinkState::Up { .. } => cable_symbol,
        LinkState::DownDirtyFiber => ("┆", Color::Yellow, cable_symbol.2),
        LinkState::DownNoCable => ("", Color::DarkGray, "TOM"),
        _ => ("╳", Color::Red, cable_symbol.2),
    }
}

pub fn render(
    frame: &mut Frame,
    area: Rect,
    world: &WorldState,
    _rack_id: RackId,
    switch_id: SwitchId,
    ui: &mut SwitchInspectUi,
) {
    ui.hitboxes = SwitchHitboxes::default();
    let Some(sw) = world.switches.iter().find(|switch| switch.id == switch_id) else {
        frame.render_widget(Paragraph::new("Switchen finns inte. [Esc] Tillbaka"), area);
        return;
    };
    let tier = match sw.tier {
        SwitchTier::LeafToR => "LeafToR",
        SwitchTier::Spine => "Spine",
        SwitchTier::OobManagement => "OobManagement",
    };
    let mgmt = sw
        .mgmt_ip
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "-".into());
    let [header, body, status] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(12),
            Constraint::Length(3),
        ])
        .areas(area);
    let side_title = match ui.side {
        SwitchSide::Front => " FRAMSIDA ",
        SwitchSide::Rear => " BAKSIDA / PORTAR ",
    };
    let flip_label = match ui.side {
        SwitchSide::Front => "[Tab / klick] Baksida",
        SwitchSide::Rear => "[Tab / klick] Framsida",
    };
    frame.render_widget(
        Paragraph::new(Line::from(vec![Span::styled(
            format!(
                " SWITCH: {} [{}] • MGMT: {} • ASN: {} • {:.0}W ",
                sw.hostname,
                tier,
                mgmt,
                sw.bgp_asn
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "-".into()),
                sw.power_draw_watts,
            ),
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )]))
        .block(Block::default().title(side_title).borders(Borders::ALL)),
        header,
    );
    let width = (flip_label.chars().count() as u16).min(header.width.saturating_sub(2));
    if width > 0 {
        let flip = Rect::new(header.right() - width - 1, header.y, width, 1);
        frame.render_widget(
            Paragraph::new(flip_label).style(Style::default().fg(Color::Yellow)),
            flip,
        );
        ui.hitboxes.flip = Some(flip);
    }

    match ui.side {
        SwitchSide::Front => render_front(frame, body, world, sw, ui),
        SwitchSide::Rear => render_rear(frame, body, world, sw, ui),
    }
    let status_text = match ui.side {
        SwitchSide::Front => format!(
            "{}  [W/A/S/D] Välj VLAN  [Pilar] Välj port  [I] Lägg till VLAN  [Del] Ta bort VLAN",
            ui.message
        ),
        SwitchSide::Rear => format!(
            "{}  [←/→] Välj port  [Hovra] Visa kabelmål  [Enter] Portpanel  [X] Loss  [C] Rengör  [G] Transceiver  [L] Portlista",
            ui.message
        ),
    };
    let status_block = Block::default().title(" STATUS ").borders(Borders::ALL);
    let status_inner = status_block.inner(status);
    frame.render_widget(status_block, status);
    if ui.side == SwitchSide::Rear && status_inner.width >= 20 {
        let [text, button] =
            Layout::horizontal([Constraint::Min(0), Constraint::Length(17)]).areas(status_inner);
        frame.render_widget(Paragraph::new(status_text), text);
        frame.render_widget(
            Paragraph::new("[F] Snabbkabling").style(
                Style::default()
                    .fg(Color::Black)
                    .bg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            button,
        );
        ui.hitboxes.quick_cable = Some(button);
    } else {
        frame.render_widget(Paragraph::new(status_text), status_inner);
    }
}

fn render_front(
    frame: &mut Frame,
    area: Rect,
    _world: &WorldState,
    sw: &crate::sim::NetworkSwitch,
    ui: &mut SwitchInspectUi,
) {
    let [left, right] = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .areas(area);
    let vlan_block = Block::default()
        .title(" VLAN-GRUPPER ")
        .borders(Borders::ALL)
        .border_type(BorderType::Double);
    let vlan_inner = vlan_block.inner(left);
    frame.render_widget(vlan_block, left);
    ui.hitboxes.vlan_rows.clear();
    ui.selected_vlan_idx = ui.selected_vlan_idx.min(sw.vlans.len().saturating_sub(1));
    let vlan_visible = usize::from(vlan_inner.height.saturating_sub(3));
    let vlan_start = ui
        .selected_vlan_idx
        .saturating_sub(vlan_visible.saturating_sub(1));
    for (row, (index, vlan)) in sw
        .vlans
        .iter()
        .enumerate()
        .skip(vlan_start)
        .take(vlan_visible)
        .enumerate()
    {
        let y = vlan_inner.y + row as u16;
        let rect = Rect::new(vlan_inner.x, y, vlan_inner.width, 1);
        let selected = index == ui.selected_vlan_idx;
        frame.render_widget(
            Paragraph::new(format!("{} VLAN {vlan}", if selected { "▶" } else { " " })).style(
                Style::default()
                    .fg(if selected {
                        Color::Yellow
                    } else {
                        Color::White
                    })
                    .add_modifier(if selected {
                        Modifier::BOLD
                    } else {
                        Modifier::empty()
                    }),
            ),
            rect,
        );
        ui.hitboxes.vlan_rows.push((index, rect));
    }
    let add = Rect::new(
        vlan_inner.x,
        vlan_inner.bottom().saturating_sub(2),
        (vlan_inner.width / 2).max(1),
        1,
    );
    let remove = Rect::new(
        add.right(),
        add.y,
        vlan_inner.width.saturating_sub(add.width),
        1,
    );
    frame.render_widget(
        Paragraph::new("[+ Nytt VLAN]").style(
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        ),
        add,
    );
    frame.render_widget(
        Paragraph::new("[- Ta bort VLAN]")
            .style(Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)),
        remove,
    );
    ui.hitboxes.add_vlan = Some(add);
    ui.hitboxes.remove_vlan = Some(remove);
    if let Some(input) = &ui.vlan_input {
        let rect = Rect::new(
            vlan_inner.x,
            vlan_inner.bottom().saturating_sub(1),
            vlan_inner.width,
            1,
        );
        frame.render_widget(
            Paragraph::new(format!("Nytt VLAN-ID: {input}_")).style(
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            ),
            rect,
        );
    }

    let port_block = Block::default()
        .title(" PORT-TILL-VLAN TILLDELNING ")
        .borders(Borders::ALL)
        .border_type(BorderType::Double);
    let port_inner = port_block.inner(right);
    frame.render_widget(port_block, right);
    ui.hitboxes.port_rows.clear();
    ui.selected_port_idx = ui.selected_port_idx.min(sw.ports.len().saturating_sub(1));
    let port_visible = usize::from(port_inner.height);
    let port_start = ui
        .selected_port_idx
        .saturating_sub(port_visible.saturating_sub(1));
    for (row, (index, port)) in sw
        .ports
        .iter()
        .enumerate()
        .skip(port_start)
        .take(port_visible)
        .enumerate()
    {
        let y = port_inner.y + row as u16;
        let rect = Rect::new(port_inner.x, y, port_inner.width, 1);
        let selected = index == ui.selected_port_idx;
        let link = match &port.link_state {
            LinkState::Up { speed_gbps } => format!("UP {speed_gbps}G"),
            LinkState::DownNoCable => "DOWN".into(),
            LinkState::DownDirtyFiber => "SMUTSIG".into(),
            state => state.to_string(),
        };
        frame.render_widget(
            Paragraph::new(format!(
                "{} {:>4} {:<7} [{:<12}] {}",
                if selected { "▶" } else { " " },
                port.name,
                port.form_factor,
                link,
                vlan_label(&port.vlan_mode),
            ))
            .style(Style::default().fg(if selected {
                Color::Yellow
            } else {
                Color::White
            })),
            rect,
        );
        ui.hitboxes.port_rows.push((index, rect));
    }
}

fn render_rear(
    frame: &mut Frame,
    area: Rect,
    world: &WorldState,
    sw: &crate::sim::NetworkSwitch,
    ui: &mut SwitchInspectUi,
) {
    let [ports_area, inspection] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(area.height.saturating_sub(7).max(8)),
            Constraint::Length(7),
        ])
        .areas(area);
    let port_block = Block::default()
        .title(" PORTAR / KABLAR ")
        .borders(Borders::ALL)
        .border_type(BorderType::Double);
    let inner = port_block.inner(ports_area);
    frame.render_widget(port_block, ports_area);

    ui.hitboxes.rear_ports.clear();
    if sw.ports.is_empty() {
        return;
    }
    let count = sw.ports.len() as u16;
    let column_width = (inner.width / count).max(12);
    let visible = usize::from(inner.width / column_width).max(1);
    let start = ui.selected_port_idx.saturating_sub(visible - 1);
    for (column, (index, port)) in sw.ports.iter().enumerate().skip(start).enumerate() {
        let x = inner.x + column as u16 * column_width;
        if x >= inner.right() {
            break;
        }
        let rect = Rect::new(
            x,
            inner.y,
            column_width.min(inner.right().saturating_sub(x)),
            inner.height.min(6),
        );
        let selected = index == ui.selected_port_idx;
        let hovered = ui.hovered_port_idx == Some(index);
        let (symbol, cable_color, label) = cable_graphic(
            port.connected_cable.and_then(|id| {
                world
                    .cables
                    .iter()
                    .find(|c| c.id == id)
                    .map(|c| c.cable_type)
            }),
            &port.link_state,
        );
        let title = format!("{} {}", port.name, port.form_factor);
        let mut lines = vec![
            Line::from(title),
            Line::from(vec![Span::styled(
                "┌───────┐",
                Style::default().fg(if selected || hovered {
                    Color::Yellow
                } else {
                    Color::White
                }),
            )]),
            Line::from(vec![Span::styled(
                if matches!(port.link_state, LinkState::Up { .. }) {
                    "│ █████ │"
                } else {
                    "│       │"
                },
                Style::default().fg(cable_color),
            )]),
            Line::from(vec![
                Span::styled("└───", Style::default().fg(cable_color)),
                Span::styled(symbol, Style::default().fg(cable_color)),
                Span::raw("───┘"),
            ]),
            Line::from(vec![Span::styled(label, Style::default().fg(cable_color))]),
        ];
        let status = match &port.link_state {
            LinkState::Up { speed_gbps } => format!("UP {speed_gbps} Gb/s"),
            state => state.to_string(),
        };
        lines.push(Line::from(status));
        frame.render_widget(
            Paragraph::new(lines).block(
                Block::default()
                    .borders(if selected || hovered {
                        Borders::ALL
                    } else {
                        Borders::NONE
                    })
                    .border_style(Style::default().fg(Color::Yellow)),
            ),
            rect,
        );
        ui.hitboxes.rear_ports.push((index, rect));
    }

    let inspected_index = ui.hovered_port_idx.unwrap_or(ui.selected_port_idx);
    let inspected_port = sw.ports.get(inspected_index);
    let lines = if let Some(port) = inspected_port {
        let info = world.switch_port_connection_info(sw.id, port.id);
        let peer = info
            .as_ref()
            .and_then(|info| info.peer_name.clone())
            .unwrap_or_else(|| "Ingen kabel ansluten".into());
        let cable = info
            .as_ref()
            .and_then(|info| info.cable_type)
            .map(|kind| kind.to_string())
            .unwrap_or_else(|| "-".into());
        let length = info
            .as_ref()
            .and_then(|info| info.length_meters)
            .map(|value| format!("{value:.1} m"))
            .unwrap_or_else(|| "-".into());
        let contamination = info
            .as_ref()
            .and_then(|info| info.contamination)
            .map(|value| format!("{:.0}%", value * 100.0))
            .unwrap_or_else(|| "-".into());
        let neat = info
            .as_ref()
            .and_then(|info| info.is_neatly_routed)
            .map(|value| if value { "Ordnad" } else { "Oordnad" })
            .unwrap_or("-");
        let transceiver = info
            .as_ref()
            .and_then(|info| info.transceiver_model.clone())
            .unwrap_or_else(|| "-".into());
        let admin = if info.as_ref().is_some_and(|info| info.admin_up) {
            "UP"
        } else {
            "ADMIN DOWN"
        };
        let inspected_link = info
            .as_ref()
            .map(|info| info.link_state.to_string())
            .unwrap_or_else(|| port.link_state.to_string());
        let inspected_vlan = info
            .as_ref()
            .and_then(|info| info.vlan_mode.clone())
            .or_else(|| port.vlan_mode.clone());
        let port_details = format!(
            "{} {}",
            info.as_ref()
                .map(|info| info.port_name.as_str())
                .unwrap_or(port.name.as_str()),
            info.as_ref()
                .map(|info| format!("{}", info.form_factor))
                .unwrap_or_else(|| port.form_factor.to_string()),
        );
        vec![
            Line::from(format!(
                "KABELINSPEKTION (HOVER / VALD PORT: {})",
                port.name
            )),
            Line::from(format!("• Kopplad till : {peer}")),
            Line::from(format!(
                "• Kabel & Länk : {cable} ({length}) • Status: {inspected_link} • Smuts: {contamination} • Dragning: {neat}"
            )),
            Line::from(format!("• VLAN-läge    : {}", vlan_label(&inspected_vlan))),
            Line::from(format!(
                "• Port/Admin   : {port_details} • Admin: {admin} • Transceiver: {transceiver}"
            )),
        ]
    } else {
        vec![Line::from("KABELINSPEKTION"), Line::from("Ingen port vald")]
    };
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::default()
                .title(" KABELINSPEKTION ")
                .borders(Borders::ALL),
        ),
        inspection,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};

    fn screen(terminal: &Terminal<TestBackend>) -> String {
        let buffer = terminal.backend().buffer();
        (0..buffer.area.height)
            .map(|y| {
                (0..buffer.area.width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn switch_front_and_rear_render() {
        let world = WorldState::demo();
        let mut ui = SwitchInspectUi::default();
        let mut terminal = Terminal::new(TestBackend::new(120, 30)).unwrap();
        terminal
            .draw(|frame| render(frame, frame.area(), &world, RackId(0), SwitchId(0), &mut ui))
            .unwrap();
        assert!(screen(&terminal).contains("VLAN-GRUPPER"));
        assert!(screen(&terminal).contains("PORT-TILL-VLAN"));
        ui.side = SwitchSide::Rear;
        terminal
            .draw(|frame| render(frame, frame.area(), &world, RackId(0), SwitchId(0), &mut ui))
            .unwrap();
        assert!(screen(&terminal).contains("PORTAR / KABLAR"));
        assert!(screen(&terminal).contains("KABELINSPEKTION"));
    }

    #[test]
    fn switch_front_keeps_both_selected_rows_visible() {
        let mut world = WorldState::demo();
        let switch = world
            .switches
            .iter_mut()
            .find(|sw| sw.id == SwitchId(0))
            .unwrap();
        switch.vlans = (1..=30).collect();
        let mut ui = SwitchInspectUi {
            selected_vlan_idx: 29,
            selected_port_idx: switch.ports.len() - 1,
            ..SwitchInspectUi::default()
        };
        let mut terminal = Terminal::new(TestBackend::new(120, 20)).unwrap();
        terminal
            .draw(|frame| render(frame, frame.area(), &world, RackId(0), SwitchId(0), &mut ui))
            .unwrap();
        assert!(ui.hitboxes.vlan_rows.iter().any(|(index, _)| *index == 29));
        assert!(
            ui.hitboxes
                .port_rows
                .iter()
                .any(|(index, _)| *index == ui.selected_port_idx)
        );
        assert!(screen(&terminal).contains("▶ VLAN 30"));
        assert!(screen(&terminal).contains("[W/A/S/D]"));
    }
}
