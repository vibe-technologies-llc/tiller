use std::{sync::Arc, time::Duration};

use crate::LinkError;

#[derive(Clone, Debug)]
pub enum Standing {
    Connecting {
        after: Option<Arc<LinkError>>,
    },
    Connected,
    Waiting {
        problem: Arc<LinkError>,
        until: Duration,
    },
    Closed,
}

impl Standing {
    pub fn problem(&self) -> Option<&LinkError> {
        match self {
            Self::Connecting { after } => after.as_deref(),
            Self::Waiting { problem, .. } => Some(problem),
            Self::Connected | Self::Closed => None,
        }
    }
}
