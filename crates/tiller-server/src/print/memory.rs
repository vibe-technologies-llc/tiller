use std::{collections::BTreeMap, path::PathBuf};

use serde::Deserialize as _;
use tiller_klippy::Snapshot;
use tiller_protocol::{
    KlippyState,
    objects::{JobState, PRINT_STATS},
};
use tiller_store::{KnownProcess, LastPrint};

use super::{CurrentPrint, PrintStage, file_shown_in};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Told {
    Print(CurrentPrint),
    NoPrint,
    NotYet,
    OutOfReach,
}

impl Told {
    pub fn by(snapshot: &Snapshot) -> Self {
        match (snapshot.state, &snapshot.info) {
            (KlippyState::Ready, _) => Self::in_status_of(snapshot),
            (KlippyState::Disconnected, None) => Self::OutOfReach,

            (KlippyState::Disconnected, Some(info)) if info.state == KlippyState::Ready => {
                Self::NotYet
            }

            _ => Self::NoPrint,
        }
    }

    pub fn print(self) -> Option<CurrentPrint> {
        match self {
            Self::Print(print) => Some(print),
            Self::NotYet => Some(CurrentPrint::NOT_KNOWN_YET),
            Self::NoPrint | Self::OutOfReach => None,
        }
    }

    fn in_status_of(snapshot: &Snapshot) -> Self {
        let Some(job) = snapshot.status.raw(PRINT_STATS) else {
            return Self::NotYet;
        };

        let stage = match JobState::deserialize(&job["state"]) {
            Ok(JobState::Printing) => PrintStage::Printing,
            Ok(JobState::Paused) => PrintStage::Paused,
            _ => return Self::NoPrint,
        };

        Self::Print(CurrentPrint {
            stage,
            file: file_shown_in(&snapshot.status),
        })
    }
}

#[derive(Debug)]
struct Starter {
    start: u64,
    file: PathBuf,
    user: Option<String>,
}

#[derive(Debug, Default)]
pub struct Memory {
    last_id: u64,
    starts: BTreeMap<u64, PathBuf>,
    starter: Option<Starter>,
    has_let_go: bool,
    klipper: Option<KnownProcess>,
    last: Option<LastPrint>,
    on_disk: Option<LastPrint>,
    was_not_saved: bool,
}

impl Memory {
    pub fn from_disk(last: Option<LastPrint>) -> Self {
        Self {
            last: last.clone(),
            on_disk: last,
            ..Self::default()
        }
    }

    pub fn learn(&mut self, snapshot: &Snapshot) -> Option<CurrentPrint> {
        let told = Told::by(snapshot);

        if matches!(told, Told::Print(_) | Told::NoPrint) {
            self.has_let_go = false;
        }

        match told {
            Told::Print(print) => {
                self.last = Some(LastPrint {
                    file: name_of(print.file.as_ref()),
                    klipper: self.klipper_met_in(snapshot),
                    out_of_reach_since: None,
                });

                Some(print)
            }

            Told::NoPrint => {
                self.last = None;
                self.starting()
            }

            Told::NotYet => Some(CurrentPrint::NOT_KNOWN_YET),

            Told::OutOfReach => match &self.last {
                Some(last) => Some(CurrentPrint {
                    stage: PrintStage::OutOfReach,
                    file: last.file.as_ref().map(PathBuf::from),
                }),

                None => self.starting(),
            },
        }
    }

    pub fn meet(&mut self, klipper: Option<KnownProcess>) {
        self.klipper = klipper;
    }

    pub fn add_start(&mut self, file: PathBuf, user: Option<String>) -> u64 {
        self.last_id += 1;
        self.starter = Some(Starter {
            start: self.last_id,
            file: file.clone(),
            user,
        });
        self.starts.insert(self.last_id, file);
        self.last_id
    }

    pub fn end_start(&mut self, id: u64) {
        self.starts.remove(&id);
    }

    pub fn forget_starter(&mut self, start: u64) {
        self.starter.take_if(|starter| starter.start == start);
    }

    pub fn take_starter_of(&mut self, file: &str) -> Option<String> {
        self.starter
            .take()
            .filter(|starter| is_one_file_to_klipper(&starter.file.to_string_lossy(), file))?
            .user
    }

    pub fn take_for_begun(&mut self, id: u64, snapshot: &Snapshot) {
        let is_told = matches!(Told::by(snapshot), Told::Print(_) | Told::NoPrint);

        if !is_told && self.last.is_none() {
            self.last = self.starts.get(&id).map(|file| LastPrint {
                file: name_of(Some(file)),
                klipper: self.klipper.clone(),
                out_of_reach_since: None,
            });
        }
    }

    pub fn out_of_reach_at(&mut self, now: f64, snapshot: &Snapshot) -> Option<LastPrint> {
        if Told::by(snapshot) != Told::OutOfReach {
            return None;
        }

        let last = self.last.as_mut()?;
        let since = last.out_of_reach_since.filter(|since| *since <= now);

        last.out_of_reach_since = Some(since.unwrap_or(now));

        Some(last.clone())
    }

