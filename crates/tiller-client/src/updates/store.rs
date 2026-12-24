use std::time::Duration;

use tiller_protocol::calls::updates::{RecoveryPlan, UpdateResponse, UpdateStatus};

use super::{AskedLosses, UpdateDeed, run::Run};
use crate::{Notice, machine::Part, reply::Reply};

const LOOKED_AT_AGAIN_AFTER: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Reading {
    Status,
    Losses { name: String },
}

#[derive(Debug)]
struct InFlight {
    deed: UpdateDeed,
    has_begun: bool,
}

#[derive(Debug, Default)]
pub struct Updates {
    is_used: bool,
    status: Part<UpdateStatus>,
    told_at: Option<Duration>,
    run: Option<Run>,
    in_flight: Option<InFlight>,
    losses: Option<AskedLosses>,
    revision: u64,
    steps: u64,
}

impl Updates {
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub(crate) fn steps(&self) -> u64 {
        self.steps
    }

    pub(crate) fn is_used(&self) -> bool {
        self.is_used
    }

    pub(super) fn status(&self) -> &Part<UpdateStatus> {
        &self.status
    }

    pub(super) fn run(&self) -> Option<&Run> {
        self.run.as_ref()
    }

    pub(super) fn in_flight(&self) -> Option<&UpdateDeed> {
        self.in_flight.as_ref().map(|in_flight| &in_flight.deed)
    }

    pub(super) fn waits_for_its_first_step(&self) -> Option<&UpdateDeed> {
        self.in_flight
            .as_ref()
            .filter(|in_flight| !in_flight.has_begun)
            .map(|in_flight| &in_flight.deed)
    }

    pub(super) fn is_busy(&self) -> bool {
        self.status.told().is_some_and(|status| status.busy)
    }

    pub(super) fn losses_of(&self, name: &str) -> Option<&AskedLosses> {
        self.losses.as_ref().filter(|losses| losses.name() == name)
    }

    pub(super) fn what_is_under_way(&self) -> Option<String> {
        self.run
            .as_ref()
            .filter(|run| run.is_under_way())
            .map(|run| run.work().under_way())
            .or_else(|| self.in_flight().map(UpdateDeed::under_way))
            .or_else(|| {
                self.is_busy()
                    .then(|| "the server is at work on updates".to_owned())
            })
    }

    pub(crate) fn want(&mut self) {
        self.is_used = true;
        self.status.is_read_again();
    }

    pub(crate) fn look_again(&mut self) {
        if self.is_used {
            self.status.is_read_again();
        }
    }

    pub(crate) fn try_again(&mut self) {
        self.status.is_read_again();
        self.changed();
    }

    pub(crate) fn is_not_served(&mut self) {
        if self.status.is_not_served() {
            self.changed();
        }
    }

    pub(crate) fn next_reading(&mut self) -> Option<Reading> {
        if self.is_used && self.status.is_due() {
            self.status.is_asked();
            return Some(Reading::Status);
        }

        let losses = self.losses.as_mut().filter(|losses| losses.is_due())?;

        losses.are_asked_for();

        Some(Reading::Losses {
            name: losses.name().to_owned(),
        })
    }

    pub(crate) fn next_look(&self) -> Option<Duration> {
        let is_followed = self
            .run
            .as_ref()
            .is_some_and(|run| run.is_under_way() && !run.is_out_of_sight());

        self.told_at
            .filter(|_| self.is_used && self.is_busy() && !is_followed && self.in_flight.is_none())
            .map(|told_at| told_at + LOOKED_AT_AGAIN_AFTER)
    }

    pub(crate) fn took_the_status(&mut self, reply: Reply<UpdateStatus>, now: Duration) {
        self.told_at = Some(now);

        if let Reply::Told(status) = &reply
            && !status.busy
            && let Some(run) = self.run.as_mut().filter(|run| run.is_out_of_sight())
        {
            run.ended_unseen();
            self.changed();
        }

        if self.status.took(reply) {
            if let Some(losses) = &mut self.losses {
                losses.start_over();
            }

            self.changed();
        }
    }

    pub(crate) fn losses_are_asked_about(&mut self, name: &str) {
        self.losses = Some(AskedLosses::of(name));
        self.changed();
    }

    pub(crate) fn took_the_losses(&mut self, name: &str, reply: Reply<RecoveryPlan>) {
        if let Some(losses) = self
            .losses
            .as_mut()
            .filter(|losses| losses.name() == name && losses.is_awaited() && !losses.is_due())
        {
            losses.took(reply);
            self.changed();
        }
    }

    pub(crate) fn was_sent(&mut self, deed: UpdateDeed) {
        if matches!(deed, UpdateDeed::Recover { .. }) {
            self.losses = None;
        }

        self.in_flight = Some(InFlight {
            deed,
            has_begun: false,
        });
        self.changed();
    }

