use std::time::{Duration, Instant};

const LONGER_THAN_ANY_KEY_WAITS_TO_REPEAT: Duration = Duration::from_secs(5);
const BETWEEN_A_FALSE_RELEASE_AND_ITS_REPEAT: Duration = Duration::from_millis(30);

#[derive(Default)]
pub struct Pressed {
    down: Option<String>,
    spent: Option<Spent>,
}

struct Spent {
    key: String,
    heard: Instant,
    let_go: Option<Instant>,
}

impl Spent {
    fn is_still_down(&self, now: Instant) -> bool {
        match self.let_go {
            Some(let_go) => now.duration_since(let_go) < BETWEEN_A_FALSE_RELEASE_AND_ITS_REPEAT,
            None => now.duration_since(self.heard) < LONGER_THAN_ANY_KEY_WAITS_TO_REPEAT,
        }
    }
}

impl Pressed {
    pub fn goes_down(&mut self, key: &str, now: Instant) -> bool {
        if let Some(spent) = &mut self.spent
            && spent.key == key
            && spent.is_still_down(now)
        {
            spent.heard = now;
            spent.let_go = None;
            return true;
        }

        self.spent = None;
        self.down = Some(key.to_owned());
        false
    }

    pub fn goes_up(&mut self, key: &str, now: Instant) {
        self.down.take_if(|down| down == key);

        if let Some(spent) = self.spent.as_mut().filter(|spent| spent.key == key) {
            spent.let_go = Some(now);
        }
    }

    pub fn spend(&mut self, now: Instant) {
        if let Some(key) = self.down.clone() {
            self.spent = Some(Spent {
                key,
                heard: now,
                let_go: None,
            });
        }
    }

    pub fn is_spent(&self, key: &str) -> bool {
        self.spent.as_ref().is_some_and(|spent| spent.key == key)
    }

    pub fn forget(&mut self) {
        *self = Self::default();
    }
}
