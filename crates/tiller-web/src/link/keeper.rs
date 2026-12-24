use std::time::Duration;

use tiller_client::Backoff;

use crate::error::LinkError;

const CONNECTING: Duration = Duration::from_secs(10);
const FIRST_WAIT: Duration = Duration::from_millis(500);
const LONGEST_WAIT: Duration = Duration::from_secs(15);
const SETTLED_AFTER: Duration = Duration::from_secs(10);
const QUIET: Duration = Duration::from_secs(4);
const ANSWER: Duration = Duration::from_secs(8);
const ANSWER_WHEN_DOUBTED: Duration = Duration::from_secs(3);
const UNSENT: Duration = Duration::from_secs(12);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Connecting { after: Option<LinkError> },
    Connected,
    Waiting { problem: LinkError, until: Duration },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Duty {
    Connect,
    Probe,
    GiveUp(LinkError),
}

#[derive(Debug)]
pub struct Keeper {
    stage: Stage,
    backoff: Backoff,
    last_problem: Option<LinkError>,
}

#[derive(Clone, Copy, Debug)]
enum Stage {
    Waiting {
        until: Duration,
    },
    Opening {
        give_up_at: Duration,
    },
    Open {
        since: Duration,
        proof: Proof,
        unsent_since: Option<Duration>,
    },
}

#[derive(Clone, Copy, Debug)]
enum Proof {
    AskAt(Duration),
    AnswerBy(Duration),
}

impl Keeper {
    pub fn new() -> Self {
        Self {
            stage: Stage::Waiting {
                until: Duration::ZERO,
            },
            backoff: Backoff::new(FIRST_WAIT, LONGEST_WAIT),
            last_problem: None,
        }
    }

    pub fn standing(&self) -> Standing {
        match (self.stage, self.last_problem) {
            (Stage::Open { .. }, _) => Standing::Connected,
            (Stage::Waiting { until }, Some(problem)) => Standing::Waiting { problem, until },

            (Stage::Waiting { .. } | Stage::Opening { .. }, after) => {
                Standing::Connecting { after }
            }
        }
    }

    pub fn take_duty(&mut self, now: Duration) -> Option<Duty> {
        match &mut self.stage {
            Stage::Waiting { until } if now >= *until => {
                self.stage = Stage::Opening {
                    give_up_at: now + CONNECTING,
                };

                Some(Duty::Connect)
            }

            Stage::Opening { give_up_at } if now >= *give_up_at => {
                Some(Duty::GiveUp(LinkError::TimedOut))
            }

            Stage::Open {
                unsent_since: Some(since),
                ..
            } if now >= *since + UNSENT => Some(Duty::GiveUp(LinkError::NotReading)),

            Stage::Open { proof, .. } => match *proof {
                Proof::AskAt(at) if now >= at => {
                    *proof = Proof::AnswerBy(now + ANSWER);

                    Some(Duty::Probe)
                }

                Proof::AnswerBy(at) if now >= at => Some(Duty::GiveUp(LinkError::Silent)),
                Proof::AskAt(_) | Proof::AnswerBy(_) => None,
            },

            Stage::Waiting { .. } | Stage::Opening { .. } => None,
        }
    }

    pub fn next_duty(&self) -> Duration {
        match self.stage {
            Stage::Waiting { until } => until,
            Stage::Opening { give_up_at } => give_up_at,

            Stage::Open {
                proof: Proof::AskAt(at) | Proof::AnswerBy(at),
                unsent_since,
                ..
            } => unsent_since.map_or(at, |since| at.min(since + UNSENT)),
        }
    }

    pub fn opened(&mut self, now: Duration) {
        self.last_problem = None;
        self.stage = Stage::Open {
            since: now,
            proof: Proof::AskAt(now + QUIET),
            unsent_since: None,
        };
    }

    pub fn heard(&mut self, now: Duration) {
        if let Stage::Open { proof, .. } = &mut self.stage {
            *proof = Proof::AskAt(now + QUIET);
        }
    }

    pub fn wrote(&mut self, now: Duration, is_all_gone: bool) {
        if let Stage::Open { unsent_since, .. } = &mut self.stage {
            *unsent_since = match *unsent_since {
                _ if is_all_gone => None,
                Some(since) => Some(since),
                None => Some(now),
            };
        }
    }

    pub fn start_over(&mut self) {
        self.backoff.reset();
        self.last_problem = None;
        self.stage = Stage::Waiting {
            until: Duration::ZERO,
        };
    }

    pub fn ended(&mut self, now: Duration, problem: LinkError, roll: u32) {
        if let Stage::Open { since, .. } = self.stage
            && now >= since + SETTLED_AFTER
        {
            self.backoff.reset();
        }

        self.last_problem = Some(problem);
        self.stage = Stage::Waiting {
            until: now + self.backoff.wait(roll),
        };
    }

    pub fn explained(&mut self, problem: LinkError) {
        if !matches!(self.stage, Stage::Open { .. }) && self.last_problem.is_some() {
            self.last_problem = Some(problem);
        }
    }

    pub fn is_settled(&self, now: Duration) -> bool {
        matches!(self.stage, Stage::Open { since, .. } if now >= since + SETTLED_AFTER)
    }

