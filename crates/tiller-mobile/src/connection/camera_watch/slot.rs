use std::{
    mem,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::atomic::{AtomicU32, Ordering},
    time::Instant,
};

use parking_lot::{Condvar, Mutex};

use crate::{PrinterCameraListener, ShownCameraPicture, ShownCameraWatch};

pub enum Ending {
    UnknownVideo,
    Silent,
    Broken,
}

pub struct Slot {
    state: Mutex<State>,
    stirred: Condvar,
    listener: Box<dyn PrinterCameraListener>,
    largest_side: AtomicU32,
}

#[derive(Default)]
struct Following {
    is_wanted: bool,
    has_thread: bool,
    is_stirred: bool,
    is_begun_anew: bool,
}

#[derive(Default)]
struct State {
    following: Following,
    is_told: bool,
    generation: u64,
    newest: Option<ShownCameraPicture>,
    has_seen: bool,
    ending: Option<Ending>,
    shown: ShownCameraWatch,
}

impl Slot {
    pub fn new(listener: Box<dyn PrinterCameraListener>) -> Self {
        Self {
            state: Mutex::default(),
            stirred: Condvar::new(),
            listener,
            largest_side: AtomicU32::default(),
        }
    }

    pub fn largest_side(&self) -> u32 {
        self.largest_side.load(Ordering::Relaxed)
    }

    pub fn want_sides_of(&self, largest_side: u32) {
        self.largest_side.store(largest_side, Ordering::Relaxed);
    }

    pub fn begins(&self) -> bool {
        let mut state = self.state.lock();

        let was_wanted = mem::replace(&mut state.following.is_wanted, true);
        let had_a_thread = mem::replace(&mut state.following.has_thread, true);

        if had_a_thread && !was_wanted {
            state.following.is_begun_anew = true;
            state.following.is_stirred = true;
            self.stirred.notify_all();
        }

        !had_a_thread
    }

    pub fn take_the_new_beginning(&self) -> bool {
        mem::take(&mut self.state.lock().following.is_begun_anew)
    }

    pub fn has_no_thread(&self) {
        self.state.lock().following.has_thread = false;
    }

    pub fn stop(&self) {
        let mut state = self.state.lock();

        state.following.is_wanted = false;
        state.newest = None;
        state.has_seen = false;
        state.generation += 1;
        state.ending = None;
        state.shown = ShownCameraWatch::default();
        state.following.is_stirred = true;
        drop(state);
        self.stirred.notify_all();
    }

    pub fn stays_wanted(&self) -> bool {
        let mut state = self.state.lock();

        if !state.following.is_wanted {
            state.following.has_thread = false;
            state.following.is_begun_anew = false;
        }

        state.following.is_wanted
    }

    pub fn stir(&self) {
        self.state.lock().following.is_stirred = true;
        self.stirred.notify_all();
    }

    pub fn wait(&self, until: Option<Instant>) {
        let mut state = self.state.lock();

        while !state.following.is_stirred {
            match until {
                Some(moment) => {
                    if self.stirred.wait_until(&mut state, moment).timed_out() {
                        break;
                    }
                }

                None => self.stirred.wait(&mut state),
            }
        }

        state.following.is_stirred = false;
    }

    pub fn take_down(&self) -> u64 {
        let mut state = self.state.lock();

        state.generation += 1;
        state.newest = None;
        state.has_seen = false;
        state.ending = None;
        state.generation
    }

    pub fn has_seen(&self) -> bool {
        self.state.lock().has_seen
    }

    pub fn take_the_ending(&self) -> Option<Ending> {
        self.state.lock().ending.take()
    }

    pub fn has_ended(&self, generation: u64, ending: Ending) {
        let mut state = self.state.lock();

        if state.generation != generation {
            return;
        }

        state.ending = Some(ending);
        state.following.is_stirred = true;
        drop(state);
        self.stirred.notify_all();
    }

    pub fn show_picture(&self, generation: u64, picture: ShownCameraPicture) -> bool {
        let mut state = self.state.lock();

        if state.generation != generation {
            return false;
        }

        state.newest = Some(picture);

        if !state.has_seen {
            state.has_seen = true;
            state.following.is_stirred = true;
            self.stirred.notify_all();
        }

        self.tell(state);
        true
    }

    pub fn show_state(&self, shown: ShownCameraWatch) {
        let mut state = self.state.lock();

        if !state.following.is_wanted || state.shown == shown {
            return;
        }

        state.shown = shown;
        self.tell(state);
    }

    pub fn take_the_picture(&self) -> Option<ShownCameraPicture> {
        let mut state = self.state.lock();

        state.is_told = false;
        state.newest.take()
    }

    pub fn state(&self) -> ShownCameraWatch {
        self.state.lock().shown.clone()
    }

    fn tell(&self, mut state: parking_lot::MutexGuard<'_, State>) {
        if state.is_told || !state.following.is_wanted {
            return;
        }

        state.is_told = true;
        drop(state);

        let _a_panic_is_the_front_ends_own =
            catch_unwind(AssertUnwindSafe(|| self.listener.newer()));
    }
}
