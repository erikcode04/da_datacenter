use crate::{
    app::{AppState, RackZoomLevel, resolve_u_slot},
    sim::{
        DeviceId, InventoryItemKind, LinkState, NetworkSwitch, PowerState, RackId, RackSlot,
        ServerNode, WARNING_TEMP_C, WorldState,
    },
    ui::item_sprites::{empty_slot_sprite, render_sprite_lines, sprite_for_item},
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph, Wrap},
};

const GREEN: Color = Color::Rgb(80, 235, 120);
const YELLOW: Color = Color::Rgb(245, 210, 48);
const RED: Color = Color::Rgb(225, 65, 65);
const DIM: Color = Color::Rgb(88, 96, 112);
const CYAN: Color = Color::Rgb(56, 215, 225);
const SELECTED_BG: Color = Color::Rgb(38, 50, 78);

type Row = (Vec<Span<'static>>, usize, String);

fn fit(spans: Vec<Span<'static>>, width: usize) -> Vec<Span<'static>> {
    let mut out = Vec::new();
    let mut used = 0;
    for span in spans {
        if used >= width {
            break;
        }
        let count = span.content.chars().count();
        if used + count <= width {
            used += count;
            out.push(span);
        } else {
            let text: String = span.content.chars().take(width - used).collect();
            used = width;
            out.push(Span::styled(text, span.style));
        }
    }
    if used < width {
        out.push(Span::raw(" ".repeat(width - used)));
    }
    out
}

fn fill_label(ch: char, label: &str, width: usize) -> String {
    let label = format!(" {label} ");
    let len = label.chars().count();
    if width <= len {
        return label.chars().take(width).collect();
    }
    let left = (width - len) / 2;
    let right = width - len - left;
    format!(
        "{}{label}{}",
        ch.to_string().repeat(left),
        ch.to_string().repeat(right)
    )
}

fn power_color(state: PowerState) -> Color {
    match state {
        PowerState::Running => GREEN,
        PowerState::BootingPost(_) => YELLOW,
        PowerState::Off => DIM,
        PowerState::ThermalShutdown | PowerState::Fault => RED,
    }
}

fn led(on: bool, color: Color) -> Span<'static> {
    Span::styled(
        if on { "● " } else { "○ " },
        Style::default().fg(if on { color } else { DIM }),
    )
}

fn server_content(node: &ServerNode, width: usize, zoom: RackZoomLevel) -> Vec<Span<'static>> {
    let state_color = power_color(node.power_state);
    let mut spans = vec![Span::styled(
        format!("[{}] ", node.hostname),
        Style::default().fg(CYAN).add_modifier(Modifier::BOLD),
    )];
    if zoom == RackZoomLevel::Overview {
        spans.push(Span::styled(
            node.power_state.to_string(),
            Style::default().fg(state_color),
        ));
        return fit(spans, width);
    }
    let net_up = std::iter::once(&node.bmc.oob_port)
        .chain(node.nics.iter())
        .any(|port| matches!(port.link_state, LinkState::Up { .. }));
    let temp_color = if node.cpu_temp_c >= WARNING_TEMP_C {
        RED
    } else if node.cpu_temp_c >= WARNING_TEMP_C - 10.0 {
        YELLOW
    } else {
        GREEN
    };
    let psu = u8::from(node.psu_a.connected && node.psu_a.healthy)
        + u8::from(node.psu_b.connected && node.psu_b.healthy);
    spans.push(led(node.power_state.is_powered(), state_color));
    spans.push(led(net_up, GREEN));
    spans.push(led(node.power_state.is_powered(), temp_color));
    spans.push(led(psu > 0, if psu == 2 { GREEN } else { YELLOW }));
    spans.push(Span::raw(" "));
    for bay in &node.storage_bays {
        spans.push(match bay {
            Some(drive) => Span::styled(
                "[▓▓]",
                Style::default().fg(if drive.health_percent >= 80 {
                    GREEN
                } else if drive.health_percent >= 50 {
                    YELLOW
                } else {
                    RED
                }),
            ),
            None => Span::styled("[░░]", Style::default().fg(DIM)),
        });
    }
    spans.push(Span::styled(
        format!("  {}", node.power_state),
        Style::default().fg(state_color),
    ));
    if zoom == RackZoomLevel::Detailed {
        let fans = node.fans.iter().filter(|fan| fan.health > 0.2).count();
        spans.push(Span::styled(
            format!(
                "  {:.0}°C CPU {:.0}% FAN {}/{} PSU {}/2",
                node.cpu_temp_c,
                node.cpu_load,
                fans,
                node.fans.len(),
                psu
            ),
            Style::default().fg(DIM),
        ));
    }
    fit(spans, width)
}

