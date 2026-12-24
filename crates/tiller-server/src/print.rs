mod beside;
mod follow;
mod memory;
mod met;
mod purge;
mod quiet;
pub mod recorder;
mod sight;
mod starting;

use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use parking_lot::Mutex;
use serde_json::Value;
use tiller_files::{Address, Files, InUse, RelativePath, Usage};
use tiller_firmware::{Firmware, Hold, Snapshot};
use tiller_macros::PURGE_OBJECT;
use tiller_protocol::{
    KlippyState, StatusTree,
    calls::printer::ObjectSelection,
    objects::{PAUSE_RESUME, PRINT_STATS, VIRTUAL_SDCARD, WEBHOOKS, Webhooks},
};
use tiller_store::{KnownProcess, LastPrint};
use tokio::{
    sync::{Notify, watch},
    time::timeout,
};

use self::memory::{Memory, Told};
pub use self::{
    beside::UnseenPrint,
    follow::{follow, keep_at_the_end},
    memory::is_one_file_to_klipper,
    met::PrintMet,
    sight::{Reading, Sight},
    starting::{ToPrint, command_printing, start_file},
};
pub(crate) use self::{
    beside::{klippers_beside_ours, refuse_if_one_prints},
    quiet::{prints_nothing, until_a_print_begins, until_klipper_is_met, until_nothing_prints},
};
use crate::{ApiError, files::GCODES};

const LONGEST_UNTIL_STATUS_SHOWS_A_START: Duration = Duration::from_secs(1);