    pub fn doubted(&mut self, now: Duration) -> Option<Duty> {
        match &mut self.stage {
            Stage::Waiting { until } => {
                *until = now;
                self.backoff.reset();

                None
            }

            Stage::Open { proof, .. } => {
                let answer_by = now + ANSWER_WHEN_DOUBTED;

                *proof = Proof::AnswerBy(match *proof {
                    Proof::AnswerBy(at) => at.min(answer_by),
                    Proof::AskAt(_) => answer_by,
                });

                Some(Duty::Probe)
            }

            Stage::Opening { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Duration = Duration::from_secs(100);

    fn after(seconds: u64) -> Duration {
        START + Duration::from_secs(seconds)
    }

    fn connected() -> Keeper {
        let mut keeper = Keeper::new();

        assert_eq!(keeper.take_duty(START), Some(Duty::Connect));

        keeper.opened(START);
        keeper
    }

    fn wait_after_failing(keeper: &mut Keeper, now: Duration) -> Duration {
        keeper.ended(now, LinkError::Unreachable, u32::MAX);

        let wait = keeper.next_duty().saturating_sub(now);

        assert_eq!(keeper.take_duty(now + wait), Some(Duty::Connect));

        wait
    }

    #[test]
    fn it_connects_at_once_and_only_once() {
        let mut keeper = Keeper::new();

        assert_eq!(keeper.standing(), Standing::Connecting { after: None });
        assert_eq!(keeper.take_duty(START), Some(Duty::Connect));
        assert_eq!(keeper.take_duty(START), None);
        assert_eq!(
            keeper.take_duty(after(10)),
            Some(Duty::GiveUp(LinkError::TimedOut))
        );
    }

    #[test]
    fn waits_grow_and_the_last_problem_stays_in_view() {
        let mut keeper = Keeper::new();

        keeper.take_duty(START);

        let waits: Vec<_> = (0..8)
            .map(|_| wait_after_failing(&mut keeper, START))
            .collect();

        assert_eq!(waits[0], FIRST_WAIT);
        assert!(waits.is_sorted());
        assert_eq!(waits.last(), Some(&LONGEST_WAIT));
        assert_eq!(
            keeper.standing(),
            Standing::Connecting {
                after: Some(LinkError::Unreachable)
            }
        );
    }

    #[test]
    fn only_a_connection_that_lasted_starts_the_waits_over() {
        let mut keeper = connected();

        wait_after_failing(&mut keeper, after(1));
        keeper.opened(after(2));

        let dropped_early = wait_after_failing(&mut keeper, after(3));

        keeper.opened(after(5));

        let dropped_late = wait_after_failing(&mut keeper, after(60));

        assert!(dropped_early > FIRST_WAIT);
        assert_eq!(dropped_late, FIRST_WAIT);
    }

    #[test]
    fn a_quiet_server_is_asked_and_lost_only_if_it_does_not_answer() {
        let mut keeper = connected();

        assert_eq!(keeper.take_duty(after(3)), None);
        assert_eq!(keeper.take_duty(after(4)), Some(Duty::Probe));
        assert_eq!(keeper.take_duty(after(11)), None);

        keeper.heard(after(11));

        assert_eq!(keeper.take_duty(after(14)), None);
        assert_eq!(keeper.take_duty(after(15)), Some(Duty::Probe));
        assert_eq!(
            keeper.take_duty(after(23)),
            Some(Duty::GiveUp(LinkError::Silent))
        );
    }

    #[test]
    fn a_tab_that_slept_asks_before_it_gives_up() {
        let mut keeper = connected();

        assert_eq!(keeper.take_duty(after(3600)), Some(Duty::Probe));
        assert_eq!(keeper.standing(), Standing::Connected);
    }

    #[test]
    fn a_server_that_takes_nothing_is_given_up_even_if_it_talks() {
        let mut keeper = connected();

        keeper.wrote(after(1), false);
        keeper.wrote(after(6), false);
        keeper.heard(after(12));

        assert_eq!(keeper.next_duty(), after(13));
        assert_eq!(
            keeper.take_duty(after(13)),
            Some(Duty::GiveUp(LinkError::NotReading))
        );

        keeper.wrote(after(13), true);

        assert_eq!(keeper.take_duty(after(13)), None);
    }

    #[test]
    fn a_failure_can_be_explained_later_but_a_connection_that_stands_has_none() {
        let mut keeper = connected();

        keeper.explained(LinkError::TunnelDown);

        assert_eq!(keeper.standing(), Standing::Connected);
        assert!(!keeper.is_settled(after(9)));
        assert!(keeper.is_settled(after(10)));

        keeper.ended(after(11), LinkError::Unreachable, u32::MAX);
        keeper.explained(LinkError::TunnelDown);

        assert!(matches!(
            keeper.standing(),
            Standing::Waiting {
                problem: LinkError::TunnelDown,
                ..
            }
        ));
        assert!(!keeper.is_settled(after(60)));
    }

    #[test]
    fn a_doubt_ends_a_wait_or_asks_for_proof_and_never_cuts_an_attempt_short() {
        let mut waiting = Keeper::new();

        waiting.take_duty(START);

        assert_eq!(waiting.doubted(after(1)), None);
        assert_eq!(waiting.take_duty(after(1)), None);

        waiting.ended(after(2), LinkError::Unreachable, u32::MAX);

        assert_eq!(waiting.doubted(after(2)), None);
        assert_eq!(waiting.take_duty(after(2)), Some(Duty::Connect));

        let mut open = connected();

        assert_eq!(open.doubted(after(1)), Some(Duty::Probe));

        open.doubted(after(3));

        assert_eq!(
            open.take_duty(after(4)),
            Some(Duty::GiveUp(LinkError::Silent))
        );
    }
}
