use std::{sync::Arc, time::Duration};

use tiller_client::Place;

use crate::LinkError;

#[derive(Clone, Debug)]
pub enum Standing {
    Connecting {
        after: Option<Arc<LinkError>>,
    },
    Connected(Place),
    Waiting {
        problem: Arc<LinkError>,
        until: Duration,
    },
    Closed,
}

impl Standing {
    pub fn place(&self) -> Option<Place> {
        match self {
            Self::Connected(place) => Some(*place),
            Self::Connecting { .. } | Self::Waiting { .. } | Self::Closed => None,
        }
    }

    pub fn problem(&self) -> Option<&LinkError> {
        match self {
            Self::Connecting { after } => after.as_deref(),
            Self::Waiting { problem, .. } => Some(problem),
            Self::Connected(_) | Self::Closed => None,
        }
    }
}
