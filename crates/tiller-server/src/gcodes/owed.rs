use std::collections::VecDeque;

use tiller_files::RelativePath;
use tiller_protocol::calls::files::FileAction;
use tokio::time::Instant;

const MOST: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Debt {
    Reading(RelativePath),
    Forgetting(String),
    Carrying {
        from: RelativePath,
        to: Option<RelativePath>,
        action: FileAction,
    },
    LookingOver,
}

#[derive(Debug, Default)]
pub struct Owed {
    debts: VecDeque<Debt>,
    must_look_over: bool,
    not_before: Option<Instant>,
}

impl Owed {
    pub fn add(&mut self, debt: Debt, not_before: Instant) {
        self.not_before.get_or_insert(not_before);

        if debt == Debt::LookingOver || self.debts.len() == MOST {
            self.must_look_over |= !self.debts.contains(&debt);
        } else if !self.debts.contains(&debt) {
            self.debts.push_back(debt);
        }
    }

    pub fn next(&mut self, now: Instant) -> Option<Debt> {
        if self.not_before.is_some_and(|moment| now < moment) {
            return None;
        }

        self.not_before = None;

        self.debts
            .pop_front()
            .or_else(|| std::mem::take(&mut self.must_look_over).then_some(Debt::LookingOver))
    }

    pub fn is_anything(&self) -> bool {
        self.must_look_over || !self.debts.is_empty()
    }

    pub fn due_at(&self) -> Option<Instant> {
        self.not_before
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const LATER: Duration = Duration::from_secs(10);

    fn reading(number: usize) -> Debt {
        Debt::Reading(RelativePath::parse(&format!("{number}.gcode")).unwrap())
    }

    #[test]
    fn what_is_owed_waits_and_one_more_fault_makes_the_rest_wait_too() {
        let now = Instant::now();
        let mut owed = Owed::default();

        owed.add(reading(1), now + LATER);
        owed.add(reading(2), now + LATER * 2);
        owed.add(reading(1), now + LATER * 2);

        assert_eq!(owed.due_at(), Some(now + LATER));
        assert_eq!(owed.next(now), None);
        assert_eq!(owed.next(now + LATER), Some(reading(1)));

        owed.add(reading(1), now + LATER * 2);

        assert_eq!(owed.next(now + LATER), None);
        assert_eq!(owed.next(now + LATER * 2), Some(reading(2)));
        assert_eq!(owed.next(now + LATER * 2), Some(reading(1)));
        assert_eq!(owed.next(now + LATER * 2), None);
        assert_eq!(owed.due_at(), None);
        assert!(!owed.is_anything());
    }

    #[test]
    fn more_than_can_be_remembered_is_looked_for_once_the_rest_is_done() {
        let now = Instant::now();
        let mut owed = Owed::default();

        for number in 0..MOST * 2 {
            owed.add(reading(number), now);
        }

        let paid = std::iter::from_fn(|| owed.next(now)).collect::<Vec<_>>();

        assert_eq!(paid.len(), MOST + 1);
        assert_eq!(paid[MOST - 1], reading(MOST - 1));
        assert_eq!(paid[MOST], Debt::LookingOver);
        assert!(!owed.is_anything());
    }
}
