use crate::Notice;

const MOST_AT_ONCE: usize = 3;

#[derive(Clone, Debug, Default)]
pub struct Notices {
    last_id: u32,
    told: Vec<Told>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub id: u32,
    pub notice: Notice,
    pub times: u32,
    pub is_quiet: bool,
}

impl Notices {
    pub fn told(&self) -> &[Told] {
        &self.told
    }

    pub fn tell(&mut self, notice: Notice) {
        self.add(notice, false);
    }

    pub fn tell_quietly(&mut self, notice: Notice) {
        self.add(notice, true);
    }

    fn add(&mut self, notice: Notice, is_quiet: bool) {
        let known = self
            .told
            .iter()
            .position(|told| told.notice == notice)
            .map(|index| self.told.remove(index));

        self.last_id = self.last_id.wrapping_add(1);
        self.told.push(Told {
            id: self.last_id,
            notice,
            times: known.map_or(1, |known| known.times.saturating_add(1)),
            is_quiet,
        });

        let too_many = self.told.len().saturating_sub(MOST_AT_ONCE);

        self.told.drain(..too_many);
    }

    pub fn dismiss(&mut self, id: u32) {
        self.told.retain(|told| told.id != id);
    }
}

impl Told {
    pub fn count(&self) -> Option<String> {
        (self.times > 1).then(|| format!("× {}", self.times))
    }

    pub fn title(&self) -> String {
        match self.count() {
            Some(count) => format!("{} {count}", self.notice.title),
            None => self.notice.title.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn notice(title: &str) -> Notice {
        Notice {
            title: title.to_owned(),
            words: "Must home axis first".to_owned(),
        }
    }

    fn titles(notices: &Notices) -> Vec<String> {
        notices.told().iter().map(Told::title).collect()
    }

    #[test]
    fn the_same_refusal_is_counted_and_the_oldest_makes_room() {
        let mut notices = Notices::default();

        for title in ["Move X", "Pause", "Move X", "Resume", "Print"] {
            notices.tell(notice(title));
        }

        assert_eq!(titles(&notices), ["Move X × 2", "Resume", "Print"]);

        notices.dismiss(notices.told()[0].id);

        assert_eq!(titles(&notices), ["Resume", "Print"]);
    }

    #[test]
    fn news_is_told_quietly_beside_a_refusal() {
        let mut notices = Notices::default();

        notices.tell(notice("Move X"));
        notices.tell_quietly(notice("The time-lapse is ready"));

        assert!(!notices.told()[0].is_quiet);
        assert!(notices.told()[1].is_quiet);
    }

    #[test]
    fn a_refusal_told_again_is_a_new_one_to_a_screen_reader() {
        let mut notices = Notices::default();

        notices.tell(notice("Move X"));

        let first = notices.told()[0].id;

        notices.tell(notice("Move X"));

        assert_ne!(notices.told()[0].id, first);
    }
}
