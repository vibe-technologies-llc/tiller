use super::{ColumnWidth, DashboardCard, DashboardColumn};
use crate::Session;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownDashboard {
    pub first: Vec<DashboardCard>,
    pub second: Vec<DashboardCard>,
    pub width: ColumnWidth,
}

impl ShownDashboard {
    pub fn of(session: &Session) -> Self {
        let layout = session.settings().dashboard();
        let shown = |column| {
            layout
                .cards(column)
                .filter(|card| !layout.is_hidden(*card) && card.has_something_in_it(session))
                .collect()
        };

        Self {
            first: shown(DashboardColumn::First),
            second: shown(DashboardColumn::Second),
            width: layout.width(),
        }
    }

    pub fn is_in_two_columns(&self) -> bool {
        !self.first.is_empty() && !self.second.is_empty()
    }
}
