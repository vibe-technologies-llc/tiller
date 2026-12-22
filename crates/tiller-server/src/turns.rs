use std::{collections::VecDeque, sync::Arc};

use parking_lot::Mutex;
use tokio::sync::oneshot::{Sender, channel};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Urgency {
    SomeoneWaits,
    Whenever,
}

#[derive(Clone, Debug)]
pub struct Turns(Arc<Mutex<Line>>);

#[derive(Debug)]
struct Line {
    free: usize,
    longest: usize,
    newest_last: Vec<Sender<Turn>>,
    whenever: VecDeque<Sender<Turn>>,
}

#[derive(Debug)]
#[must_use = "the turn is over once it is dropped"]
pub struct Turn(Option<Turns>);

impl Turns {
    pub fn new(at_once: usize, longest: usize) -> Self {
        Self(Arc::new(Mutex::new(Line {
            free: at_once,
            longest,
            newest_last: Vec::new(),
            whenever: VecDeque::new(),
        })))
    }

    pub async fn take(&self, urgency: Urgency) -> Option<Turn> {
        let waiting = {
            let mut line = self.0.lock();

            if line.free > 0 {
                line.free -= 1;

                return Some(Turn(Some(self.clone())));
            }

            line.newest_last.retain(|waiting| !waiting.is_closed());
            line.whenever.retain(|waiting| !waiting.is_closed());

            if line.newest_last.len() + line.whenever.len() >= line.longest {
                return None;
            }

            let (called, waiting) = channel();

            match urgency {
                Urgency::SomeoneWaits => line.newest_last.push(called),
                Urgency::Whenever => line.whenever.push_back(called),
            }

            waiting
        };

        waiting.await.ok()
    }

    fn next(&self) -> Option<Sender<Turn>> {
        let mut line = self.0.lock();

        let next = line.newest_last.pop().or_else(|| line.whenever.pop_front());

        if next.is_none() {
            line.free += 1;
        }

        next
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        let Some(turns) = self.0.take() else {
            return;
        };

        while let Some(next) = turns.next() {
            match next.send(Self(Some(turns.clone()))) {
                Ok(()) => return,
                Err(mut nobody_waits) => nobody_waits.0 = None,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use futures_util::{FutureExt as _, future::BoxFuture};

    use super::*;

    fn wait(turns: &Turns, urgency: Urgency) -> BoxFuture<'static, Option<Turn>> {
        let turns = turns.clone();
        let mut waiting = async move { turns.take(urgency).await }.boxed();

        assert!(waiting.as_mut().now_or_never().is_none());

        waiting
    }

    #[test]
    fn the_newest_goes_first_and_what_nobody_waits_for_last() {
        let turns = Turns::new(1, 10);
        let turn = turns.take(Urgency::Whenever).now_or_never().flatten();

        let whenever = wait(&turns, Urgency::Whenever);
        let older = wait(&turns, Urgency::SomeoneWaits);
        let left = wait(&turns, Urgency::SomeoneWaits);
        let newer = wait(&turns, Urgency::SomeoneWaits);

        drop(left);
        drop(turn);

        for next in [newer, older, whenever] {
            assert!(next.now_or_never().flatten().is_some());
        }

        assert_eq!(turns.0.lock().free, 1);
    }

    #[test]
    fn a_line_that_is_too_long_turns_the_next_away() {
        let turns = Turns::new(1, 1);
        let turn = turns.take(Urgency::Whenever).now_or_never().flatten();

        let waiting = wait(&turns, Urgency::SomeoneWaits);

        assert!(matches!(
            turns.take(Urgency::SomeoneWaits).now_or_never(),
            Some(None)
        ));

        drop(waiting);

        let next = wait(&turns, Urgency::SomeoneWaits);

        drop(turn);

        assert!(next.now_or_never().flatten().is_some());
    }
}
