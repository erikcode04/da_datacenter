use crate::sim::{RackId, WorldState};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph},
};

pub fn render(frame: &mut Frame, area: Rect, world: &WorldState, rack_id: RackId, selected: usize) {
    let Some(rack) = world.racks.iter().find(|rack| rack.id == rack_id) else {
        frame.render_widget(Paragraph::new("Racket finns inte."), area);
        return;
    };
    let nodes: Vec<_> = world
        .nodes
        .iter()
        .filter(|node| node.rack_id == rack_id)
        .collect();
    let lines: Vec<_> = (1..=rack.total_units)
        .rev()
        .map(|unit| {
            let entry = nodes.iter().enumerate().find(|(_, node)| {
                unit >= node.unit_start
                    && u16::from(unit) < u16::from(node.unit_start) + u16::from(node.unit_height)
            });
            match entry {
                Some((index, node)) => {
                    let marker = if index == selected { "▶" } else { " " };
                    let power = if node.powered_on { "ON" } else { "OFF" };
                    Line::from(format!(
                        "{marker} U{unit:02}  {} [{}] {power}",
                        node.name, node.role
                    ))
                }
                None => Line::from(format!("  U{unit:02}  ─")),
            }
        })
        .collect();
    let visible_height = usize::from(area.height.saturating_sub(2));
    let scroll = nodes
        .get(selected)
        .map(|node| {
            let top_unit =
                u16::from(node.unit_start) + u16::from(node.unit_height.saturating_sub(1));
            let row = usize::from(u16::from(rack.total_units).saturating_sub(top_unit));
            row.saturating_sub(visible_height / 2)
        })
        .unwrap_or(0);
    let block = Block::default()
        .title(format!(" {} / {}U ", rack.name, rack.total_units))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .scroll((scroll.min(u16::MAX as usize) as u16, 0)),
        area,
    );
}