fn switch_content(switch: &NetworkSwitch, width: usize, zoom: RackZoomLevel) -> Vec<Span<'static>> {
    let up = switch
        .ports
        .iter()
        .filter(|port| matches!(port.link_state, LinkState::Up { .. }))
        .count();
    let name = format!("[{}] ", switch.hostname);
    let tail = format!(" {up}/{}P", switch.ports.len());
    let mut spans = vec![Span::styled(
        name.clone(),
        Style::default().fg(CYAN).add_modifier(Modifier::BOLD),
    )];
    if zoom != RackZoomLevel::Overview {
        let available = width.saturating_sub(name.chars().count() + tail.chars().count());
        let mut used = 0;
        for (index, port) in switch.ports.iter().enumerate() {
            let group = index > 0 && index % 4 == 0;
            let cost = 1 + usize::from(group);
            if used + cost > available {
                break;
            }
            if group {
                spans.push(Span::raw(" "));
            }
            spans.push(Span::styled(
                "▪",
                Style::default().fg(match port.link_state {
                    LinkState::Up { .. } => GREEN,
                    LinkState::DownNoCable | LinkState::DownAdmin => DIM,
                    _ => RED,
                }),
            ));
            used += cost;
        }
    }
    spans.push(Span::styled(tail, Style::default().fg(GREEN)));
    fit(spans, width)
}

fn border_row(title: &str, width: usize, top: bool) -> Vec<Span<'static>> {
    let (left, right) = if top { ('┌', '┐') } else { ('└', '┘') };
    let inner = width.saturating_sub(2);
    let body = if top && !title.is_empty() {
        let text = format!("─ {title} ");
        let len = text.chars().count();
        if len >= inner {
            text.chars().take(inner).collect()
        } else {
            format!("{text}{}", "─".repeat(inner - len))
        }
    } else {
        "─".repeat(inner)
    };
    fit(
        vec![Span::styled(
            format!("{left}{body}{right}"),
            Style::default().fg(DIM),
        )],
        width,
    )
}

fn build_rows(
    world: &WorldState,
    rack_id: RackId,
    zoom: RackZoomLevel,
    content_width: usize,
) -> Vec<Row> {
    let Some(rack) = world.racks.iter().find(|rack| rack.id == rack_id) else {
        return Vec::new();
    };
    let hot = rack.intake_temp_c > world.thermal.cold_aisle_temp_c + 3.0;
    let mut rows = Vec::new();
    let mut index = rack.slots.len();
    while index > 0 {
        index -= 1;
        let (low, high) = rack.device_bounds(index).unwrap_or((index, index));
        let (title, first): (String, Vec<Span<'static>>) = match &rack.slots[index] {
            RackSlot::Empty => (
                String::new(),
                vec![Span::styled(
                    fill_label('░', "TOM U-PLATS", content_width),
                    Style::default().fg(if hot { Color::Rgb(200, 110, 60) } else { DIM }),
                )],
            ),
            RackSlot::BlankingPanel => (
                String::new(),
                vec![Span::styled(
                    fill_label('▓', "BLANKNINGSPANEL", content_width),
                    Style::default().fg(Color::Rgb(110, 118, 132)),
                )],
            ),
            RackSlot::Occupied {
                device_id: DeviceId::Server(id),
                ..
            } => match world.nodes.iter().find(|node| node.id == *id) {
                Some(node) => (
                    format!("{} ({}U)", node.hostname, node.u_height),
                    server_content(node, content_width, zoom),
                ),
                None => (String::new(), vec![Span::raw("Okänd enhet")]),
            },
            RackSlot::Occupied {
                device_id: DeviceId::Switch(id),
                ..
            } => match world.switches.iter().find(|switch| switch.id == *id) {
                Some(switch) => (
                    format!("{} (1U)", switch.hostname),
                    switch_content(switch, content_width, zoom),
                ),
                None => (String::new(), vec![Span::raw("Okänd switch")]),
            },
            RackSlot::Occupied {
                device_id: DeviceId::Customer(_),
                ..
            } => (String::new(), vec![Span::raw("Kunddemarc")]),
        };
        let detailed = zoom == RackZoomLevel::Detailed;
        if detailed {
            rows.push((border_row(&title, content_width, true), low, String::new()));
        }
        for row in 0..=(high - low) {
            let unit = high - row + 1;
            let spans = if row == 0 {
                first.clone()
            } else {
                fit(
                    vec![Span::styled("  ┆", Style::default().fg(DIM))],
                    content_width,
                )
            };
            rows.push((spans, low, format!("U{unit:02}")));
        }
        if detailed {
            rows.push((border_row("", content_width, false), low, String::new()));
        }
        index = low;
    }
    rows
}

