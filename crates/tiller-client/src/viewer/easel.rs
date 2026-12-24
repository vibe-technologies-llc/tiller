use std::time::Duration;

use super::ViewerScene;

#[derive(Debug, Default)]
pub struct Easel {
    wanted: Option<ViewerScene>,
    since: Duration,
    shown: Option<(ViewerScene, bool)>,
}

#[derive(Debug, PartialEq)]
pub enum PaintingDue {
    Nothing,
    At(Duration),
    Quick(ViewerScene),
    Whole(ViewerScene),
}

impl Easel {
    const RESTS_FOR: Duration = Duration::from_millis(160);

    pub fn put_up(&mut self, scene: Option<ViewerScene>, now: Duration) -> bool {
        if self.wanted == scene {
            return false;
        }

        self.wanted = scene;
        self.since = now;
        true
    }

    pub fn due(&self, now: Duration) -> PaintingDue {
        let Some(wanted) = &self.wanted else {
            return PaintingDue::Nothing;
        };
        let is_quick = match &self.shown {
            Some((shown, is_quick)) if shown == wanted => Some(*is_quick),
            _ => None,
        };
        let rested_at = self.since + Self::RESTS_FOR;

        match is_quick {
            Some(false) => PaintingDue::Nothing,
            None if self.is_led_by_hand() => PaintingDue::Quick(wanted.clone()),
            Some(true) if now < rested_at => PaintingDue::At(rested_at),
            _ => PaintingDue::Whole(wanted.clone()),
        }
    }

    pub fn shows(&mut self, scene: ViewerScene, is_quick: bool) {
        self.shown = Some((scene, is_quick));
    }

    pub fn is_to_be_dropped(&self, scene: &ViewerScene, is_quick: bool) -> bool {
        match &self.wanted {
            None => true,
            Some(wanted) => !is_quick && wanted.is_led_by_hand && wanted != scene,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.wanted.is_none()
    }

    fn is_led_by_hand(&self) -> bool {
        let has_the_ground = self.wanted.as_ref().zip(self.shown.as_ref()).is_some_and(
            |(wanted, (shown, is_quick))| !is_quick && wanted.has_the_ground_of(shown),
        );

        !has_the_ground
            && self
                .wanted
                .as_ref()
                .is_some_and(|wanted| wanted.is_led_by_hand)
    }
}
