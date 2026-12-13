use crate::{
    app::AppState,
    sim::{InventoryEntry, ItemCategory, WorldState},
    ui::item_sprites::{render_sprite_lines, sprite_for_item},
};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
};

pub fn render(frame: &mut Frame, area: Rect, world: &WorldState, app: &mut AppState) {
    let [header, tabs, content, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(2),
        Constraint::Min(0),
        Constraint::Length(2),
    ])
    .areas(area);
    let gear = &world.player_gear;
    let esd = if gear.esd_wrist_strap_equipped {
        "SKYDDAD"
    } else {
        "OSKYDDAD"
    };
    frame.render_widget(
        Paragraph::new(format!("◈ TEKNIKERVÄSKA & LAGER (INVENTORY)  [ESD: {esd}]"))
            .style(Style::default().fg(if gear.esd_wrist_strap_equipped {
                Color::Green
            } else {
                Color::Yellow
            }))
            .block(Block::default().borders(Borders::ALL)),
        header,
    );
    let groups = gear.grouped_items();
    let count = |entries: &[InventoryEntry]| entries.iter().map(|entry| entry.count).sum::<u64>();
    let labels = [
        "Alla",
        "Verktyg",
        "Rack-hårdvara",
        "Komponenter",
        "Kablage & Optik",
    ];
    let total: u64 = groups.iter().map(|(_, entries)| count(entries)).sum();
    let tab_spans = labels
        .iter()
        .enumerate()
        .map(|(i, label)| {
            let n = if i == 0 {
                total
            } else {
                count(&groups[i - 1].1)
            };
            ratatui::text::Span::styled(
                format!(" {label} ({n}) "),
                if app.inventory_category == i {
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::Cyan)
                },
            )
        })
        .collect::<Vec<_>>();
    frame.render_widget(
        Paragraph::new(Line::from(tab_spans)).wrap(Wrap { trim: false }),
        tabs,
    );
    let entries: Vec<_> = groups
        .iter()
        .enumerate()
        .filter(|(index, _)| app.inventory_category == 0 || app.inventory_category == index + 1)
        .flat_map(|(_, (_, entries))| entries.iter())
        .collect();
    let [list_area, detail_area] = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(60), Constraint::Percentage(40)])
        .areas(content);
    let list_block = Block::default().title(" FÖREMÅL ").borders(Borders::ALL);
    let list_inner = list_block.inner(list_area);
    let height = usize::from(list_inner.height);
    app.inventory_scroll = app
        .inventory_scroll
        .min(entries.len().saturating_sub(height));
    if height > 0 {
        if app.inventory_selected < app.inventory_scroll {
            app.inventory_scroll = app.inventory_selected;
        } else if app.inventory_selected >= app.inventory_scroll + height {
            app.inventory_scroll = app.inventory_selected + 1 - height;
        }
    }
    let start = app.inventory_scroll;
    app.inventory_hitboxes = entries
        .iter()
        .enumerate()
        .skip(start)
        .take(height)
        .filter_map(|(index, _)| {
            (list_inner.width > 0).then_some((
                index,
                Rect::new(
                    list_inner.x,
                    list_inner.y + (index - start) as u16,
                    list_inner.width,
                    1,
                ),
            ))
        })
        .collect();
    let items = entries
        .iter()
        .enumerate()
        .skip(start)
        .take(height)
        .map(|(index, item)| {
            let marker = if app.inventory_choice.as_ref().is_some_and(|choice| {
                choice.kind == item.kind
                    && choice.category == item.category
                    && choice.name == item.name
                    && choice.details == item.details
            }) {
                " *"
            } else {
                ""
            };
            let row = ListItem::new(format!("{} x{}{marker}", item.name, item.count));
            if index == app.inventory_selected {
                row.style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                )
            } else {
                row
            }
        })
        .collect::<Vec<_>>();
    frame.render_widget(List::new(items).block(list_block), list_area);
    let detail_block = Block::default()
        .title(" SPECIFIKATION ")
        .borders(Borders::ALL);
    let inner = detail_block.inner(detail_area);
    frame.render_widget(detail_block, detail_area);
    let entry = entries.get(app.inventory_selected);
    let mut details_area = inner;
    if let Some(entry) = entry {
        if area.height >= 22 && inner.width >= 18 && inner.height >= 17 {
            let [preview, details] =
                Layout::vertical([Constraint::Length(11), Constraint::Min(0)]).areas(inner);
            details_area = details;
            let background = Color::Rgb(26, 30, 40);
            let box_area = Rect::new(preview.x + (preview.width - 18) / 2, preview.y, 18, 10);
            let sprite_block = Block::default()
                .title(" ITEM ")
                .borders(Borders::ALL)
                .style(Style::default().bg(background));
            let sprite_area = sprite_block.inner(box_area);
            frame.render_widget(sprite_block, box_area);
            frame.render_widget(
                Paragraph::new(render_sprite_lines(
                    &sprite_for_item(entry.kind),
                    background,
                )),
                sprite_area,
            );
            let category = match entry.category {
                ItemCategory::ToolsAndSafety => "Verktyg",
                ItemCategory::RackHardware => "Rack-hårdvara",
                ItemCategory::ServerComponents => "Komponenter",
                ItemCategory::OpticsAndCables => "Kablage & Optik",
            };
            frame.render_widget(
                Paragraph::new(category).alignment(Alignment::Center),
                Rect::new(preview.x, preview.y + 10, preview.width, 1),
            );
        }
    }
    let details = entry
        .map(|entry| {
            format!(
                "{}\n\nAntal: x{}\n\n{}",
                entry.name, entry.count, entry.details
            )
        })
        .unwrap_or_else(|| "Inga föremål i kategorin.".into());
    frame.render_widget(
        Paragraph::new(details).wrap(Wrap { trim: false }),
        details_area,
    );
    frame.render_widget(Paragraph::new("[←/→/Tab] Kategori [↑/↓/mus] Välj [W] ESD [Enter] Markera\n[I/Esc] Stäng  * = valt för framtida montering"), footer);
}
