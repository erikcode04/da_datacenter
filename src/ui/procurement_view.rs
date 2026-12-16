use crate::{
    app::ProcurementUi,
    sim::{OrderStatus, ProcurementCategory, WorldState},
    ui::item_sprites::{render_sprite_lines, sprite_for_item},
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Paragraph, Wrap},
};

pub fn render(frame: &mut Frame, area: Rect, world: &WorldState, ui: &mut ProcurementUi) {
    ui.tabs.clear();
    ui.items.clear();
    ui.order_button = None;
    ui.minus_button = None;
    ui.plus_button = None;
    let [header, tabs, body, orders, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(1),
        Constraint::Min(0),
        Constraint::Length(6),
        Constraint::Length(2),
    ])
    .areas(area);
    frame.render_widget(
        Paragraph::new(format!(
            "BESTÄLLNINGSKONTOR // SALDO: {:.2} kr",
            world.balance
        ))
        .block(Block::default().borders(Borders::ALL)),
        header,
    );
    let tab_rects = Layout::horizontal([Constraint::Ratio(1, 5); 5]).split(tabs);
    for (index, (category, rect)) in ProcurementCategory::ALL
        .iter()
        .zip(tab_rects.iter())
        .enumerate()
    {
        if rect.width == 0 || rect.height == 0 {
            continue;
        }
        ui.tabs.push((index, *rect));
        frame.render_widget(
            Paragraph::new(category.label()).style(if index == ui.category {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Cyan)
            }),
            *rect,
        );
    }
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(55), Constraint::Percentage(45)]).areas(body);
    let block = Block::default().title(" KATALOG ").borders(Borders::ALL);
    let list = block.inner(left);
    frame.render_widget(block, left);
    let entries = ui.entries();
    ui.selected = ui.selected.min(entries.len().saturating_sub(1));
    let height = usize::from(list.height);
    ui.scroll = ui.scroll.min(entries.len().saturating_sub(height));
    if height > 0 {
        if ui.selected < ui.scroll {
            ui.scroll = ui.selected;
        }
        if ui.selected >= ui.scroll + height {
            ui.scroll = ui.selected + 1 - height;
        }
    }
    for (index, entry) in entries.iter().enumerate().skip(ui.scroll).take(height) {
        let rect = Rect::new(list.x, list.y + (index - ui.scroll) as u16, list.width, 1);
        if rect.width == 0 {
            continue;
        }
        ui.items.push((index, rect));
        frame.render_widget(
            Paragraph::new(format!(
                "{} {} • {:.0} kr • {}s • Lager {}",
                if index == ui.selected { "▶" } else { " " },
                entry.name,
                entry.unit_price,
                entry.delivery_ticks,
                entry.item.in_stock(world)
            ))
            .style(if index == ui.selected {
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            }),
            rect,
        );
    }
    let block = Block::default()
        .title(" SPECIFIKATION ")
        .borders(Borders::ALL);
    let inner = block.inner(right);
    frame.render_widget(block, right);
    let [details, controls] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(3)]).areas(inner);
    if let Some(entry) = entries.get(ui.selected) {
        let mut text_area = details;
        if details.width >= 18 && details.height >= 14 {
            let [sprite_area, rest] =
                Layout::vertical([Constraint::Length(9), Constraint::Min(0)]).areas(details);
            text_area = rest;
            let sprite = Rect::new(
                sprite_area.x + (sprite_area.width - 16) / 2,
                sprite_area.y,
                16,
                8,
            );
            frame.render_widget(
                Paragraph::new(render_sprite_lines(
                    &sprite_for_item(entry.item.sprite()),
                    Color::Rgb(26, 30, 40),
                )),
                sprite,
            );
        }
        frame.render_widget(Paragraph::new(format!("{} ({})\n{}\nPris: {:.0} kr/st • Leverans: {}s\nFinns i lager: {}\nTotalt: {:.0} kr", entry.name, entry.id, entry.description, entry.unit_price, entry.delivery_ticks, entry.item.in_stock(world), entry.unit_price * f64::from(ui.quantity))).wrap(Wrap { trim: false }), text_area);
    }
    let [quantity, button, _] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Min(0),
    ])
    .areas(controls);
    let [minus, middle, plus] = Layout::horizontal([
        Constraint::Length(4),
        Constraint::Min(4),
        Constraint::Length(4),
    ])
    .areas(quantity);
    if minus.width > 0 && minus.height > 0 {
        ui.minus_button = Some(minus);
        frame.render_widget(
            Paragraph::new("[-]").style(Style::default().fg(Color::Cyan)),
            minus,
        );
    }
    frame.render_widget(Paragraph::new(format!("Antal: {}×", ui.quantity)), middle);
    if plus.width > 0 && plus.height > 0 {
        ui.plus_button = Some(plus);
        frame.render_widget(
            Paragraph::new("[+]").style(Style::default().fg(Color::Cyan)),
            plus,
        );
    }
    if button.width > 0 && button.height > 0 {
        ui.order_button = Some(button);
        frame.render_widget(
            Paragraph::new("[Enter] Lägg beställning").style(Style::default().fg(Color::Green)),
            button,
        );
    }
    let queue = world
        .pending_orders
        .iter()
        .map(|order| {
            format!(
                "#{} • {}× {} • {}",
                order.order_id,
                order.quantity,
                order.item.entry().name,
                if order.status == OrderStatus::ReadyAtDock {
                    "REDO FÖR UPPHÄMTNING".into()
                } else {
                    format!("Anländer om {}s", order.ticks_remaining)
                }
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    frame.render_widget(
        Paragraph::new(if queue.is_empty() {
            "Inga beställningar".into()
        } else {
            queue
        })
        .block(
            Block::default()
                .title(" BESTÄLLNINGAR ")
                .borders(Borders::ALL),
        ),
        orders,
    );
    frame.render_widget(
        Paragraph::new(format!(
            "[Tab] Kategori [↑↓] Artikel [←/→] Antal [Enter] Beställ [Esc] Tillbaka\n{}",
            ui.message
        )),
        footer,
    );
}
