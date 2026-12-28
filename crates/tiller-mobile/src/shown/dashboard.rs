use tiller_client::DashboardCard;

use crate::{ShownQuickLights, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownDashboard {
    pub quick_lights: Option<ShownQuickLights>,
    pub first: Vec<ShownDashboardCard>,
    pub second: Vec<ShownDashboardCard>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownDashboardCard {
    pub card: PrinterCard,
    pub title: String,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum PrinterCard {
    Print,
    Camera,
    ExtrudeAndTune,
    Spool,
    Outputs,
    Lights,
    Temperatures,
    Moves,
    Macros,
}

impl ShownDashboard {
    pub(crate) fn of(view: &View) -> Self {
        let shown = tiller_client::ShownDashboard::of(view.session);
        let titled = |cards: Vec<DashboardCard>| cards.into_iter().map(Into::into).collect();

        Self {
            quick_lights: crate::shown::quick_lights(view),
            first: titled(shown.first),
            second: titled(shown.second),
        }
    }
}

impl From<DashboardCard> for ShownDashboardCard {
    fn from(card: DashboardCard) -> Self {
        Self {
            title: card.title().to_owned(),
            card: card.into(),
        }
    }
}

impl From<DashboardCard> for PrinterCard {
    fn from(card: DashboardCard) -> Self {
        match card {
            DashboardCard::Print => Self::Print,
            DashboardCard::Camera => Self::Camera,
            DashboardCard::ExtrudeAndTune => Self::ExtrudeAndTune,
            DashboardCard::Spool => Self::Spool,
            DashboardCard::Outputs => Self::Outputs,
            DashboardCard::Lights => Self::Lights,
            DashboardCard::Temperatures => Self::Temperatures,
            DashboardCard::Moves => Self::Moves,
            DashboardCard::Macros => Self::Macros,
        }
    }
}
