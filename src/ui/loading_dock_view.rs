use crate::{
    app::LoadingDockUi,
    sim::{OrderStatus, WorldState},
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, Paragraph},
};

pub fn render(frame: &mut Frame, area: Rect, world: &WorldState, ui: &mut LoadingDockUi) {
    ui.rows.clear();
    ui.claim_button = None;
    ui.claim_all_button = None;
    let [header, body, buttons, footer] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(0),
        Constraint::Length(2),
        Constraint::Length(2),
    ])
    .areas(area);
    frame.render_widget(
        Paragraph::new("VARUMOTTAGNING // LASTPALL").block(Block::default().borders(Borders::ALL)),
        header,
    );
    let [ready_area, transit_area] = if body.width >= 60 {
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(body)
    } else {
        Layout::vertical([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(body)
    };
    let block = Block::default()
        .title(" REDO ATT HÄMTA ")
        .borders(Borders::ALL);
    let inner = block.inner(ready_area);
    frame.render_widget(block, ready_area);
    let ready: Vec<_> = world
        .pending_orders
        .iter()
        .filter(|order| order.status == OrderStatus::ReadyAtDock)
        .collect();
    ui.selected = ui.selected.min(ready.len().saturating_sub(1));
    let height = usize::from(inner.height);
    ui.scroll = ui.scroll.min(ready.len().saturating_sub(height));
    if height > 0 {
        if ui.selected < ui.scroll {
            ui.scroll = ui.selected;
        }
        if ui.selected >= ui.scroll + height {
            ui.scroll = ui.selected + 1 - height;
        }
    }
    for (index, order) in ready.iter().enumerate().skip(ui.scroll).take(height) {
        let rect = Rect::new(
            inner.x,
            inner.y + (index - ui.scroll) as u16,
            inner.width,
            1,
        );
        if rect.width == 0 {
            continue;
        }
        ui.rows.push((index, rect));
        frame.render_widget(
            Paragraph::new(format!(
                "{} #{} • {}× {}",
                if index == ui.selected { "▶" } else { " " },
                order.order_id,
                order.quantity,
                order.item.entry().name
            ))
            .style(if index == ui.selected {
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            }),
            rect,
        );
    }
    if ready.is_empty() {
        frame.render_widget(Paragraph::new("Inga färdiga leveranser"), inner);
    }
    let transit = world
        .pending_orders
        .iter()
        .filter(|order| order.status == OrderStatus::InTransit)
        .map(|order| {
            format!(
                "#{} • {}× {} • {}s",
                order.order_id,
                order.quantity,
                order.item.entry().name,
                order.ticks_remaining
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    frame.render_widget(
        Paragraph::new(if transit.is_empty() {
            "Inga leveranser på väg".into()
        } else {
            transit
        })
        .block(Block::default().title(" PÅ VÄG ").borders(Borders::ALL)),
        transit_area,
    );
    let [one, all] =
        Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)]).areas(buttons);
    if one.width > 0 && one.height > 0 {
        ui.claim_button = Some(one);
        frame.render_widget(
            Paragraph::new("[Enter] Hämta markerad").style(Style::default().fg(Color::Cyan)),
            one,
        );
    }
    if all.width > 0 && all.height > 0 {
        ui.claim_all_button = Some(all);
        frame.render_widget(
            Paragraph::new("[A] Hämta alla leveranser").style(Style::default().fg(Color::Cyan)),
            all,
        );
    }
    frame.render_widget(
        Paragraph::new(format!("[↑↓] Välj [Esc] Tillbaka\n{}", ui.message)),
        footer,
    );
}
