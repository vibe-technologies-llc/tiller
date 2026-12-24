use std::time::Duration;

use thiserror::Error;

use super::Onlooker;

const LONGEST_REST: Duration = Duration::from_secs(30);
const RETURNS_BEFORE_THE_NEXT_BEST: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum WebRtcTrouble {
    #[error("Its streamer does not answer.")]
    Unanswered,
    #[error("Its streamer cannot be reached or does not give it.")]
    Refused,
    #[error("Its streamer answered in a way that is not understood here.")]
    NotUnderstood,
    #[error("Its video finds no way here, which is usual away from home.")]
    NoWayThrough,
    #[error("Its streamer sends no picture.")]
    NoPicture,
    #[error("{}", Onlooker::UNKNOWN_VIDEO)]
    UnknownVideo,
    #[error("Its video broke off.")]
    BrokenOff,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WebRtcNext {
    TryAgainIn(Duration),
    GiveUp,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WebRtcHope {
    was_seen: bool,
    failures: u32,
}

impl WebRtcTrouble {
    fn stays(self) -> bool {
        matches!(self, Self::NoWayThrough | Self::UnknownVideo)
    }
}

impl WebRtcHope {
    pub const KNOWS_ITS_ADDRESSES_WITHIN: Duration = Duration::from_secs(1);
    pub const ANSWERS_WITHIN: Duration = Duration::from_secs(8);
    pub const CONNECTS_WITHIN: Duration = Duration::from_secs(5);
    pub const SHOWS_WITHIN: Duration = Duration::from_secs(10);
    pub const FALLS_SILENT_FOR: Duration = Duration::from_secs(10);

    pub fn is_seen(&mut self) {
        self.was_seen = true;
        self.failures = 0;
    }

    pub fn after(&mut self, trouble: WebRtcTrouble, has_next_best: bool) -> WebRtcNext {
        self.failures += 1;

        let is_over = if self.was_seen {
            has_next_best && self.failures > RETURNS_BEFORE_THE_NEXT_BEST
        } else {
            has_next_best || trouble.stays()
        };

        if is_over {
            WebRtcNext::GiveUp
        } else {
            let rest = Duration::from_secs(1 << (self.failures - 1).min(5));

            WebRtcNext::TryAgainIn(rest.min(LONGEST_REST))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn again(seconds: u64) -> WebRtcNext {
        WebRtcNext::TryAgainIn(Duration::from_secs(seconds))
    }

    #[test]
    fn a_camera_never_seen_gives_way_at_once_to_the_next_best() {
        for trouble in [WebRtcTrouble::NoWayThrough, WebRtcTrouble::Unanswered] {
            assert_eq!(
                WebRtcHope::default().after(trouble, true),
                WebRtcNext::GiveUp
            );
        }
    }

    #[test]
    fn without_a_next_best_only_what_stays_ends_the_hope() {
        let mut hope = WebRtcHope::default();
        let waits = [1, 2, 4, 8, 16, 30, 30];

        for wait in waits {
            assert_eq!(hope.after(WebRtcTrouble::Refused, false), again(wait));
        }

        assert_eq!(
            hope.after(WebRtcTrouble::UnknownVideo, false),
            WebRtcNext::GiveUp
        );
    }

    #[test]
    fn a_camera_that_was_seen_comes_back_and_gives_way_only_when_it_stays_away() {
        let mut hope = WebRtcHope::default();

        hope.is_seen();

        assert_eq!(hope.after(WebRtcTrouble::BrokenOff, true), again(1));
        assert_eq!(hope.after(WebRtcTrouble::NoWayThrough, true), again(2));

        hope.is_seen();

        for wait in [1, 2, 4] {
            assert_eq!(hope.after(WebRtcTrouble::Unanswered, true), again(wait));
        }

        assert_eq!(
            hope.after(WebRtcTrouble::Unanswered, true),
            WebRtcNext::GiveUp
        );
    }
}
