use ratatui::layout::{Constraint, Direction, Layout, Rect};

use super::DashboardAreas;

pub fn split(area: Rect) -> DashboardAreas {
    let [rack, telemetry] = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(42), Constraint::Percentage(58)])
        .areas(area);

    DashboardAreas { rack, telemetry }
}
