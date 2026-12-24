use std::mem;

use super::{Phase, Session, pending::Step};
use crate::{Sensors, Topic};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extent {
    Overview,
    Everything,
}

impl Session {
    pub fn knows_everything(&self) -> bool {
        self.known == Extent::Everything
    }

    pub(super) fn wanted(&self) -> Extent {
        if self.options.overview_only {
            Extent::Overview
        } else {
            Extent::Everything
        }
    }

    pub fn has_read_everything(&self) -> bool {
        let is_read = match self.phase {
            Phase::Offline | Phase::Opening => false,
            Phase::Refused => !self.introduction.is_under_way(),
            Phase::Waiting => true,
            Phase::Live => self.knows_everything(),
        };

        is_read && !self.pending.is_awaiting(Step::is_part_of_everything)
    }

    pub fn read_everything(&mut self) {
        if !mem::take(&mut self.options.overview_only) {
            return;
        }

        self.options.reads_the_settings = true;

        if self.server.is_some() {
            self.learn_what_is_served();
        }

        match self.phase {
            Phase::Live => self.ask_for_the_objects(),
            Phase::Waiting => self.enter(Phase::Waiting),
            Phase::Offline | Phase::Opening | Phase::Refused => {}
        }
    }

    pub fn read_the_overview_only(&mut self) {
        if mem::replace(&mut self.options.overview_only, true) {
            return;
        }

        self.options.reads_the_settings = false;
        self.known = Extent::Overview;
        self.followed_check = None;
        self.temperatures.interrupt();
        self.settings.lost();
        self.change_sensors(|sensors| {
            sensors.interrupt();
            sensors.leaves_live();
        });
        self.change_sensors(Sensors::lost);

        if self.phase == Phase::Live {
            self.ask_for_the_objects();
        }
    }

    pub(super) fn learn_what_is_served(&mut self) {
        self.learn_whether_spools_are_served();
        self.learn_whether_lights_are_served();
        self.learn_whether_sensors_are_served();
        self.read_the_receivers();
    }

    pub(super) fn tell_once_everything_is_read(&mut self, was_read: bool) {
        if !was_read && self.has_read_everything() {
            self.changes.note(Topic::Extent);
        }
    }
}
