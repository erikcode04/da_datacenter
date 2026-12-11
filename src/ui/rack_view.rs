use crate::sim::{DeviceId, RackId, RackSlot, WorldState};
use ratatui::{
    Frame,
    layout::Rect,
    style::{Color, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph},
};

pub fn render(
    frame: &mut Frame,
    area: Rect,
    world: &WorldState,
    rack_id: RackId,
    selected: usize,
    scroll_override: &mut Option<usize>,
) {
    let Some(rack) = world.racks.iter().find(|rack| rack.id == rack_id) else {
        frame.render_widget(Paragraph::new("Racket finns inte."), area);
        return;
    };
    let nodes = world.rack_nodes(rack_id);
    let selected_id = nodes.get(selected).map(|node| node.id);
    let lines: Vec<_> = rack
        .slots
        .iter()
        .enumerate()
        .rev()
        .map(|(index, slot)| {
            let unit = index + 1;
            match slot {
                RackSlot::Empty => Line::from(format!("  U{unit:02}  ─")),
                RackSlot::BlankingPanel => Line::from(format!("  U{unit:02}  [BLANKING PANEL]")),
                RackSlot::Occupied {
                    device_id: DeviceId::Server(id),
                    is_bottom_u,
                } => {
                    if let Some(node) = world.nodes.iter().find(|node| node.id == *id) {
                        let marker = if Some(*id) == selected_id { "▶" } else { " " };
                        let part = if *is_bottom_u { "botten" } else { "      " };
                        Line::from(format!(
                            "{marker} U{unit:02}  {} [{}] {}U {} {part}",
                            node.hostname, node.role, node.u_height, node.power_state
                        ))
                    } else {
                        Line::from(format!("! U{unit:02}  Okänd enhet {id:?}"))
                    }
                }
                RackSlot::Occupied {
                    device_id: DeviceId::Switch(id),
                    ..
                } => {
                    if let Some(switch) = world.switches.iter().find(|switch| switch.id == *id) {
                        let active = switch
                            .ports
                            .iter()
                            .filter(|port| {
                                matches!(port.link_state, crate::sim::LinkState::Up { .. })
                            })
                            .count();
                        Line::from(format!(
                            "  U{unit:02}  [{}] {active}/{} UP",
                            switch.hostname,
                            switch.ports.len()
                        ))
                    } else {
                        Line::from(format!("! U{unit:02}  Okänd switch {id:?}"))
                    }
                }
            }
        })
        .collect();
    let visible_height = usize::from(area.height.saturating_sub(2));
    let auto_scroll = selected_id.and_then(|id| rack.slots.iter().rposition(|slot| {
        matches!(slot, RackSlot::Occupied { device_id: DeviceId::Server(other), .. } if *other == id)
    })).map(|top| rack.slots.len().saturating_sub(top + 1).saturating_sub(visible_height / 2))
      .unwrap_or(0);
    let max_scroll = rack.slots.len().saturating_sub(visible_height);
    let scroll = scroll_override.unwrap_or(auto_scroll).min(max_scroll);
    if scroll_override.is_some() {
        *scroll_override = Some(scroll);
    }
    let block = Block::default()
        .title(format!(" {} / {}U ", rack.label, rack.total_u))
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Cyan));
    frame.render_widget(
        Paragraph::new(lines)
            .block(block)
            .scroll((scroll.min(u16::MAX as usize) as u16, 0)),
        area,
    );
}
