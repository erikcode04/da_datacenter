use crate::{
    app::{AppState, RackZoomLevel, mount_categories, mount_category_items, resolve_u_slot},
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
use std::time::{SystemTime, UNIX_EPOCH};

const GREEN: Color = Color::Rgb(80, 235, 120);
const YELLOW: Color = Color::Rgb(245, 210, 48);
const RED: Color = Color::Rgb(225, 65, 65);
const DIM: Color = Color::Rgb(88, 96, 112);
const CYAN: Color = Color::Rgb(56, 215, 225);
const SELECTED_BG: Color = Color::Rgb(38, 50, 78);

type Row = (Vec<Span<'static>>, usize, usize, String);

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
            rows.push((
                border_row(&title, content_width, true),
                low,
                low,
                String::new(),
            ));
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
            rows.push((spans, low, unit - 1, format!("U{unit:02}")));
        }
        if detailed {
            rows.push((
                border_row("", content_width, false),
                low,
                low,
                String::new(),
            ));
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
    app.rack_place.mount_button = None;
    app.rack_place.place_item_rows.clear();
    app.rack_place.place_out_button = None;
    app.rack_place.place_cancel_button = None;
    app.rack_place.place_list_rect = None;
    app.rack_place.place_category_rects.clear();
    app.rack_place.place_back_button_rect = None;
    app.rack_place.place_item_rects.clear();
    app.rack_place.place_category_rects.clear();
    app.rack_place.place_back_button_rect = None;
    app.rack_place.place_item_rects.clear();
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
    app.rack_place.anim_phase_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64;
    let preview_item = app
        .rack_place
        .active
        .then_some(app.rack_place.active_category)
        .flatten()
        .map(|category| mount_category_items(world, category))
        .and_then(|items| items.get(app.rack_place.selected_item_index).cloned());
    let preview_valid = preview_item.as_ref().is_some_and(|item| {
        u8::try_from(selected + 1)
            .is_ok_and(|base| world.can_mount_at(rack_id, base, item.u_height).is_ok())
    });
    let blink = app.rack_place.anim_phase_ms / 600 % 2 == 0;
    for (line_index, (spans, slot, u_slot, label)) in
        rows.iter().skip(offset).take(visible).enumerate()
    {
        let is_selected = *slot == selected;
        let is_preview = preview_item.as_ref().is_some_and(|item| {
            !label.is_empty()
                && *u_slot >= selected
                && *u_slot < selected.saturating_add(usize::from(item.u_height))
        });
        let line_spans = if is_preview {
            let item = preview_item.as_ref().expect("preview item checked");
            let (fg, bg) = if !preview_valid {
                if blink {
                    (Color::White, RED)
                } else {
                    (RED, Color::Rgb(64, 20, 20))
                }
            } else if blink {
                (Color::Rgb(30, 20, 8), Color::Rgb(245, 130, 32))
            } else {
                (Color::Rgb(15, 30, 34), Color::Rgb(56, 215, 225))
            };
            let text = if !preview_valid && *u_slot == selected {
                format!("▶ [FÅR EJ PLATS] {} • {label}", item.name)
            } else if *u_slot == selected {
                format!("▶ [PREVIEW] {} ({}U) • {label}", item.name, item.u_height)
            } else {
                format!("  [PREVIEW] {} • {label}", item.name)
            };
            fit(
                vec![Span::styled(
                    text,
                    Style::default().fg(fg).bg(bg).add_modifier(Modifier::BOLD),
                )],
                content_width,
            )
        } else {
            spans.clone()
        };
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
        line.extend(line_spans);
        let mut paragraph = Paragraph::new(Line::from(line));
        if is_selected {
            paragraph = paragraph.style(Style::default().bg(SELECTED_BG));
        }
        let rect = Rect::new(inner.x, inner.y + line_index as u16, inner.width, 1);
        frame.render_widget(paragraph, rect);
        app.rack_slot_hitboxes.push((rect, *u_slot));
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
    app: &mut AppState,
) {
    app.rack_place.mount_button = None;
    app.rack_place.place_item_rows.clear();
    app.rack_place.place_out_button = None;
    app.rack_place.place_cancel_button = None;
    app.rack_place.place_list_rect = None;
    let slot = resolve_u_slot(world, rack_id, node_index, app.selected_u_slot);
    let block = Block::default()
        .title(if app.rack_place.active {
            match app.rack_place.active_category {
                Some(category) => format!(
                    " MONTERA I RACK (U{:02}) // {} ",
                    slot + 1,
                    category.label().to_uppercase()
                ),
                None => format!(" MONTERA I RACK (U{:02}) ", slot + 1),
            }
        } else {
            " INSPECT: VALD PLATS ".into()
        })
        .borders(Borders::ALL);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let Some(rack) = world.racks.iter().find(|rack| rack.id == rack_id) else {
        return;
    };
    let (low, high) = rack.device_bounds(slot).unwrap_or((slot, slot));
    let units = if low == high {
        format!("U{:02}", low + 1)
    } else {
        format!("U{:02}–U{:02}", low + 1, high + 1)
    };
    if app.rack_place.active {
        render_place_inspect(frame, inner, world, rack_id, slot, app);
        return;
    }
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
    let empty_slot = matches!(rack.slots.get(slot), Some(RackSlot::Empty));
    let button = empty_slot.then(|| {
        Rect::new(
            text_area.x,
            text_area.bottom().saturating_sub(1),
            text_area.width,
            1,
        )
    });
    let content_area = if empty_slot && text_area.height > 0 {
        Rect::new(
            text_area.x,
            text_area.y,
            text_area.width,
            text_area.height.saturating_sub(1),
        )
    } else {
        text_area
    };
    frame.render_widget(
        Paragraph::new(lines.into_iter().map(Line::from).collect::<Vec<_>>())
            .wrap(Wrap { trim: false }),
        content_area,
    );
    if let Some(button) = button {
        let label = format!(
            "[ Montera enhet ] (M) • {} tillgängliga",
            world.available_rack_items().len()
        );
        frame.render_widget(
            Paragraph::new(label).style(
                Style::default()
                    .fg(Color::Rgb(25, 20, 12))
                    .bg(Color::Rgb(245, 130, 32))
                    .add_modifier(Modifier::BOLD),
            ),
            button,
        );
        app.rack_place.mount_button = Some(button);
    }
}

fn render_place_inspect(
    frame: &mut Frame,
    area: Rect,
    world: &WorldState,
    rack_id: RackId,
    selected_slot: usize,
    app: &mut AppState,
) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let valid_height = area.height >= 4;
    let bottom_rows = if valid_height { 3 } else { 1 };
    let content = Rect::new(
        area.x,
        area.y,
        area.width,
        area.height.saturating_sub(bottom_rows),
    );
    let show_preview = area.width >= 48 && content.height >= 11;
    let (list_rect, preview_rect) = if show_preview {
        let [left, right] =
            Layout::horizontal([Constraint::Min(28), Constraint::Length(20)]).areas(content);
        (left, Some(right))
    } else {
        (content, None)
    };
    app.rack_place.place_list_rect = Some(list_rect);

    let categories = mount_categories(world);
    app.rack_place.selected_category_index = app
        .rack_place
        .selected_category_index
        .min(categories.len().saturating_sub(1));
    let mut selected_item = None;

    if let Some(category) = app.rack_place.active_category {
        let items = mount_category_items(world, category);
        app.rack_place.selected_item_index = app
            .rack_place
            .selected_item_index
            .min(items.len().saturating_sub(1));
        selected_item = items.get(app.rack_place.selected_item_index).cloned();
        let visible = usize::from(list_rect.height.saturating_sub(1));
        if app.rack_place.selected_item_index < app.rack_place.scroll_offset {
            app.rack_place.scroll_offset = app.rack_place.selected_item_index;
        } else if visible > 0
            && app.rack_place.selected_item_index >= app.rack_place.scroll_offset + visible
        {
            app.rack_place.scroll_offset = app.rack_place.selected_item_index + 1 - visible;
        }
        app.rack_place.scroll_offset = app
            .rack_place
            .scroll_offset
            .min(items.len().saturating_sub(visible));

        let back_rect = Rect::new(list_rect.x, list_rect.y, list_rect.width, 1);
        app.rack_place.place_back_button_rect = Some(back_rect);
        let mut lines = vec![Line::styled(
            "[ <- Tillbaka ]",
            Style::default()
                .fg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )];
        for (index, item) in items
            .iter()
            .enumerate()
            .skip(app.rack_place.scroll_offset)
            .take(visible)
        {
            let selected = index == app.rack_place.selected_item_index;
            let y = list_rect.y + 1 + (index - app.rack_place.scroll_offset) as u16;
            let rect = Rect::new(list_rect.x, y, list_rect.width, 1);
            app.rack_place.place_item_rows.push((index, rect));
            app.rack_place.place_item_rects.push((index, rect));
            let line = Line::from(format!(
                "{} [{}] {} ({}U)",
                if selected { ">" } else { " " },
                item.type_label,
                item.name,
                item.u_height
            ));
            lines.push(if selected {
                line.style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                line
            });
        }
        if items.is_empty() {
            lines.push(Line::styled(
                "Inga fler enheter i kategorin.",
                Style::default().fg(DIM),
            ));
        }
        frame.render_widget(Paragraph::new(lines), list_rect);
    } else {
        let visible = usize::from(list_rect.height);
        if app.rack_place.selected_category_index < app.rack_place.scroll_offset {
            app.rack_place.scroll_offset = app.rack_place.selected_category_index;
        } else if visible > 0
            && app.rack_place.selected_category_index >= app.rack_place.scroll_offset + visible
        {
            app.rack_place.scroll_offset = app.rack_place.selected_category_index + 1 - visible;
        }
        app.rack_place.scroll_offset = app
            .rack_place
            .scroll_offset
            .min(categories.len().saturating_sub(visible));
        let mut lines = Vec::new();
        for (index, category) in categories
            .iter()
            .enumerate()
            .skip(app.rack_place.scroll_offset)
            .take(visible)
        {
            let y = list_rect.y + (index - app.rack_place.scroll_offset) as u16;
            let rect = Rect::new(list_rect.x, y, list_rect.width, 1);
            app.rack_place.place_category_rects.push((*category, rect));
            let selected = index == app.rack_place.selected_category_index;
            let count = mount_category_items(world, *category).len();
            let line = Line::from(format!(
                "{}> {} ({} st)",
                if selected { "" } else { " " },
                category.label(),
                count
            ));
            lines.push(if selected {
                line.style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                line
            });
        }
        if categories.is_empty() {
            lines.push(Line::styled(
                "Inga fler enheter i inventariet.",
                Style::default().fg(DIM),
            ));
        }
        frame.render_widget(Paragraph::new(lines), list_rect);
    }

    if let Some(preview) = preview_rect {
        let block = Block::default()
            .title(" FÖRHANDSVISNING ")
            .borders(Borders::ALL);
        let inner = block.inner(preview);
        frame.render_widget(block, preview);
        let kind = selected_item
            .as_ref()
            .and_then(|item| match item.device_id {
                DeviceId::Server(_) => Some(InventoryItemKind::LooseServer),
                DeviceId::Switch(_) => Some(InventoryItemKind::LooseSwitch),
                DeviceId::Customer(_) => None,
            });
        if let Some(kind) = kind {
            let background = Color::Rgb(26, 30, 40);
            let width = 16u16.min(inner.width);
            let height = 8u16.min(inner.height);
            let sprite_rect = Rect::new(
                inner.x + inner.width.saturating_sub(width) / 2,
                inner.y,
                width,
                height,
            );
            frame.render_widget(
                Paragraph::new(render_sprite_lines(&sprite_for_item(kind), background)),
                sprite_rect,
            );
        }
        let label = selected_item
            .as_ref()
            .map(|item| format!("{}U • {}", item.u_height, item.name));
        if let Some(label) = label {
            frame.render_widget(
                Paragraph::new(label),
                Rect::new(
                    inner.x,
                    inner.y + inner.height.saturating_sub(1),
                    inner.width,
                    1,
                ),
            );
        }
    }
    if !valid_height {
        return;
    }

    let detail_y = area.y + area.height - 3;
    let detail_rect = Rect::new(area.x, detail_y, area.width, 1);
    let status_rect = Rect::new(area.x, detail_y + 1, area.width, 1);
    let button_y = area.y + area.height - 1;
    let buttons = Rect::new(area.x, button_y, area.width, 1);
    let target = u8::try_from(selected_slot + 1).ok();
    let check = selected_item
        .as_ref()
        .and_then(|item| target.map(|base| world.can_mount_at(rack_id, base, item.u_height)));
    let status = match (&selected_item, &check) {
        (Some(item), Some(Ok(()))) => format!(
            "{} • {}U • U{:02}–U{:02} • Redo att placera",
            item.name,
            item.u_height,
            target.unwrap_or(0),
            target.unwrap_or(0) + item.u_height.saturating_sub(1)
        ),
        (_, Some(Err(error))) => format!("Får ej plats: {error}"),
        _ => "Ingen enhet vald".into(),
    };
    frame.render_widget(
        Paragraph::new(status).style(Style::default().fg(match check {
            Some(Ok(())) => GREEN,
            Some(Err(_)) => RED,
            None => DIM,
        })),
        detail_rect,
    );
    frame.render_widget(
        Paragraph::new(app.rack_place.message.as_str()).style(Style::default().fg(Color::Yellow)),
        status_rect,
    );
    let (place_label, cancel_label) = if area.width >= 24 {
        ("[ Place out ]", "[ Cancel ]")
    } else {
        ("[Place]", "[Cancel]")
    };
    let left_width = area.width / 2;
    let place_rect = Rect::new(area.x, buttons.y, left_width, 1);
    let cancel_rect = Rect::new(place_rect.right(), buttons.y, area.width - left_width, 1);
    let place_style = if check.is_some_and(|result| result.is_ok()) {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Rgb(115, 210, 115))
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default().fg(DIM)
    };
    frame.render_widget(Paragraph::new(place_label).style(place_style), place_rect);
    frame.render_widget(
        Paragraph::new(cancel_label)
            .style(Style::default().fg(Color::White).bg(Color::Rgb(75, 75, 85))),
        cancel_rect,
    );
    app.rack_place.place_out_button = Some(place_rect);
    app.rack_place.place_cancel_button = Some(cancel_rect);
}
