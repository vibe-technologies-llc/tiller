use std::time::Instant;

use parking_lot::{Condvar, Mutex};

#[derive(Default)]
pub struct Stir {
    seen: Mutex<Seen>,
    stirred: Condvar,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Seen {
    news: u64,
    closings: u64,
    is_over: bool,
}

impl Stir {
    pub fn news(&self) {
        self.change(|seen| seen.news += 1);
    }

    pub fn closing(&self) {
        self.change(|seen| seen.closings += 1);
    }

    pub fn over(&self) {
        self.change(|seen| seen.is_over = true);
    }

    pub fn wait_for<T>(&self, until: Instant, mut look: impl FnMut() -> Option<T>) -> Option<T> {
        let closings = self.seen.lock().closings;

        loop {
            let before = *self.seen.lock();

            if before.is_over || before.closings != closings {
                return None;
            }

            if let Some(found) = look() {
                return Some(found);
            }

            if Instant::now() >= until {
                return None;
            }

            let mut seen = self.seen.lock();

            while *seen == before {
                if self.stirred.wait_until(&mut seen, until).timed_out() {
                    return None;
                }
            }
        }
    }

    fn change(&self, change: impl FnOnce(&mut Seen)) {
        change(&mut self.seen.lock());
        self.stirred.notify_all();
    }
}
