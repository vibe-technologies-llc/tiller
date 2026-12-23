use std::{
    panic::{AssertUnwindSafe, catch_unwind},
    thread::{self, ThreadId},
    time::Instant,
};

use parking_lot::{Condvar, Mutex};

#[derive(Default)]
pub struct Bell {
    state: Mutex<State>,
    stirred: Condvar,
}

#[derive(Default)]
struct State {
    stage: Stage,
    is_nudged: bool,
    is_anew: bool,
    ringing: Option<ThreadId>,
    rings: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Shut,
    Open,
    Over,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Woken {
    Anew,
    Again,
}

impl Bell {
    pub fn open(&self) {
        let mut state = self.state.lock();

        state.stage = Stage::Open;
        state.is_anew = true;
        drop(state);
        self.stirred.notify_all();
    }

    pub fn shut(&self) {
        self.state.lock().stage = Stage::Shut;
    }

    pub fn end(&self) {
        let mut state = self.state.lock();

        state.stage = Stage::Over;
        drop(state);
        self.stirred.notify_all();
    }

    pub fn nudge(&self) {
        self.state.lock().is_nudged = true;
        self.stirred.notify_all();
    }

    pub fn wait(&self, look_again: Option<Instant>) -> Option<Woken> {
        let mut state = self.state.lock();

        loop {
            let is_open = match state.stage {
                Stage::Over => return None,
                Stage::Open => true,
                Stage::Shut => false,
            };
            let is_due = look_again.is_some_and(|moment| moment <= Instant::now());

            if is_open && (state.is_anew || state.is_nudged || is_due) {
                let is_anew = std::mem::take(&mut state.is_anew);

                state.is_nudged = false;

                return Some(if is_anew { Woken::Anew } else { Woken::Again });
            }

            match look_again.filter(|_| is_open) {
                Some(moment) => {
                    self.stirred.wait_until(&mut state, moment);
                }

                None => self.stirred.wait(&mut state),
            }
        }
    }

    pub fn ring(&self, call: impl FnOnce()) {
        let mut state = self.state.lock();

        if state.stage != Stage::Open {
            return;
        }

        state.ringing = Some(thread::current().id());
        state.rings += 1;
        drop(state);

        let _a_panic_is_the_front_ends_own = catch_unwind(AssertUnwindSafe(call));

        self.state.lock().ringing = None;
        self.stirred.notify_all();
    }

    pub fn wait_until_silent(&self) {
        let mut state = self.state.lock();

        let ring = state.rings;

        while state.rings == ring
            && state
                .ringing
                .is_some_and(|ringer| ringer != thread::current().id())
        {
            self.stirred.wait(&mut state);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Duration};

    use super::*;

    const SOON: Duration = Duration::from_millis(20);

    #[test]
    fn a_shut_bell_does_not_ring_and_what_happened_meanwhile_is_told_anew() {
        let bell = Bell::default();

        bell.open();

        assert_eq!(bell.wait(None), Some(Woken::Anew));

        bell.shut();
        bell.nudge();
        bell.ring(|| panic!("nobody is to be called"));
        bell.open();

        assert_eq!(bell.wait(None), Some(Woken::Anew));
        assert_eq!(bell.wait(Some(Instant::now() + SOON)), Some(Woken::Again));

        bell.end();

        assert_eq!(bell.wait(None), None);
    }

    #[test]
    fn a_call_that_is_under_way_is_waited_for_but_never_by_itself() {
        let bell = Bell::default();
        let (told, begun) = mpsc::channel();

        bell.open();

        thread::scope(|scope| {
            scope.spawn(|| {
                bell.ring(|| {
                    bell.shut();
                    bell.wait_until_silent();
                    told.send(()).unwrap();
                    thread::sleep(SOON);
                });
            });

            begun.recv().unwrap();
            bell.wait_until_silent();

            assert_eq!(bell.state.lock().ringing, None);
        });
    }

    #[test]
    fn a_call_that_panics_ends_like_any_other() {
        let bell = Bell::default();

        bell.open();
        bell.ring(|| panic!("the front end is broken"));
        bell.wait_until_silent();
        bell.nudge();

        assert_eq!(bell.wait(None), Some(Woken::Anew));
    }
}
