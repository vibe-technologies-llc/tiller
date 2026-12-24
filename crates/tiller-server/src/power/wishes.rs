use std::{collections::VecDeque, time::Duration};

use parking_lot::Mutex;
use tiller_protocol::calls::power::SwitchAction;
use tokio::{sync::Notify, time::Instant};

const MOST_THAT_WAIT: usize = 16;
const TOO_LATE_AFTER: Duration = Duration::from_secs(30);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asker {
    Macro,
    QueuedJob,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wish {
    pub action: SwitchAction,
    pub asker: Asker,
    asked_at: Instant,
}

impl Wish {
    pub fn is_too_late(&self, now: Instant) -> bool {
        now.duration_since(self.asked_at) > TOO_LATE_AFTER
    }
}

#[derive(Debug, Default)]
pub struct Wishes {
    waiting: Mutex<VecDeque<Wish>>,
    added: Notify,
}

impl Wishes {
    pub fn add(&self, action: SwitchAction, asker: Asker) {
        let mut waiting = self.waiting.lock();

        if waiting.len() == MOST_THAT_WAIT {
            waiting.pop_front();
        }

        waiting.push_back(Wish {
            action,
            asker,
            asked_at: Instant::now(),
        });
        self.added.notify_one();
    }

    pub async fn next(&self) -> Wish {
        loop {
            let next = self.waiting.lock().pop_front();

            if let Some(wish) = next {
                return wish;
            }

            self.added.notified().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn wishes_are_taken_up_in_the_order_they_came_and_never_late() {
        let wishes = Wishes::default();

        wishes.add(SwitchAction::On, Asker::Macro);
        wishes.add(SwitchAction::Off, Asker::Macro);

        let first = wishes.next().await;
        let second = wishes.next().await;
        let now = Instant::now();

        assert_eq!(
            [first.action, second.action],
            [SwitchAction::On, SwitchAction::Off]
        );
        assert!(!first.is_too_late(now));
        assert!(first.is_too_late(now + Duration::from_secs(31)));
    }
}
