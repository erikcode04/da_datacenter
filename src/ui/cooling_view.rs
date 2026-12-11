use crate::sim::{CoolingId, WorldState};
use ratatui::{
    Frame,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, Borders, Paragraph},
};

pub fn render(frame: &mut Frame, area: Rect, world: &WorldState, cooling_id: CoolingId) {
    let [header, body, footer] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(0),
            Constraint::Length(2),
        ])
        .areas(area);
    frame.render_widget(
        Paragraph::new("DWARF-RACK | KYLNING OCH UNDERHÅLL")
            .block(Block::default().borders(Borders::ALL)),
        header,
    );
    let lines = if let Some(unit) = world
        .cooling_units
        .iter()
        .find(|unit| unit.id == cooling_id)
    {
        vec![
            Line::styled(
                format!("KYL-{:02}  |  {}", unit.id.0 + 1, unit.unit_type),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Line::from(""),
            Line::from(format!(
                "Börvärde tilluft: {:.1} °C  [↑/↓]",
                unit.target_supply_temp_c
            )),
            Line::from(format!(
                "Fläkthastighet:   {:.0} %   [←/→]",
                unit.fan_speed_pct
            )),
            Line::from(format!(
                "Aktuell kyleffekt: {:.2} kW",
                unit.cooling_capacity_kw
            )),
            Line::from(format!(
                "Maximal kapacitet: {:.2} kW",
                unit.rated_capacity_kw
            )),
            Line::from(format!("Elförbrukning:     {:.2} kW", unit.power_draw_kw)),
            Line::from(format!(
                "Filter igensatt:   {:.2} %  [R] Byt filter",
                unit.filter_clog_pct
            )),
            Line::from(
                unit.fault
                    .as_ref()
                    .map(|fault| format!("FEL: {fault}"))
                    .unwrap_or_else(|| "Status: OK".to_string()),
            ),
            Line::from(""),
            Line::from(format!(
                "Rum: {:.1} °C   Kallgång: {:.1} °C   Varmgång: {:.1} °C",
                world.thermal.room_temp_c,
                world.thermal.cold_aisle_temp_c,
                world.thermal.hot_aisle_temp_c
            )),
            Line::from("Mätvärden uppdateras varje simuleringstick."),
        ]
    } else {
        vec![Line::from(format!(
            "Kylenhet {:?} saknas i simuleringen.",
            cooling_id
        ))]
    };
    frame.render_widget(
        Paragraph::new(lines).block(Block::default().title(" KYLENHET ").borders(Borders::ALL)),
        body,
    );
    frame.render_widget(
        Paragraph::new(
            "[↑/↓] Börvärde  [←/→] Fläkt  [R] Byt filter\n[Esc/E] Tillbaka  [Q] Avsluta",
        ),
        footer,
    );
}
