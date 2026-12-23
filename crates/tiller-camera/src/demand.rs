use std::time::Duration;

use tokio::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Pictures,
    Snapshots,
    Video,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Wanted {
    pub pictures: bool,
    pub snapshots: bool,
    pub video: bool,
}

impl Wanted {
    pub fn is_nothing(self) -> bool {
        self == Self::default()
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Interest {
    viewers: usize,
    last_left: Option<Instant>,
}

impl Interest {
    fn lasts_until(self, linger: Duration) -> Option<Instant> {
        self.last_left
            .filter(|_| self.viewers == 0)
            .map(|left| left + linger)
    }

    fn is_there(self, now: Instant, linger: Duration) -> bool {
        self.viewers > 0 || self.lasts_until(linger).is_some_and(|end| now < end)
    }
}

#[derive(Debug, Default)]
pub struct Demand {
    pictures: Interest,
    snapshots: Interest,
    video: Interest,
}

impl Demand {
    pub fn enter(&mut self, kind: Kind) {
        self.interest_in(kind).viewers += 1;
    }

    pub fn leave(&mut self, kind: Kind, now: Instant) {
        let interest = self.interest_in(kind);

        interest.viewers = interest.viewers.saturating_sub(1);
        interest.last_left = Some(now);
    }

    pub fn viewers(&self) -> usize {
        self.pictures.viewers + self.video.viewers
    }

    pub fn everybody(&self) -> usize {
        self.viewers() + self.snapshots.viewers
    }

    pub fn wanted(&self, now: Instant, linger: Duration) -> Wanted {
        Wanted {
            pictures: self.pictures.is_there(now, linger),
            snapshots: self.snapshots.is_there(now, linger),
            video: self.video.is_there(now, linger),
        }
    }

    pub fn changes_at(&self, now: Instant, linger: Duration) -> Option<Instant> {
        [self.pictures, self.snapshots, self.video]
            .into_iter()
            .filter_map(|interest| interest.lasts_until(linger))
            .filter(|end| *end > now)
            .min()
    }

    fn interest_in(&mut self, kind: Kind) -> &mut Interest {
        match kind {
            Kind::Pictures => &mut self.pictures,
            Kind::Snapshots => &mut self.snapshots,
            Kind::Video => &mut self.video,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINGER: Duration = Duration::from_secs(8);

    #[test]
    fn a_camera_is_wanted_for_a_while_after_the_last_viewer_left() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut demand = Demand::default();

        assert!(demand.wanted(start, LINGER).is_nothing());

        demand.enter(Kind::Pictures);
        demand.enter(Kind::Pictures);
        demand.leave(Kind::Pictures, after(1));

        assert!(demand.wanted(after(100), LINGER).pictures);
        assert_eq!(demand.changes_at(after(100), LINGER), None);

        demand.leave(Kind::Pictures, after(100));

        assert!(demand.wanted(after(107), LINGER).pictures);
        assert_eq!(demand.changes_at(after(107), LINGER), Some(after(108)));
        assert!(demand.wanted(after(108), LINGER).is_nothing());
        assert_eq!(demand.changes_at(after(108), LINGER), None);
    }

    #[test]
    fn somebody_who_asks_for_one_picture_after_another_is_no_viewer() {
        let start = Instant::now();
        let mut demand = Demand::default();

        demand.enter(Kind::Snapshots);
        demand.enter(Kind::Video);

        assert_eq!(demand.viewers(), 1);
        assert_eq!(demand.everybody(), 2);
        assert_eq!(
            demand.wanted(start, LINGER),
            Wanted {
                pictures: false,
                snapshots: true,
                video: true,
            }
        );
    }
}
