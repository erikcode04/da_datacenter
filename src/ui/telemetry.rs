use crate::sim::{RackId, WorldState};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    text::Line,
    widgets::{Block, Borders, List, ListItem, Paragraph},
};

pub fn render(frame: &mut Frame, area: Rect, world: &WorldState, rack_id: RackId, selected: usize) {
    let [metrics, network, events] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(9),
            Constraint::Length(5),
            Constraint::Min(5),
        ])
        .areas(area);
    let nodes = world.rack_nodes(rack_id);
    let node = nodes.get(selected);
    let block = Block::default()
        .title(
            node.map(|node| format!(" TELEMETRI: {} [{}] ", node.hostname, node.power_state))
                .unwrap_or_else(|| " TELEMETRI: INGEN NOD ".to_string()),
        )
        .borders(Borders::ALL);
    let lines = if let Some(node) = node {
        let rack = world.racks.iter().find(|rack| rack.id == rack_id);
        let a = rack.is_some_and(|rack| rack.pdu_a.active)
            && node.psu_a.connected
            && node.psu_a.healthy;
        let b = rack.is_some_and(|rack| rack.pdu_b.active)
            && node.psu_b.connected
            && node.psu_b.healthy;
        vec![
            Line::from(format!(
                "CPU: {:.1}% {}",
                node.cpu_load,
                if node.throttled { "[THROTTLED]" } else { "" }
            )),
            Line::from(format!("CPU TEMP: {:.1}°C", node.cpu_temp_c)),
            Line::from(format!("EFFEKT: {:.1} W", node.power_w)),
            Line::from(format!(
                "PSU A: {}  PSU B: {}",
                if a { "OK" } else { "OFF" },
                if b { "OK" } else { "OFF" }
            )),
            Line::from(format!("BMC: {} ({})", node.bmc.ip, node.bmc.oob_port.name)),
        ]
    } else {
        vec![Line::from("Inga servrar i detta rack.")]
    };
    frame.render_widget(Paragraph::new(lines).block(block), metrics);
    let traffic = node
        .map(|node| {
            std::iter::once(&node.bmc.oob_port)
                .chain(node.nics.iter())
                .map(|port| {
                    Line::from(format!(
                        "{} {}: {}",
                        port.name, port.form_factor, port.link_state
                    ))
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_else(|| vec![Line::from("Ingen nod")]);
    frame.render_widget(
        Paragraph::new(traffic).block(Block::default().title(" NÄTVERK ").borders(Borders::ALL)),
        network,
    );
    let items = node
        .map(|node| {
            node.bmc
                .sel
                .iter()
                .rev()
                .map(|event| ListItem::new(format!("[{}] {}", event.tick, event.message)))
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();
    frame.render_widget(
        List::new(items).block(Block::default().title(" BMC / SEL ").borders(Borders::ALL)),
        events,
    );
}