pub fn render(
    frame: &mut Frame,
    area: Rect,
    world: &WorldState,
    rack_id: RackId,
    node_index: usize,
    app: &mut AppState,
) {
    app.rack_slot_hitboxes.clear();
    let Some(rack) = world.racks.iter().find(|rack| rack.id == rack_id) else {
        frame.render_widget(Paragraph::new("Racket finns inte."), area);
        return;
    };
    let selected = resolve_u_slot(world, rack_id, node_index, app.selected_u_slot);
    let block = Block::default()
        .title(format!(
            " {} U-PLATSER (U01–U{:02}) ",
            rack.label, rack.total_u
        ))
        .borders(Borders::ALL)
        .border_type(BorderType::Double)
        .border_style(Style::default().fg(Color::Cyan));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.width < 10 || inner.height == 0 {
        return;
    }
    let content_width = usize::from(inner.width).saturating_sub(7);
    let rows = build_rows(world, rack_id, app.rack_zoom, content_width);
    let visible = usize::from(inner.height);
    let first_selected = rows.iter().position(|row| row.1 == selected).unwrap_or(0);
    let last_selected = rows
        .iter()
        .rposition(|row| row.1 == selected)
        .unwrap_or(first_selected);
    let max_offset = rows.len().saturating_sub(visible);
    let mut offset = app
        .rack_scroll
        .unwrap_or_else(|| first_selected.saturating_sub(visible / 2));
    if first_selected < offset {
        offset = first_selected;
    } else if last_selected >= offset + visible {
        offset = (last_selected + 1)
            .saturating_sub(visible)
            .min(first_selected);
    }
    offset = offset.min(max_offset);
    app.rack_scroll = Some(offset);
    for (line_index, (spans, slot, label)) in rows.iter().skip(offset).take(visible).enumerate() {
        let is_selected = *slot == selected;
        let mut line = vec![
            Span::styled(
                if is_selected && !label.is_empty() {
                    "▶"
                } else {
                    " "
                },
                Style::default().fg(YELLOW),
            ),
            Span::styled(format!("{label:<4}"), Style::default().fg(Color::Gray)),
            Span::styled("│ ", Style::default().fg(DIM)),
        ];
        line.extend(spans.iter().cloned());
        let mut paragraph = Paragraph::new(Line::from(line));
        if is_selected {
            paragraph = paragraph.style(Style::default().bg(SELECTED_BG));
        }
        let rect = Rect::new(inner.x, inner.y + line_index as u16, inner.width, 1);
        frame.render_widget(paragraph, rect);
        app.rack_slot_hitboxes.push((rect, *slot));
    }
}

pub fn render_header(
    frame: &mut Frame,
    area: Rect,
    world: &WorldState,
    rack_id: RackId,
    app: &mut AppState,
) {
    app.rack_zoom_in_hitbox = None;
    app.rack_zoom_out_hitbox = None;
    let Some(rack) = world.racks.iter().find(|rack| rack.id == rack_id) else {
        return;
    };
    let block = Block::default()
        .title(format!(
            " DWARF-RACK // INSPEKTERA {} ({}U) ",
            rack.label, rack.total_u
        ))
        .borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.height == 0 {
        return;
    }
    let pdu = |active: bool| if active { "OK" } else { "AV" };
    let prefix = format!(
        "TEMP: {:.1}°C • LUFTFLÖDE: {:.0}% • PDU A/B: {}/{} • ZOOM: ",
        rack.intake_temp_c,
        (1.0 - rack.airflow_blockage.clamp(0.0, 1.0)) * 100.0,
        pdu(rack.pdu_a.active),
        pdu(rack.pdu_b.active)
    );
    let zoom = app.rack_zoom.label();
    frame.render_widget(Paragraph::new(format!("{prefix}[ - ] {zoom} [ + ]")), inner);
    let minus_x = inner.x + prefix.chars().count() as u16;
    let plus_x = minus_x + 6 + zoom.chars().count() as u16 + 1;
    if minus_x + 5 <= inner.right() {
        app.rack_zoom_out_hitbox = Some(Rect::new(minus_x, inner.y, 5, 1));
    }
    if plus_x + 5 <= inner.right() {
        app.rack_zoom_in_hitbox = Some(Rect::new(plus_x, inner.y, 5, 1));
    }
}

