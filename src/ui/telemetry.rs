use crate::sim::{RackId, WorldState};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout},
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Gauge, List, ListItem, Paragraph},
};

pub fn render(
    frame: &mut Frame,
    area: ratatui::layout::Rect,
    world: &WorldState,
    rack_id: RackId,
    selected: usize,
) {
    let [metrics, network, events] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(8),
            Constraint::Length(7),
            Constraint::Min(5),
        ])
        .areas(area);

    let node = world
        .nodes
        .iter()
        .filter(|node| node.rack_id == rack_id)
        .nth(selected);
    let block = Block::default()
        .title(
            node.map(|node| {
                format!(
                    " TELEMETRI: {} [{}] {} ",
                    node.name,
                    node.role,
                    if node.powered_on { "ON" } else { "OFF" }
                )
            })
            .unwrap_or_else(|| " TELEMETRI: INGEN NOD ".to_string()),
        )
        .borders(Borders::ALL);
    let inner = block.inner(metrics);
    frame.render_widget(block, metrics);
    if let Some(node) = node {
        let metrics_layout = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(2),
                Constraint::Length(2),
                Constraint::Length(2),
            ])
            .split(inner);
        for (target, (label, value)) in metrics_layout.iter().zip([
            (
                "CPU LOAD",
                if node.powered_on { node.cpu_percent } else { 0 },
            ),
            (
                "MEM USED",
                if node.powered_on {
                    node.memory_percent
                } else {
                    0
                },
            ),
            ("CHASSIS TEMP (°C)", node.temperature_celsius),
        ]) {
            frame.render_widget(
                Gauge::default()
                    .block(Block::default().title(label))
                    .gauge_style(Style::default().fg(Color::Green))
                    .percent(u16::from(value.min(100))),
                *target,
            );
        }
    } else {
        frame.render_widget(Paragraph::new("Inga servrar i detta rack."), inner);
    }

    let traffic = node
        .filter(|node| node.powered_on)
        .and_then(|node| {
            node.ports.first().map(|port| match port.state {
                crate::sim::PortState::LinkUp { rx_bps, .. } => {
                    format!("RX: {} Mbps", rx_bps / 1_000_000)
                }
                crate::sim::PortState::Down => "LINK DOWN".to_string(),
            })
        })
        .unwrap_or_else(|| "NO ACTIVE PORTS".to_string());
    frame.render_widget(
        Paragraph::new(vec![
            Line::from(
                if node.is_some_and(|node| node.powered_on && !node.ports.is_empty()) {
                    "EXEMPELGRAF: ▂▃▄▆▅▇▆▇█▇██▆▅▄▅▆▇▇█"
                } else {
                    "Ingen trafik"
                },
            ),
            Line::from(traffic),
        ])
        .block(
            Block::default()
                .title(" NÄTVERKSTRAFIK ")
                .borders(Borders::ALL),
        ),
        network,
    );

    let items = world
        .event_log
        .iter()
        .map(|event| ListItem::new(event.as_str()))
        .collect::<Vec<_>>();
    frame.render_widget(
        List::new(items).block(
            Block::default()
                .title(" KERNEL & IPMI EVENT LOG ")
                .borders(Borders::ALL),
        ),
        events,
    );
}
