use std::{sync::Arc, time::Duration};

use tiller_client::{Line, Place};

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
    pub fn line(&self) -> Line {
        match self {
            Self::Connecting { after: None } => Line::Reaching,
            Self::Connecting { .. } | Self::Waiting { .. } => Line::Missed,
            Self::Connected(_) => Line::Up,
            Self::Closed => Line::Closed,
        }
    }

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_attempt_after_a_failed_one_does_not_look_like_the_first() {
        let problem = Arc::new(LinkError::Silent);

        let first = Standing::Connecting { after: None };
        let again = Standing::Connecting {
            after: Some(Arc::clone(&problem)),
        };
        let waiting = Standing::Waiting {
            problem,
            until: Duration::ZERO,
        };

        assert_eq!(first.line(), Line::Reaching);
        assert_eq!(again.line(), Line::Missed);
        assert_eq!(waiting.line(), Line::Missed);
        assert_eq!(Standing::Connected(Place::Away).line(), Line::Up);
        assert_eq!(Standing::Closed.line(), Line::Closed);
    }
}