    pub fn let_go(&mut self, print: &LastPrint, snapshot: &Snapshot) {
        if Told::by(snapshot) == Told::OutOfReach && self.last.as_ref() == Some(print) {
            self.last = None;
            self.has_let_go = true;
        }
    }

    pub fn has_let_go(&self) -> bool {
        self.has_let_go
    }

    pub fn is_on_disk(&self) -> bool {
        !self.was_not_saved && self.last == self.on_disk
    }

    pub fn was_not_saved(&mut self) {
        self.was_not_saved = true;
    }

    pub fn hand_to_disk(&mut self) -> Option<LastPrint> {
        self.was_not_saved = false;
        self.on_disk.clone_from(&self.last);
        self.last.clone()
    }

    fn starting(&self) -> Option<CurrentPrint> {
        let file = self.starts.values().next()?;

        Some(CurrentPrint {
            stage: PrintStage::Starting,
            file: Some(file.clone()),
        })
    }

    fn klipper_met_in(&self, snapshot: &Snapshot) -> Option<KnownProcess> {
        let process = snapshot.klippers_process()?;
        let before = self.last.as_ref().and_then(|last| last.klipper.as_ref());

        [self.klipper.as_ref(), before]
            .into_iter()
            .flatten()
            .find(|known| known.id == process)
            .cloned()
    }
}

pub fn is_one_file_to_klipper(name: &str, other: &str) -> bool {
    name.to_lowercase() == other.to_lowercase()
}

fn name_of(file: Option<&PathBuf>) -> Option<String> {
    file?.to_str().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tiller_klippy::Peer;

    use super::*;

    fn printing(process: u32) -> Snapshot {
        let info = json!({"state": "ready", "process_id": process});
        let status = json!({"print_stats": {"state": "printing", "filename": "a.gcode"}});

        Snapshot {
            state: KlippyState::Ready,
            peer: Some(Peer {
                process: Some(process),
                user: 1000,
            }),
            info: serde_json::from_value(info).unwrap(),
            status: serde_json::from_value(status).unwrap(),
            ..Snapshot::default()
        }
    }

    fn klipper(id: u32) -> KnownProcess {
        KnownProcess {
            id,
            started: 4711,
            boot: "first boot".to_owned(),
        }
    }

    #[test]
    fn the_time_out_of_reach_counts_from_the_first_look_and_anew_after_a_clock_set_back() {
        let mut memory = Memory::default();

        assert_eq!(memory.out_of_reach_at(10.0, &Snapshot::default()), None);

        memory.learn(&printing(812));

        let mut since = |now| {
            let last = memory.out_of_reach_at(now, &Snapshot::default());

            last.and_then(|last| last.out_of_reach_since)
        };

        assert_eq!(since(20.0), Some(20.0));
        assert_eq!(since(30.0), Some(20.0));
        assert_eq!(since(5.0), Some(5.0));
    }

    #[test]
    fn a_print_is_let_go_only_as_it_was_looked_at_and_never_while_klipper_speaks() {
        let away = Snapshot::default();
        let mut memory = Memory::default();

        memory.learn(&printing(812));

        let looked_at = memory.out_of_reach_at(20.0, &away).unwrap();

        memory.let_go(&looked_at, &printing(812));

        assert!(memory.learn(&away).is_some());

        memory.learn(&printing(812));
        memory.let_go(&looked_at, &away);

        assert!(memory.learn(&away).is_some());

        let looked_at = memory.out_of_reach_at(30.0, &away).unwrap();

        memory.let_go(&looked_at, &away);

        assert_eq!(memory.learn(&away), None);
    }

    #[test]
    fn who_started_a_print_is_told_once_and_only_of_that_file() {
        let mut memory = Memory::default();
        let ada = || Some("ada".to_owned());

        memory.add_start(PathBuf::from("parts/a.gcode"), ada());

        assert_eq!(memory.take_starter_of("Parts/A.gcode"), ada());
        assert_eq!(memory.take_starter_of("parts/a.gcode"), None);

        memory.add_start(PathBuf::from("a.gcode"), ada());

        assert_eq!(memory.take_starter_of("b.gcode"), None);

        let refused = memory.add_start(PathBuf::from("a.gcode"), ada());

        memory.forget_starter(refused);

        assert_eq!(memory.take_starter_of("a.gcode"), None);
    }

    #[test]
    fn a_print_belongs_to_the_klipper_that_told_of_it() {
        let mut memory = Memory::from_disk(Some(LastPrint {
            file: Some("a.gcode".to_owned()),
            klipper: Some(klipper(812)),
            out_of_reach_since: Some(1.0),
        }));

        memory.learn(&printing(900));

        assert_eq!(memory.hand_to_disk().unwrap().klipper, None);

        memory.meet(Some(klipper(900)));
        memory.learn(&printing(900));

        assert_eq!(memory.hand_to_disk().unwrap().klipper, Some(klipper(900)));
    }
}