    pub(crate) fn was_answered(&mut self, refusal: Option<&str>) -> (bool, Option<Notice>) {
        let has_begun = self
            .in_flight
            .take()
            .is_some_and(|in_flight| in_flight.has_begun);

        self.changed();

        let run = self.run.as_mut().filter(|_| has_begun);
        let end = run.and_then(|run| {
            if run.is_under_way() {
                let message = refusal.map_or_else(
                    || UpdateResponse::FINISHED.to_owned(),
                    |refusal| format!("{}{refusal}", UpdateResponse::FAILED),
                );

                return Some(run.ends(&message));
            }

            if let Some(refusal) = refusal {
                run.fails_after_all(refusal);
            }

            None
        });

        (has_begun, end)
    }

    pub(crate) fn heard(&mut self, told: &UpdateResponse) -> Option<Notice> {
        let is_the_same = self.run.as_ref().is_some_and(|run| run.is_told_by(told));
        let has_ended = self
            .run
            .as_ref()
            .is_some_and(|run| is_the_same && run.has_really_ended());

        if has_ended && told.complete {
            return None;
        }

        if has_ended || !is_the_same {
            self.run = None;
        }

        let was_followed = self
            .run
            .as_ref()
            .is_some_and(|run| run.is_under_way() && !run.is_out_of_sight());
        let run = self.run.get_or_insert_with(|| Run::begun_by(told));

        let end = if told.complete {
            Some(run.ends(&told.message))
        } else {
            run.says(&told.message);
            None
        };

        if let Some(in_flight) = &mut self.in_flight
            && in_flight
                .deed
                .work()
                .is_some_and(|work| work.application() == run.application())
        {
            in_flight.has_begun = true;
        }

        self.steps += 1;

        if !was_followed || end.is_some() {
            self.changed();
        }

        end
    }

    pub(crate) fn lost(&mut self) {
        self.status.is_read_again();
        self.told_at = None;
        self.in_flight = None;

        if let Some(losses) = &mut self.losses {
            losses.start_over();
        }

        if let Some(run) = &mut self.run {
            run.is_lost_sight_of();
            self.steps += 1;
        }

        self.changed();
    }

    fn changed(&mut self) {
        self.revision += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updates::run::Ending;

    fn ending(updates: &Updates) -> Option<Ending> {
        updates.run().and_then(Run::ending)
    }

    fn told(proc_id: u64, message: &str, complete: bool) -> UpdateResponse {
        UpdateResponse {
            application: "klipper".to_owned(),
            proc_id,
            message: message.to_owned(),
            complete,
        }
    }

    fn status(busy: bool) -> Reply<UpdateStatus> {
        Reply::Told(UpdateStatus {
            busy,
            ..UpdateStatus::default()
        })
    }

    #[test]
    fn an_end_nobody_heard_is_never_made_up() {
        let mut updates = Updates::default();

        updates.heard(&told(1, "Restarting klipper...", false));
        updates.lost();
        updates.took_the_status(status(true), Duration::ZERO);

        assert_eq!(ending(&updates), None);

        updates.took_the_status(status(false), Duration::ZERO);

        assert_eq!(ending(&updates), Some(Ending::Unseen));
    }

    #[test]
    fn a_run_goes_on_after_the_link_came_back_and_its_end_is_told_once() {
        let mut updates = Updates::default();

        updates.heard(&told(1, "Restarting klipper...", false));
        updates.lost();
        updates.took_the_status(status(true), Duration::ZERO);

        assert_eq!(
            updates.heard(&told(1, "Finished", true)).unwrap().title,
            "Klipper was updated"
        );
        assert_eq!(updates.heard(&told(1, "Finished", true)), None);
        assert_eq!(updates.run().unwrap().lines().count(), 1);
    }

    #[test]
    fn a_number_used_again_after_a_restart_of_the_server_is_another_run() {
        let mut updates = Updates::default();

        updates.heard(&told(1, "One", false));
        updates.heard(&told(1, "Finished", true));
        updates.lost();

        assert!(updates.heard(&told(1, "Error: no", true)).is_some());
        assert_eq!(ending(&updates), Some(Ending::Failed));
        assert_eq!(updates.run().unwrap().lines().count(), 0);
    }

    #[test]
    fn a_server_at_work_on_something_unknown_is_looked_at_again() {
        let mut updates = Updates::default();
        let now = Duration::from_secs(100);

        updates.want();
        updates.took_the_status(status(true), now);

        assert_eq!(updates.next_look(), Some(now + LOOKED_AT_AGAIN_AFTER));

        updates.heard(&told(1, "One", false));

        assert_eq!(updates.next_look(), None);
    }
}