const OF_PRINT_STATS: [&str; 5] = [
    "filename",
    "state",
    "total_duration",
    "print_duration",
    "filament_used",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintStage {
    Starting,
    Printing,
    Paused,
    NotKnownYet,
    OutOfReach,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentPrint {
    pub stage: PrintStage,
    pub file: Option<PathBuf>,
}

impl CurrentPrint {
    const NOT_KNOWN_YET: Self = Self {
        stage: PrintStage::NotKnownYet,
        file: None,
    };
}

impl Display for CurrentPrint {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let stage = match self.stage {
            PrintStage::Starting => "is starting",
            PrintStage::Printing => "is printing",
            PrintStage::Paused => "is paused",
            PrintStage::OutOfReach => "may still be printing, but Klipper is out of reach",
            PrintStage::NotKnownYet => return formatter.write_str("Klipper may be printing"),
        };

        match &self.file {
            Some(file) => write!(formatter, "{} {stage}", file.display()),
            None => write!(formatter, "a file {stage}"),
        }
    }
}

fn file_shown_in(status: &StatusTree) -> Option<PathBuf> {
    let name = Path::new(status.raw(PRINT_STATS)?["filename"].as_str()?);
    let depth = name.components().count();

    if depth == 0 {
        return None;
    }

    let on_disk = status
        .raw(VIRTUAL_SDCARD)
        .and_then(|card| card["file_path"].as_str())
        .map_or(name, Path::new);
    let above = on_disk.components().count().saturating_sub(depth);

    Some(on_disk.components().skip(above).collect())
}

#[derive(Debug)]
struct Shared {
    firmware: Arc<dyn Firmware>,
    memory: Mutex<Memory>,
    changed: Notify,
    was_let_go: watch::Sender<()>,
}

impl Shared {
    fn with_memory<T>(&self, work: impl FnOnce(&mut Memory, &Snapshot) -> T) -> T {
        let mut memory = self.memory.lock();

        let done = self.firmware.read(|snapshot| work(&mut memory, snapshot));

        if !memory.is_on_disk() {
            self.changed.notify_one();
        }

        done
    }
}

#[derive(Debug)]
pub struct PrintWatch {
    shared: Arc<Shared>,
    longest_answer: Duration,
    _hold: Hold,
}

impl PrintWatch {
    pub(crate) fn new(
        firmware: Arc<dyn Firmware>,
        last: Option<LastPrint>,
        longest_answer: Duration,
    ) -> Self {
        let fields =
            |names: &[&str]| Some(names.iter().copied().map(str::to_owned).collect::<Vec<_>>());

        let hold = firmware.hold(BTreeMap::from([
            (PRINT_STATS.to_owned(), fields(&OF_PRINT_STATS)),
            (
                VIRTUAL_SDCARD.to_owned(),
                fields(&["file_path", "is_active"]),
            ),
            (PAUSE_RESUME.to_owned(), fields(&["is_paused"])),
            (PURGE_OBJECT.to_owned(), None),
        ]));

        Self {
            shared: Arc::new(Shared {
                firmware,
                memory: Mutex::new(Memory::from_disk(last)),
                changed: Notify::new(),
                was_let_go: watch::Sender::default(),
            }),
            longest_answer,
            _hold: hold,
        }
    }

    pub fn current(&self) -> Option<CurrentPrint> {
        self.shared.with_memory(Memory::learn)
    }

    pub async fn refuse_if_on(&self) -> Result<(), ApiError> {
        let told = self.ask_klipper().await;

        match self.current().or(told.and_then(Told::print)) {
            Some(print) => Err(ApiError::PrintIsOn(print)),
            None => Ok(()),
        }
    }

    pub(crate) async fn catch_up(&self) -> Result<(), ApiError> {
        if !matches!(self.ask_klipper().await, Some(Told::Print(_))) {
            return Ok(());
        }

        let mut snapshots = self.shared.firmware.watch();

        let shown = snapshots.wait_for(|snapshot| matches!(Told::by(snapshot), Told::Print(_)));

        timeout(LONGEST_UNTIL_STATUS_SHOWS_A_START, shown)
            .await
            .map(|_| ())
            .map_err(|_| ApiError::PrintIsOn(CurrentPrint::NOT_KNOWN_YET))
    }

    async fn ask_klipper(&self) -> Option<Told> {
        let mut asked = what_tells_of_a_print();

        asked.insert(WEBHOOKS.to_owned(), None);

        let answer = self.shared.firmware.query(asked);
        let told = timeout(self.longest_answer, answer).await.ok()?.ok()?;

        Some(Told::by(&Snapshot {
            state: told.status.read::<Webhooks>(WEBHOOKS)?.state,
            status: told.status,
            ..Snapshot::default()
        }))
    }

    pub(crate) fn sight(&self) -> Sight {
        self.sight_beside(|_snapshot| ()).0
    }

    pub(crate) fn sight_beside<T>(&self, look: impl FnOnce(&Snapshot) -> T) -> (Sight, T) {
        self.shared.with_memory(|memory, snapshot| {
            memory.learn(snapshot);

            (Sight::of(snapshot, memory.has_let_go()), look(snapshot))
        })
    }

    pub(crate) fn watch_what_is_let_go(&self) -> watch::Receiver<()> {
        self.shared.was_let_go.subscribe()
    }

    pub(crate) fn take_starter_of(&self, file: &str) -> Option<String> {
        self.shared.memory.lock().take_starter_of(file)
    }

    pub(crate) fn start(
        &self,
        file: &RelativePath,
        files: &Files,
        user: Option<String>,
    ) -> Result<Start, ApiError> {
        let start = self.count_as_started(file, user)?;

        files.refuse_if_in_hand(&Address::new(GCODES, file.clone()))?;

        Ok(start)
    }

    fn count_as_started(
        &self,
        file: &RelativePath,
        user: Option<String>,
    ) -> Result<Start, ApiError> {
        self.shared
            .with_memory(|memory, snapshot| match memory.learn(snapshot) {
                Some(print) => Err(ApiError::PrintIsOn(print)),

                None => Ok(Start {
                    id: memory.add_start(file.as_path().to_owned(), user),
                    is_with_klipper: false,
                    shared: Arc::clone(&self.shared),
                    stats_before: stats_of(snapshot),
                }),
            })
    }

    fn meet(&self, klipper: Option<KnownProcess>) {
        self.shared.memory.lock().meet(klipper);
    }

    fn out_of_reach_at(&self, now: f64) -> Option<LastPrint> {
        self.shared
            .with_memory(|memory, snapshot| memory.out_of_reach_at(now, snapshot))
    }

    fn let_go(&self, print: &LastPrint) {
        self.shared
            .with_memory(|memory, snapshot| memory.let_go(print, snapshot));
        self.shared.was_let_go.send_replace(());
    }

    fn is_on_disk(&self) -> bool {
        self.shared.memory.lock().is_on_disk()
    }

    fn hand_to_disk(&self) -> Option<LastPrint> {
        self.shared.memory.lock().hand_to_disk()
    }

    fn is_saved(&self, kept: Option<LastPrint>) {
        self.shared.memory.lock().is_saved(kept);
    }

    async fn has_changed(&self) {
        self.shared.changed.notified().await;
    }
}

impl Usage for PrintWatch {
    fn in_use(&self) -> InUse {
        in_use_by(self.current())
    }
}

fn in_use_by(print: Option<CurrentPrint>) -> InUse {
    let root = GCODES.to_owned();

    match print {
        None => InUse::Nothing,
        Some(CurrentPrint { file: None, .. }) => InUse::AnythingIn { root },

        Some(CurrentPrint {
            file: Some(path), ..
        }) => InUse::File { root, path },
    }
}

#[derive(Debug)]
#[must_use = "the start is forgotten when it is dropped"]
pub struct Start {
    id: u64,
    is_with_klipper: bool,
    shared: Arc<Shared>,
    stats_before: Option<Value>,
}

impl Start {
    pub fn remember_until_status_shows_it(mut self) {
        self.is_with_klipper = true;

        tokio::spawn(async move {
            let mut snapshots = self.shared.firmware.watch();

            let shows = snapshots.wait_for(|snapshot| {
                snapshot.state != KlippyState::Ready || stats_of(snapshot) != self.stats_before
            });

            let _ = timeout(LONGEST_UNTIL_STATUS_SHOWS_A_START, shows)
                .await
                .is_ok();

            self.leave_to_what_klipper_shows();
        });
    }

    fn leave_to_what_klipper_shows(&self) {
        self.shared.with_memory(|memory, snapshot| {
            memory.take_for_begun(self.id, snapshot);
            memory.learn(snapshot);
        });
    }
}

impl Drop for Start {
    fn drop(&mut self) {
        let mut memory = self.shared.memory.lock();

        memory.end_start(self.id);

        if !self.is_with_klipper {
            memory.forget_starter(self.id);
        }
    }
}

fn what_tells_of_a_print() -> ObjectSelection {
    BTreeMap::from([
        (PRINT_STATS.to_owned(), None),
        (
            VIRTUAL_SDCARD.to_owned(),
            Some(vec!["file_path".to_owned()]),
        ),
    ])
}

fn stats_of(snapshot: &Snapshot) -> Option<Value> {
    snapshot.status.raw(PRINT_STATS).cloned()
}

#[cfg(test)]
mod tests {
    use std::{
        fs,
        sync::{OnceLock, Weak},
    };

    use serde_json::json;
    use tiller_files::{Access, Root};

    use super::*;
    use crate::runs_the_printer::RunsThePrinter;

    fn told(state: KlippyState, status: Value) -> Option<CurrentPrint> {
        Memory::default().learn(&Snapshot {
            state,
            status: serde_json::from_value(status).unwrap(),
            ..Snapshot::default()
        })
    }

    #[test]
    fn a_print_is_on_while_klipper_prints_or_waits_in_the_middle_of_it() {
        let status = |state| json!({"print_stats": {"state": state, "filename": "a.gcode"}});
        let stage = |state| told(KlippyState::Ready, status(state)).map(|print| print.stage);

        assert_eq!(stage("printing"), Some(PrintStage::Printing));
        assert_eq!(stage("paused"), Some(PrintStage::Paused));

        for state in ["standby", "complete", "cancelled", "error"] {
            assert_eq!(stage(state), None);
        }

        assert_eq!(told(KlippyState::Shutdown, status("paused")), None);
    }

    #[test]
    fn what_klipper_did_not_tell_yet_counts_as_a_print_and_what_it_lacks_does_not() {
        let unknown = Some(CurrentPrint::NOT_KNOWN_YET);

        assert_eq!(told(KlippyState::Ready, json!({})), unknown);
        assert_eq!(told(KlippyState::Disconnected, json!({})), None);
        assert_eq!(
            told(
                KlippyState::Ready,
                json!({"print_stats": {"state": null, "filename": null}})
            ),
            None
        );
    }

    #[test]
    fn the_file_is_named_as_it_is_on_disk_however_it_was_asked_for() {
        let print = told(
            KlippyState::Ready,
            json!({
                "print_stats": {"state": "printing", "filename": "PARTS/benchy.gcode"},
                "virtual_sdcard": {"file_path": "/home/pi/gcodes/parts/Benchy.gcode"}
            }),
        );

        assert_eq!(
            print.unwrap().file,
            Some(PathBuf::from("parts/Benchy.gcode"))
        );
    }

    #[test]
    fn a_print_without_a_known_file_puts_every_gcode_file_in_use() {
        let named = CurrentPrint {
            stage: PrintStage::Paused,
            file: Some(PathBuf::from("a.gcode")),
        };

        assert_eq!(in_use_by(None), InUse::Nothing);
        assert_eq!(
            in_use_by(Some(CurrentPrint::NOT_KNOWN_YET)),
            InUse::AnythingIn {
                root: GCODES.to_owned()
            }
        );
        assert_eq!(
            in_use_by(Some(named)),
            InUse::File {
                root: GCODES.to_owned(),
                path: PathBuf::from("a.gcode")
            }
        );
    }

    #[derive(Debug)]
    struct StartingMidway {
        print: PrintWatch,
        files: OnceLock<Weak<Files>>,
        refusals: Mutex<Vec<String>>,
    }

    impl Usage for StartingMidway {
        fn in_use(&self) -> InUse {
            let files = self.files.get().unwrap().upgrade().unwrap();
            let wanted = RelativePath::parse("a.gcode").unwrap();

            let refusal = self.print.start(&wanted, &files, None).unwrap_err();

            self.refusals.lock().push(refusal.to_string());
            self.print.in_use()
        }
    }

    #[tokio::test]
    async fn a_file_that_is_being_deleted_is_not_started_and_leaves_no_print_behind() {
        let folder = tempfile::tempdir().unwrap();
        let away = RunsThePrinter::klipper_at(&folder.path().join("nobody.sock"));
        let usage = Arc::new(StartingMidway {
            print: PrintWatch::new(Arc::clone(away.firmware()), None, Duration::ZERO),
            files: OnceLock::new(),
            refusals: Mutex::default(),
        });
        let root = Root::new(GCODES, folder.path().join(GCODES), Access::ReadWrite);

        let files = Arc::new(Files::open([root], [], usage.clone()));
        let file = folder.path().join(GCODES).join("a.gcode");

        usage.files.set(Arc::downgrade(&files)).unwrap();
        fs::write(&file, "G28").unwrap();
        files
            .delete_file(&Address::parse("gcodes/a.gcode").unwrap())
            .unwrap();

        assert_eq!(*usage.refusals.lock(), ["File currently in use"]);
        assert_eq!(usage.print.current(), None);
        assert!(!file.exists());
    }
}
