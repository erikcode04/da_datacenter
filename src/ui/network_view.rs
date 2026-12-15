use crate::{app::NetworkUi, sim::WorldState};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
};

pub fn render(frame: &mut Frame, area: Rect, world: &WorldState, ui: &NetworkUi) {
    let [list_area, detail_area, help_area] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(3),
            Constraint::Length(10),
            Constraint::Length(5),
        ])
        .areas(area);
    let ports: Vec<_> = world.ports().collect();
    let height = list_area.height.saturating_sub(2) as usize;
    let start = ui.selected.saturating_add(1).saturating_sub(height);
    let items = ports
        .iter()
        .enumerate()
        .skip(start)
        .take(height)
        .map(|(index, port)| {
            let host = match port.id.owner {
                crate::sim::DeviceId::Server(id) => world
                    .nodes
                    .iter()
                    .find(|node| node.id == id)
                    .map(|node| node.hostname.as_str()),
                crate::sim::DeviceId::Switch(id) => world
                    .switches
                    .iter()
                    .find(|switch| switch.id == id)
                    .map(|switch| switch.hostname.as_str()),
                crate::sim::DeviceId::Customer(_) => Some("KUND-DEMARC"),
            }
            .unwrap_or("OKÄND");
            let text = format!(
                "{} {:<10} {:<6} {:<7} {}",
                if ui.source == Some(port.id) {
                    "*"
                } else if ui.ping_source == Some(port.id) {
                    "P"
                } else {
                    " "
                },
                host,
                port.name,
                port.form_factor,
                port.link_state
            );
            let item = ListItem::new(text);
            if index == ui.selected {
                item.style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                item
            }
        })
        .collect::<Vec<_>>();
    frame.render_widget(
        List::new(items).block(
            Block::default()
                .title(" PORTAR — * vald kabelände ")
                .borders(Borders::ALL),
        ),
        list_area,
    );
    let details = if let Some(port) = ports.get(ui.selected) {
        let optic = port
            .transceiver
            .as_ref()
            .map(|optic| {
                format!(
                    "{} {:?} {} nm {} Gb/s",
                    optic.model, optic.media_support, optic.wavelength_nm, optic.speed_gbps
                )
            })
            .unwrap_or_else(|| "ingen".into());
        let cable = port
            .connected_cable
            .and_then(|id| world.cables.iter().find(|cable| cable.id == id))
            .map(|cable| {
                format!(
                    "{} {:.2} m, smuts {:.0}%, {}",
                    cable.cable_type,
                    cable.length_meters,
                    cable.contamination * 100.0,
                    if cable.is_neatly_routed {
                        "ordnad"
                    } else {
                        "oordnad"
                    }
                )
            })
            .unwrap_or_else(|| "ingen".into());
        let ip = port
            .ip_config
            .as_ref()
            .map(|ip| {
                format!(
                    "{}/{} VLAN {} GW {}",
                    ip.address,
                    ip.cidr,
                    ip.vlan.map(|v| v.to_string()).unwrap_or_else(|| "-".into()),
                    ip.gateway.as_deref().unwrap_or("-")
                )
            })
            .or_else(|| {
                if let crate::sim::DeviceId::Switch(id) = port.id.owner {
                    world
                        .switches
                        .iter()
                        .find(|switch| switch.id == id)
                        .and_then(|switch| switch.mgmt_ip)
                        .map(|ip| format!("{ip}/24 (management)"))
                } else {
                    None
                }
            })
            .unwrap_or_else(|| "ej konfigurerad".into());
        vec![
            Line::from(format!("Transceiver: {optic}")),
            Line::from(format!("Kabel: {cable}")),
            Line::from(format!("Länk: {}", port.link_state)),
            Line::from(format!("IP: {ip}")),
            Line::from(format!(
                "Mätare: {} | rengörare: {}",
                if world.player_gear.optical_power_meter {
                    match world.measure_optical_power(port.id) {
                        Ok((rx, loss)) => format!("{rx:.2} dBm, dämpning {loss:.2} dB"),
                        Err(error) => error.to_string(),
                    }
                } else {
                    "saknas".into()
                },
                world.player_gear.one_click_cleaners
            )),
            Line::from(format!(
                "Admin: {}",
                if port.admin_up { "UP" } else { "DOWN" }
            )),
            Line::from(ui.message.clone()),
            Line::from(
                ui.ip_input
                    .as_ref()
                    .map(|input| format!("> {input}_"))
                    .unwrap_or_default(),
            ),
        ]
    } else {
        vec![
            Line::from("Inga portar finns."),
            Line::from(ui.message.clone()),
        ]
    };
    frame.render_widget(
        Paragraph::new(details)
            .wrap(Wrap { trim: false })
            .block(Block::default().title(" DETALJER ").borders(Borders::ALL)),
        detail_area,
    );
    let help = vec![
        Line::from(format!(
            "[Enter] Välj två portar  [T] Kabel: {}  [R] Dragning: {}",
            ui.cable_type,
            if ui.neat { "ordnad" } else { "oordnad" }
        )),
        Line::from("[X] Koppla loss [C] Rengör [G] Byt optik [V] Dra om [A] Admin [Z] Avbryt"),
        Line::from("[I] IP/CIDR,VLAN[,GATEWAY] [P] Ping [Esc] Tillbaka [F5/F9] Spara/ladda"),
    ];
    frame.render_widget(
        Paragraph::new(help).block(Block::default().borders(Borders::ALL)),
        help_area,
    );
}
