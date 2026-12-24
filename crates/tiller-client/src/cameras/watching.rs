use std::time::Duration;

use super::{CameraFeed, ShownCamera};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraStand {
    #[default]
    Coming,
    Seen,
    NotComing,
    Waits,
    Unplayable,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct VideoHope {
    has_settled: bool,
    was_without: Option<bool>,
}

impl CameraStand {
    pub(super) fn words(self) -> &'static str {
        match self {
            Self::Coming => "Getting the picture",
            Self::Seen => "",
            Self::NotComing => "The picture does not come. It is tried again.",
            Self::Waits => "It waits until another camera makes room.",
            Self::Unplayable => "It cannot be played here.",
        }
    }
}

impl VideoHope {
    pub const TROUBLE_MAY_BE_OLD_FOR: Duration = Duration::from_secs(4);
    pub const MOVES_WITHIN: Duration = Duration::from_secs(25);

    pub fn settle(&mut self) {
        self.has_settled = true;
    }

    pub fn is_lost(&mut self, is_without_video: bool, is_seen: bool) -> bool {
        let is_new = self.has_settled || self.was_without == Some(false);

        self.was_without = Some(is_without_video);
        is_without_video && is_new && !is_seen
    }
}

impl ShownCamera {
    pub fn says(&self, stand: CameraStand, is_looked_at: bool) -> &str {
        match &self.feed {
            CameraFeed::Unseen { words, .. } => words,
            _ if !is_looked_at => Self::RESTS,
            _ => stand.words(),
        }
    }

    pub fn is_called(&self) -> bool {
        matches!(self.feed, CameraFeed::WebRtc { .. })
    }

    pub fn link(&self) -> Option<&str> {
        match &self.feed {
            CameraFeed::Unseen { link, .. } => link.as_deref(),
            _ => None,
        }
    }

    pub fn trouble_of_its_video(&self) -> Option<&str> {
        self.trouble.as_deref().filter(|_| self.is_without_video)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trouble_from_before_may_be_over_and_ends_the_hope_only_once_it_stays() {
        let mut hope = VideoHope::default();

        assert!(!hope.is_lost(true, false));

        hope.settle();

        assert!(hope.is_lost(true, false));
        assert!(!hope.is_lost(false, false));
    }

    #[test]
    fn trouble_that_came_while_somebody_watched_ends_the_hope_at_once_unless_a_picture_is_seen() {
        let mut hope = VideoHope::default();

        assert!(!hope.is_lost(false, false));
        assert!(hope.is_lost(true, false));

        let mut seen = VideoHope::default();

        assert!(!seen.is_lost(false, true));
        assert!(!seen.is_lost(true, true));
    }

    #[test]
    fn a_camera_says_why_it_is_not_seen_before_that_it_rests_and_that_before_how_its_picture_stands()
     {
        let [live, _, off, door] = ShownCamera::examples().try_into().unwrap();

        assert_eq!(off.says(CameraStand::Coming, false), "It is switched off.");
        assert_eq!(live.says(CameraStand::Seen, false), ShownCamera::RESTS);
        assert_eq!(live.says(CameraStand::Coming, true), "Getting the picture");
        assert_eq!(live.says(CameraStand::Seen, true), "");

        assert_eq!(live.link(), None);
        assert_eq!(door.link(), Some("http://camera.lan:8889/door"));
    }
}