pub fn render_inspect(
    frame: &mut Frame,
    area: Rect,
    world: &WorldState,
    rack_id: RackId,
    node_index: usize,
    app: &AppState,
) {
    let block = Block::default()
        .title(" INSPECT: VALD PLATS ")
        .borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(rack) = world.racks.iter().find(|rack| rack.id == rack_id) else {
        return;
    };
    let slot = resolve_u_slot(world, rack_id, node_index, app.selected_u_slot);
    let (low, high) = rack.device_bounds(slot).unwrap_or((slot, slot));
    let units = if low == high {
        format!("U{:02}", low + 1)
    } else {
        format!("U{:02}–U{:02}", low + 1, high + 1)
    };
    let (sprite, border, lines) = match rack.slots.get(slot) {
        Some(RackSlot::Occupied {
            device_id: DeviceId::Server(id),
            ..
        }) => {
            let node = world.nodes.iter().find(|node| node.id == *id);
            let cables = world.device_connected_cable_count(DeviceId::Server(*id));
            (
                sprite_for_item(InventoryItemKind::LooseServer),
                node.map_or(DIM, |node| power_color(node.power_state)),
                node.map(|node| {
                    vec![
                        format!("{} ({units}) • {}", node.hostname, node.role),
                        format!("Höjd: {}U • Status: {}", node.u_height, node.power_state),
                        format!(
                            "Temp: {:.1}°C • Effekt: {:.0} W",
                            node.cpu_temp_c, node.power_w
                        ),
                        format!("Anslutna kablar: {cables}"),
                        "[Space] Ström [N] Servervy [B] Underhåll".to_string(),
                        if cables > 0 {
                            format!("[U] Ta ut: låst av {cables} kablar")
                        } else {
                            "[U] Ta ut".to_string()
                        },
                    ]
                })
                .unwrap_or_else(|| vec!["Okänd server".into()]),
            )
        }
        Some(RackSlot::Occupied {
            device_id: DeviceId::Switch(id),
            ..
        }) => {
            let switch = world.switches.iter().find(|switch| switch.id == *id);
            let cables = world.device_connected_cable_count(DeviceId::Switch(*id));
            (
                sprite_for_item(InventoryItemKind::LooseSwitch),
                GREEN,
                switch
                    .map(|switch| {
                        let up = switch
                            .ports
                            .iter()
                            .filter(|port| matches!(port.link_state, LinkState::Up { .. }))
                            .count();
                        vec![
                            format!("{} ({units}) • {:?}", switch.hostname, switch.tier),
                            format!("Portar: {up}/{} aktiva", switch.ports.len()),
                            format!("Effekt: {:.0} W", switch.power_draw_watts),
                            format!("Anslutna kablar: {cables}"),
                            "[B] Underhåll".to_string(),
                            if cables > 0 {
                                format!("[U] Ta ut: låst av {cables} kablar")
                            } else {
                                "[U] Ta ut".to_string()
                            },
                        ]
                    })
                    .unwrap_or_else(|| vec!["Okänd switch".into()]),
            )
        }
        Some(RackSlot::BlankingPanel) => (
            sprite_for_item(InventoryItemKind::BlankingPanel),
            DIM,
            vec![
                format!("Blankningspanel ({units})"),
                "Stoppar recirkulation av varmluft.".to_string(),
                "[B] Underhåll".to_string(),
            ],
        ),
        _ => {
            let gear = &world.player_gear;
            let hot = rack.intake_temp_c > world.thermal.cold_aisle_temp_c + 3.0;
            let mut lines = vec![
                format!("Tom U-plats ({units})"),
                format!(
                    "Blankningspaneler: {} • Lösa servrar: {} • Lösa switchar: {}",
                    gear.count_blanking_panels(),
                    gear.loose_servers.len(),
                    gear.loose_switches.len()
                ),
            ];
            if hot {
                lines.push("VARNING: öppna U-platser ger varmluftsläckage.".into());
            }
            lines.push("[B] Montera enhet / blankningspanel".into());
            (empty_slot_sprite(), if hot { RED } else { DIM }, lines)
        }
    };
    let text_area = if inner.width >= 44 && inner.height >= 10 {
        let [left, right] =
            Layout::horizontal([Constraint::Length(18), Constraint::Min(0)]).areas(inner);
        let background = Color::Rgb(26, 30, 40);
        let sprite_block = Block::default()
            .borders(Borders::ALL)
            .border_style(Style::default().fg(border))
            .style(Style::default().bg(background));
        let box_area = Rect::new(left.x, left.y, 18, 10);
        let sprite_area = sprite_block.inner(box_area);
        frame.render_widget(sprite_block, box_area);
        frame.render_widget(
            Paragraph::new(render_sprite_lines(&sprite, background)),
            sprite_area,
        );
        right
    } else {
        inner
    };
    frame.render_widget(
        Paragraph::new(lines.into_iter().map(Line::from).collect::<Vec<_>>())
            .wrap(Wrap { trim: false }),
        text_area,
    );
}
