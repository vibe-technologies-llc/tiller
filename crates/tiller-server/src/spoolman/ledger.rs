use std::collections::BTreeMap;

use tiller_firmware::Snapshot;
use tiller_protocol::{KlippyState, calls::spoolman::PendingReport};
use tiller_store::{FollowedExtruders, FollowedPrint, OwedLength, SentLength, SpoolUse};

use crate::print::{PrintMet, Reading, Sight};

pub const TOOLHEAD: &str = "toolhead";
pub const POSITION: &str = "position";
pub const EXTRUDER: &str = "extruder";

const EXTRUDER_AXIS: usize = 3;
const WORTH_SENDING: f64 = 0.01;
const SPOOLMAN_AGREES_WITHIN: f64 = 1.0;

#[derive(Clone, Debug)]
pub struct Movement {
    extruder: String,
    position: f64,
    sight: Sight,
}

impl Movement {
    pub fn shown_by(snapshot: &Snapshot) -> Option<Self> {
        let toolhead = snapshot
            .status
            .raw(TOOLHEAD)
            .filter(|_| snapshot.state == KlippyState::Ready)?;

        Some(Self {
            extruder: toolhead[EXTRUDER].as_str()?.to_owned(),
            position: toolhead[POSITION][EXTRUDER_AXIS].as_f64()?,
            sight: Sight::shown_by(snapshot),
        })
    }

    fn print(&self) -> Option<FollowedPrint> {
        match &self.sight {
            Sight::Printing(reading) => Some(met_in(reading)),
            _ => None,
        }
    }

    fn belongs_to(&self, print: &FollowedPrint) -> bool {
        let met = PrintMet {
            file: &print.file,
            start_by_klippers_clock: print.start_by_klippers_clock,
            total_duration: print.total_duration,
        };

        match &self.sight {
            Sight::Printing(reading) => met.goes_on_in(reading),
            Sight::NotPrinting { last, .. } => last.as_ref().is_some_and(|last| met.ended_in(last)),
            Sight::LetGo | Sight::Unclear => false,
        }
    }
}

fn met_in(reading: &Reading) -> FollowedPrint {
    FollowedPrint {
        file: reading.file.clone(),
        start_by_klippers_clock: reading.start_by_klippers_clock(),
        total_duration: reading.stats.total_duration,
    }
}

#[derive(Clone, Copy, Debug)]
struct Reached {
    furthest: f64,
    last: f64,
}

#[derive(Clone, Debug)]
struct Followed {
    spool: Option<i64>,
    extruders: BTreeMap<String, Reached>,
    print: Option<FollowedPrint>,
}

impl Followed {
    fn anew(spool: Option<i64>) -> Self {
        Self {
            spool,
            extruders: BTreeMap::new(),
            print: None,
        }
    }

    fn take_in(&mut self, movement: &Movement) -> f64 {
        let Movement {
            extruder, position, ..
        } = movement;

        self.print = movement.print();

        let Some(reached) = self.extruders.get_mut(extruder) else {
            self.extruders.insert(
                extruder.clone(),
                Reached {
                    furthest: *position,
                    last: *position,
                },
            );

            return 0.0;
        };
        let used = (position - reached.furthest).max(0.0);

        reached.last = *position;
        reached.furthest = reached.furthest.max(*position);

        used
    }

