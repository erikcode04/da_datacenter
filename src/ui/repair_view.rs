use crate::sim::{RackId, RepairAction, SparePart, WorldState};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
};

pub fn render(
    frame: &mut Frame,
    area: Rect,
    world: &WorldState,
    rack_id: RackId,
    selected_node: usize,
    selected: usize,
    message: &str,
) {
    let [header, list, status, footer] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(5),
            Constraint::Min(3),
            Constraint::Length(3),
            Constraint::Length(2),
        ])
        .areas(area);
    let gear = &world.player_gear;
    let nodes = world.rack_nodes(rack_id);
    let node = nodes.get(selected_node);
    let channels = world.ram_channels(rack_id, selected_node);
    let count = |predicate: fn(&SparePart) -> bool| gear.count(predicate);
    let header_lines = vec![
        Line::from(format!(
            "{} | ESD: {} | fiberrengörare: {} | mätare: {}",
            node.map(|node| node.hostname.as_str())
                .unwrap_or("Ingen server"),
            if gear.esd_wrist_strap_equipped {
                "PÅ"
            } else {
                "AV"
            },
            gear.one_click_cleaners,
            if gear.optical_power_meter {
                "ja"
            } else {
                "nej"
            }
        )),
        Line::from(format!(
            "Reservdelar: RAM {} | disk {} | fläkt {} | panel {} | optik {} | kabel {}",
            count(|p| matches!(p, SparePart::Ram(_))),
            count(|p| matches!(p, SparePart::Drive(_))),
            count(|p| matches!(p, SparePart::Fan(_))),
            count(|p| matches!(p, SparePart::BlankingPanel)),
            count(|p| matches!(p, SparePart::Transceiver(_))),
            count(|p| matches!(p, SparePart::Cable { .. }))
        )),
        Line::from(
            channels
                .map(|(a, b)| {
                    format!(
                        "RAM-kanaler A/B: {a}/{b} GB — {}",
                        if a == b { "balanserade" } else { "OBALANS" }
                    )
                })
                .unwrap_or_else(|| "Ingen RAM-information".into()),
        ),
    ];
    frame.render_widget(
        Paragraph::new(header_lines).block(
            Block::default()
                .title(" TEKNIKERVÄSKA ")
                .borders(Borders::ALL),
        ),
        header,
    );
    let options = world.repair_options(rack_id, selected_node);
    let height = list.height.saturating_sub(2) as usize;
    let start = selected.saturating_add(1).saturating_sub(height);
    let items = options
        .iter()
        .enumerate()
        .skip(start)
        .take(height)
        .map(|(index, action)| {
            let text = match action {
                RepairAction::Ram(i) => format!(
                    "RAM DIMM {}: {}",
                    i + 1,
                    node.and_then(|n| n.dimm_slots.get(*i))
                        .and_then(|d| d.as_ref())
                        .map(|d| format!("{} GB", d.capacity_gb))
                        .unwrap_or_else(|| "tom".into())
                ),
                RepairAction::Drive(i) => format!(
                    "Diskfack {}: {}",
                    i + 1,
                    node.and_then(|n| n.storage_bays.get(*i))
                        .and_then(|d| d.as_ref())
                        .map(|d| format!("{} GB / {}%", d.capacity_gb, d.health_percent))
                        .unwrap_or_else(|| "tomt".into())
                ),
                RepairAction::Fan(i) => format!(
                    "Fläkt {}: {}",
                    i + 1,
                    node.and_then(|n| n.fans.get(*i))
                        .map(|fan| format!("{:.0}% / {} RPM", fan.health * 100.0, fan.rpm))
                        .unwrap_or_else(|| "saknas".into())
                ),
                RepairAction::BlankingPanel(i) => {
                    format!(
                        "U{:02}: tom — [Enter] blankningspanel, [M] montera vald enhet",
                        i + 1
                    )
                }
                RepairAction::Device(i) => {
                    let name = match world
                        .racks
                        .iter()
                        .find(|rack| rack.id == rack_id)
                        .and_then(|rack| rack.slots.get(*i))
                    {
                        Some(crate::sim::RackSlot::Occupied {
                            device_id: crate::sim::DeviceId::Server(id),
                            ..
                        }) => world
                            .nodes
                            .iter()
                            .find(|node| node.id == *id)
                            .map(|node| format!("{} [{}U]", node.hostname, node.u_height)),
                        Some(crate::sim::RackSlot::Occupied {
                            device_id: crate::sim::DeviceId::Switch(id),
                            ..
                        }) => world
                            .switches
                            .iter()
                            .find(|switch| switch.id == *id)
                            .map(|switch| format!("{} [1U]", switch.hostname)),
                        _ => None,
                    };
                    format!(
                        "U{:02}: {} — [U] ta ut",
                        i + 1,
                        name.unwrap_or_else(|| "okänd enhet".into())
                    )
                }
            };
            let item = ListItem::new(text);
            if index == selected {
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
                .title(" VÄLJ KOMPONENT / TOM U-PLATS ")
                .borders(Borders::ALL),
        ),
        list,
    );
    frame.render_widget(
        Paragraph::new(message)
            .wrap(Wrap { trim: false })
            .block(Block::default().title(" STATUS ").borders(Borders::ALL)),
        status,
    );
    frame.render_widget(Paragraph::new("[↑/↓] Välj [Enter] Byt/installera [M] Montera [U] Ta ut [I] Inventarie [W] ESD\n[Esc] Tillbaka  [F5] Spara  [F9] Ladda  [Q] Avsluta"), footer);
}
