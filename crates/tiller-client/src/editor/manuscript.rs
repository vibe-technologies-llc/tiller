use std::{collections::VecDeque, mem, ops::Range};

use super::{caret::Caret, text::Text};

const COST_OF_A_STEP: usize = 256;

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Revision(u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Swap {
    pub range: Range<usize>,
    pub text: Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hand {
    Types { begins_a_word: bool },
    RemovesBefore,
    RemovesAfter,
    Composes,
    DoesOneThing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moved {
    pub at: usize,
    pub gone: usize,
    pub came: usize,
}

#[derive(Debug)]
struct Step {
    back: Vec<Swap>,
    caret: Caret,
    revision: Revision,
}

#[derive(Debug, Default)]
pub struct Manuscript {
    text: Text,
    caret: Caret,
    done: VecDeque<Step>,
    undone: Vec<Step>,
    room_to_undo: usize,
    revision: Revision,
    last_revision: u64,
    saved: Revision,
    open: Option<Hand>,
    moved: Vec<Moved>,
}

impl Moved {
    pub fn carry(self, range: &Range<usize>) -> Option<Range<usize>> {
        let end = self.at + self.gone;

        if end <= range.start {
            let along = |place: usize| place - self.gone + self.came;

            Some(along(range.start)..along(range.end))
        } else if range.end <= self.at {
            Some(range.clone())
        } else {
            None
        }
    }

    pub fn widen(self, range: &Range<usize>) -> Range<usize> {
        let end = self.at + self.gone;
        let along = |place: usize| (place.max(end) - self.gone) + self.came;

        if range.end < self.at {
            range.clone()
        } else if end < range.start {
            along(range.start)..along(range.end)
        } else {
            range.start.min(self.at)..along(range.end)
        }
    }
}

impl Step {
    fn cost(&self) -> usize {
        self.back
            .iter()
            .map(|swap| swap.text.len() + COST_OF_A_STEP)
            .sum()
    }
}

impl Manuscript {
    pub fn with_room_to_undo(room_to_undo: usize) -> Self {
        Self {
            room_to_undo,
            ..Self::default()
        }
    }

    pub fn text(&self) -> &Text {
        &self.text
    }

    pub fn caret(&self) -> Caret {
        self.caret
    }

    pub fn revision(&self) -> Revision {
        self.revision
    }

    pub fn is_saved(&self) -> bool {
        self.revision == self.saved
    }

    pub fn was_saved_as(&mut self, revision: Revision) {
        self.saved = revision;
        self.open = None;
    }

    pub fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    pub fn arrive(&mut self, bytes: &[u8]) {
        self.text.push(bytes);
    }

    pub fn place(&mut self, caret: Caret) {
        self.caret = caret;
        self.open = None;
    }

    pub fn end_the_group(&mut self) {
        self.open = None;
    }

    pub fn take_moved(&mut self) -> Vec<Moved> {
        mem::take(&mut self.moved)
    }

    pub fn swap(&mut self, swap: Swap, hand: Hand, caret: Caret) {
        self.swap_all(vec![swap], hand, caret);
    }

    pub fn swap_all(&mut self, swaps: Vec<Swap>, hand: Hand, caret: Caret) {
        let changes_nothing = swaps
            .iter()
            .all(|swap| swap.range.is_empty() && swap.text.is_empty());

        if changes_nothing {
            self.caret = caret;
            return;
        }

        let before = Step {
            caret: self.caret,
            revision: self.revision,
            back: Vec::new(),
        };
        let goes_on = self.open.is_some_and(|open| goes_on(open, hand));

        let back = self.exchange(swaps);

        self.caret = caret;
        self.undone.clear();
        self.last_revision += 1;
        self.revision = Revision(self.last_revision);

        let is_taken_in = goes_on
            && self
                .done
                .back_mut()
                .is_some_and(|step| took_in(step, &back, hand));

        if !is_taken_in {
            self.done.push_back(Step { back, ..before });
            self.forget_what_is_too_much();
        }

        self.open = (hand != Hand::DoesOneThing).then_some(hand);
    }

    pub fn undo(&mut self) -> bool {
        let Some(step) = self.done.pop_back() else {
            return false;
        };

        let undone = self.step(step);

        self.undone.push(undone);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(step) = self.undone.pop() else {
            return false;
        };

        let done = self.step(step);

        self.done.push_back(done);
        true
    }

    fn step(&mut self, step: Step) -> Step {
        let taken = Step {
            back: self.exchange(step.back),
            caret: self.caret,
            revision: self.revision,
        };

        self.caret = step.caret;
        self.revision = step.revision;
        self.open = None;
        taken
    }

    fn exchange(&mut self, swaps: Vec<Swap>) -> Vec<Swap> {
        let came: Vec<_> = swaps.iter().map(|swap| swap.text.len()).collect();

        let mut back: Vec<Swap> = swaps
            .into_iter()
            .rev()
            .map(|swap| {
                self.moved.push(Moved {
                    at: swap.range.start,
                    gone: swap.range.len(),
                    came: swap.text.len(),
                });

                Swap {
                    text: self.text.replace(swap.range.clone(), &swap.text),
                    range: swap.range,
                }
            })
            .collect();

        back.reverse();

        let mut grown = 0;
        let mut shrunk = 0;

        for (swap, came) in back.iter_mut().zip(came) {
            let start = swap.range.start + grown - shrunk;

            grown += came;
            shrunk += swap.range.len();
            swap.range = start..start + came;
        }

        back
    }

    fn forget_what_is_too_much(&mut self) {
        let mut cost: usize = self.done.iter().map(Step::cost).sum();

        while cost > self.room_to_undo && self.done.len() > 1 {
            cost -= self.done.pop_front().map_or(0, |step| step.cost());
        }
    }
}

fn goes_on(open: Hand, hand: Hand) -> bool {
    match hand {
        Hand::Types { begins_a_word } => matches!(open, Hand::Types { .. }) && !begins_a_word,
        Hand::DoesOneThing => false,
        _ => open == hand,
    }
}

fn took_in(step: &mut Step, back: &[Swap], hand: Hand) -> bool {
    let ([before], [now]) = (step.back.as_mut_slice(), back) else {
        return false;
    };

    match hand {
        Hand::Types { .. } if now.text.is_empty() && now.range.start == before.range.end => {
            before.range.end = now.range.end;
        }

        Hand::RemovesBefore if before.range.is_empty() && now.range.is_empty() => {
            if now.range.start + now.text.len() != before.range.start {
                return false;
            }

            before.range = now.range.clone();
            before.text = now.text.clone().followed_by(&before.text);
        }

        Hand::RemovesAfter if before.range.is_empty() && now.range == before.range => {
            before.text = mem::take(&mut before.text).followed_by(&now.text);
        }

        Hand::Composes
            if now.range.start == before.range.start && now.text.len() == before.range.len() =>
        {
            before.range.end = now.range.end;
        }

        _ => return false,
    }

    true
}
