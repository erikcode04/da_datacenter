use ratatui::layout::{Constraint, Direction, Layout, Rect};

use super::DashboardAreas;

pub fn split(area: Rect, placing_in_rack: bool) -> DashboardAreas {
    let header_height = if area.height >= 14 { 3 } else { 0 };
    let [header, body] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(header_height), Constraint::Min(0)])
        .areas(area);
    let [rack, right] = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .areas(body);
    let inspect_height = if placing_in_rack && right.height >= 20 {
        16
    } else if right.height >= 24 {
        12
    } else {
        (right.height / 2).min(8)
    };
    let [telemetry, inspect] = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(0), Constraint::Length(inspect_height)])
        .areas(right);

    DashboardAreas {
        header,
        rack,
        telemetry,
        inspect,
    }
}
