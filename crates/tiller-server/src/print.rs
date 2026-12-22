use std::{
    collections::BTreeMap,
    fmt::{self, Display, Formatter},
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use parking_lot::Mutex;
use serde::Deserialize as _;
use serde_json::Value;
use tiller_files::{Address, Files, InUse, RelativePath, Usage};
use tiller_klippy::{Hold, Klippy, Snapshot};
use tiller_protocol::{
    KlippyState, StatusTree,
    objects::{JobState, PRINT_STATS, VIRTUAL_SDCARD},
};
use tokio::time::timeout;

use crate::{ApiError, files::GCODES};

const LONGEST_UNTIL_STATUS_SHOWS_A_START: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintStage {
    Starting,
    Printing,
    Paused,
    NotKnownYet,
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

    fn told_by(snapshot: &Snapshot) -> Option<Self> {
        let was_ready_when_met = snapshot
            .info
            .as_ref()
            .is_some_and(|info| info.state == KlippyState::Ready);

        match snapshot.state {
            KlippyState::Ready => Self::shown_in(&snapshot.status),
            KlippyState::Disconnected if was_ready_when_met => Some(Self::NOT_KNOWN_YET),
            _ => None,
        }
    }

    fn shown_in(status: &StatusTree) -> Option<Self> {
        let Some(job) = status.raw(PRINT_STATS) else {
            return Some(Self::NOT_KNOWN_YET);
        };

        let stage = match JobState::deserialize(&job["state"]) {
            Ok(JobState::Printing) => PrintStage::Printing,
            Ok(JobState::Paused) => PrintStage::Paused,
            _ => return None,
        };

        Some(Self {
            stage,
            file: file_shown_in(status),
        })
    }
}

impl Display for CurrentPrint {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let stage = match self.stage {
            PrintStage::Starting => "starting",
            PrintStage::Printing => "printing",
            PrintStage::Paused => "paused",
            PrintStage::NotKnownYet => return formatter.write_str("Klipper may be printing"),
        };

        match &self.file {
            Some(file) => write!(formatter, "{} is {stage}", file.display()),
            None => write!(formatter, "a file is {stage}"),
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

#[derive(Debug, Default)]
struct Starts {
    last_id: u64,
    files: BTreeMap<u64, PathBuf>,
}

#[derive(Debug)]
pub struct PrintWatch {
    klippy: Klippy,
    starts: Arc<Mutex<Starts>>,
    _hold: Hold,
}

impl PrintWatch {
    pub(crate) fn new(klippy: Klippy) -> Self {
        let fields = |names: [&str; 2]| Some(names.map(str::to_owned).to_vec());

        let hold = klippy.hold(BTreeMap::from([
            (PRINT_STATS.to_owned(), fields(["filename", "state"])),
            (
                VIRTUAL_SDCARD.to_owned(),
                fields(["file_path", "is_active"]),
            ),
        ]));

        Self {
            klippy,
            starts: Arc::default(),
            _hold: hold,
        }
    }

    pub fn current(&self) -> Option<CurrentPrint> {
        self.current_given(&self.starts.lock())
    }

    pub fn refuse_if_on(&self) -> Result<(), ApiError> {
        match self.current() {
            Some(print) => Err(ApiError::PrintIsOn(print)),
            None => Ok(()),
        }
    }

    pub(crate) fn start(&self, file: &RelativePath, files: &Files) -> Result<Start, ApiError> {
        let start = self.count_as_started(file)?;

        files.refuse_if_in_hand(&Address::new(GCODES, file.clone()))?;

        Ok(start)
    }

    fn count_as_started(&self, file: &RelativePath) -> Result<Start, ApiError> {
        let mut starts = self.starts.lock();

        if let Some(print) = self.current_given(&starts) {
            return Err(ApiError::PrintIsOn(print));
        }

        starts.last_id += 1;

        let id = starts.last_id;

        starts.files.insert(id, file.as_path().to_owned());

        Ok(Start {
            id,
            starts: Arc::clone(&self.starts),
            klippy: self.klippy.clone(),
            stats_before: self.klippy.read(stats_of),
        })
    }

    fn current_given(&self, starts: &Starts) -> Option<CurrentPrint> {
        self.klippy.read(CurrentPrint::told_by).or_else(|| {
            let file = starts.files.values().next()?;

            Some(CurrentPrint {
                stage: PrintStage::Starting,
                file: Some(file.clone()),
            })
        })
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
    starts: Arc<Mutex<Starts>>,
    klippy: Klippy,
    stats_before: Option<Value>,
}

impl Start {
    pub fn remember_until_status_shows_it(self) {
        tokio::spawn(async move {
            let mut snapshots = self.klippy.watch();

            let shows = snapshots.wait_for(|snapshot| {
                snapshot.state != KlippyState::Ready || stats_of(snapshot) != self.stats_before
            });

            let _ = timeout(LONGEST_UNTIL_STATUS_SHOWS_A_START, shows)
                .await
                .is_ok();
        });
    }
}

impl Drop for Start {
    fn drop(&mut self) {
        self.starts.lock().files.remove(&self.id);
    }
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

    fn told(state: KlippyState, status: Value) -> Option<CurrentPrint> {
        CurrentPrint::told_by(&Snapshot {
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

            let refusal = self.print.start(&wanted, &files).unwrap_err();

            self.refusals.lock().push(refusal.to_string());
            self.print.in_use()
        }
    }

    #[tokio::test]
    async fn a_file_that_is_being_deleted_is_not_started_and_leaves_no_print_behind() {
        let folder = tempfile::tempdir().unwrap();
        let usage = Arc::new(StartingMidway {
            print: PrintWatch::new(Klippy::start(folder.path().join("nobody.sock"))),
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