    fn feeds_from(&mut self, spool: Option<i64>) {
        if self.spool == spool {
            return;
        }

        self.spool = spool;

        for reached in self.extruders.values_mut() {
            reached.furthest = reached.last;
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct Window {
    spool: i64,
    used: f64,
}

#[derive(Debug, Default)]
pub struct Ledger {
    active: Option<i64>,
    owed: Vec<OwedLength>,
    followed: Option<Followed>,
    is_in_sight: bool,
    sent: Option<SentLength>,
    window: Option<Window>,
}

impl Ledger {
    pub fn kept(before: SpoolUse) -> Self {
        let followed = before.followed.map(|followed| Followed {
            spool: followed.spool,
            extruders: followed
                .furthest
                .into_iter()
                .map(|(extruder, furthest)| {
                    let reached = Reached {
                        furthest,
                        last: furthest,
                    };

                    (extruder, reached)
                })
                .collect(),
            print: followed.print,
        });

        Self {
            active: before.active,
            owed: before.owed,
            followed,
            sent: before.sent,
            ..Self::default()
        }
    }

    pub fn active(&self) -> Option<i64> {
        self.active
    }

    pub fn pending(&self) -> Vec<PendingReport> {
        self.owed
            .iter()
            .filter(|owed| owed.length > 0.0)
            .map(|owed| PendingReport {
                spool_id: owed.spool,
                filament_used: owed.length,
            })
            .collect()
    }

    pub fn follow(&mut self, movement: Option<&Movement>) {
        let Some(movement) = movement else {
            self.is_in_sight = false;

            return;
        };

        if !self.is_in_sight {
            self.is_in_sight = true;
            self.followed
                .take_if(|followed| !is_the_same_print(followed, movement));
        }

        let active = self.active;
        let followed = self.followed.get_or_insert_with(|| Followed::anew(active));
        let used = followed.take_in(movement);
        let spool = followed.spool;

        followed.feeds_from(active);

        if let Some(spool) = spool {
            self.owe(spool, used);
        }

        self.drop_what_is_paid();
    }

    pub fn activate(&mut self, spool: Option<i64>) -> bool {
        let is_another = self.active != spool;

        self.active = spool;

        if self.is_in_sight
            && let Some(followed) = &mut self.followed
        {
            followed.feeds_from(spool);
        }

        is_another
    }

    pub fn forget(&mut self, spool: i64) -> bool {
        self.owed.retain(|owed| owed.spool != spool);
        self.sent.take_if(|sent| sent.spool == spool);
        self.window.take_if(|window| window.spool == spool);

        if let Some(followed) = &mut self.followed
            && followed.spool == Some(spool)
        {
            followed.feeds_from(None);
        }

        self.active == Some(spool) && self.activate(None)
    }

    pub fn due(&self) -> Vec<OwedLength> {
        self.owed
            .iter()
            .filter(|owed| owed.length >= WORTH_SENDING)
            .copied()
            .collect()
    }

    pub fn unsettled(&self) -> Option<SentLength> {
        self.sent
    }

    pub fn begin(&mut self, due: OwedLength, used_before: f64) -> bool {
        let is_on_disk = self.window.is_some_and(|window| {
            window.spool == due.spool && (window.used - used_before).abs() < SPOOLMAN_AGREES_WITHIN
        });

        if is_on_disk {
            self.sent = Some(SentLength {
                spool: due.spool,
                used_before,
                at_most: Some(due.length),
            });
        }

        is_on_disk
    }

    pub fn is_taken(&mut self, used_now: f64) {
        if let Some(sent) = self.sent.take() {
            self.owe(sent.spool, -sent.at_most.unwrap_or(0.0));
            self.spoolman_says(sent.spool, used_now);
        }

        self.drop_what_is_paid();
    }

    pub fn is_not_taken(&mut self) {
        self.sent = None;
    }

    pub fn settle(&mut self, used_now: f64) {
        if let Some(sent) = self.sent.take() {
            let arrived = (used_now - sent.used_before)
                .max(0.0)
                .min(sent.at_most.unwrap_or(f64::INFINITY));

            self.owe(sent.spool, -arrived);
            self.spoolman_says(sent.spool, used_now);
        }

        self.drop_what_is_paid();
    }

    pub fn has_a_window(&self) -> bool {
        self.window.is_some()
    }

    pub fn close_the_window(&mut self) {
        self.window = None;
    }

    pub fn open_a_window(&mut self, spool: i64, used: f64) {
        self.window = Some(Window { spool, used });
    }

    pub fn to_keep(&self) -> SpoolUse {
        SpoolUse {
            active: self.active,
            owed: self.owed.clone(),
            followed: self.followed.as_ref().map(|followed| FollowedExtruders {
                spool: followed.spool,
                furthest: followed
                    .extruders
                    .iter()
                    .map(|(extruder, reached)| (extruder.clone(), reached.furthest))
                    .collect(),
                print: followed.print.clone(),
            }),
            sent: self.sent,
        }
    }

    pub fn to_keep_before_sending(&self, spool: i64, used_before: f64) -> SpoolUse {
        SpoolUse {
            sent: Some(SentLength {
                spool,
                used_before,
                at_most: None,
            }),
            ..self.to_keep()
        }
    }

    fn owe(&mut self, spool: i64, length: f64) {
        if length == 0.0 {
            return;
        }

        match self.owed.iter_mut().find(|owed| owed.spool == spool) {
            Some(owed) => owed.length += length,
            None => self.owed.push(OwedLength { spool, length }),
        }
    }

    fn spoolman_says(&mut self, spool: i64, used: f64) {
        if let Some(window) = &mut self.window
            && window.spool == spool
        {
            window.used = used;
        }
    }

    fn drop_what_is_paid(&mut self) {
        if self.is_in_sight && self.sent.is_none() {
            self.owed.retain(|owed| owed.length > 0.0);
        }
    }
}

fn is_the_same_print(followed: &Followed, movement: &Movement) -> bool {
    followed
        .print
        .as_ref()
        .is_some_and(|print| movement.belongs_to(print))
}

#[cfg(test)]
mod tests;
