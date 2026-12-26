use tiller_client::{
    CanRow, DeviceGroup, DeviceRow, Endstops, Load, Logs, MachineBlank, MachineDeed, MachineNote,
    Plot, PowerRow, Section, ServiceRow, Session, SetupHead, ShownRun, Tone, UpdateRow,
    UpdatesBlank, UpdatesHead,
};

use super::common::{ShownBlank, ShownFact};
use crate::{ShownButton, ShownTone, connection::View};

const WORDS_ONLY: Plot = Plot {
    width: 100.0,
    height: 100.0,
    span: std::time::Duration::from_mins(5),
};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownMachine {
    pub blank: Option<ShownBlank>,
    pub notes: Vec<ShownNote>,
    pub about: Option<ShownSection>,
    pub load: Vec<ShownLoad>,
    pub services: Option<Vec<ShownService>>,
    pub power: Option<Vec<ShownPowerDevice>>,
    pub endstops: Option<ShownEndstops>,
    pub ask_endstops: ShownButton,
    pub logs: Option<ShownLogs>,
    pub devices: Vec<ShownDeviceGroup>,
    pub can: Vec<ShownCanBus>,
    pub computer_buttons: Vec<ShownButton>,
    pub updates: Option<ShownUpdates>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownNote {
    pub tone: ShownTone,
    pub title: String,
    pub words: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownSection {
    pub title: String,
    pub facts: Vec<ShownFact>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLoad {
    pub name: String,
    pub now: String,
    pub beside: String,
    pub spoken: String,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownService {
    pub name: String,
    pub about: String,
    pub headline: String,
    pub tone: ShownTone,
    pub buttons: Vec<ShownButton>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownPowerDevice {
    pub name: String,
    pub about: String,
    pub is_on: Option<bool>,
    pub state: String,
    pub tone: ShownTone,
    pub trouble: Option<String>,
    pub afterwards: Option<String>,
    pub buttons: Vec<ShownButton>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownEndstops {
    pub asked: String,
    pub rows: Vec<ShownEndstop>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownEndstop {
    pub name: String,
    pub state: String,
    pub is_triggered: bool,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLogs {
    pub rows: Vec<ShownLog>,
    pub older: Option<String>,
    pub free: Option<String>,
    pub blank: Option<String>,
    pub roll_over: ShownButton,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownLog {
    pub name: String,
    pub size: String,
    pub changed: String,
    pub fetch: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownDeviceGroup {
    pub title: String,
    pub rows: Vec<ShownDevice>,
    pub blank: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownDevice {
    pub name: String,
    pub words: String,
    pub path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownCanBus {
    pub interface: String,
    pub words: String,
    pub look: ShownButton,
    pub boards: Option<Vec<ShownDevice>>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownUpdates {
    pub blank: Option<ShownBlank>,
    pub head: Option<ShownUpdatesHead>,
    pub rows: Vec<ShownProgram>,
    pub run: Option<ShownUpdateRun>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownUpdatesHead {
    pub headline: String,
    pub tone: ShownTone,
    pub words: String,
    pub buttons: Vec<ShownButton>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownProgram {
    pub name: String,
    pub title: String,
    pub versions: String,
    pub headline: String,
    pub tone: ShownTone,
    pub words: Vec<String>,
    pub commits: Vec<ShownCommit>,
    pub packages: Option<String>,
    pub more: Option<String>,
    pub buttons: Vec<ShownButton>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownCommit {
    pub sign: String,
    pub subject: String,
    pub about: String,
    pub tag: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownUpdateRun {
    pub headline: String,
    pub tone: ShownTone,
    pub words: String,
    pub earlier: Option<String>,
    pub lines: Vec<String>,
    pub is_under_way: bool,
}

impl ShownMachine {
    pub(crate) fn of(view: &View) -> Self {
        let session = view.session;

        Self {
            blank: MachineBlank::of(session)
                .map(|blank| ShownBlank::new(blank.title, blank.words, blank.can_try_again)),
            notes: MachineNote::all(session)
                .into_iter()
                .chain(where_klipper_is_set_up(session))
                .map(|note| ShownNote {
                    tone: note.tone.into(),
                    title: note.title,
                    words: note.words,
                })
                .collect(),
            about: Section::about_the_computer(session, view.seconds_east()).map(Into::into),
            load: Load::of(session, WORDS_ONLY).map_or_default(|load| {
                load.curves
                    .into_iter()
                    .map(|curve| ShownLoad {
                        name: curve.name.to_owned(),
                        now: curve.now,
                        beside: curve.beside,
                        spoken: curve.words,
                    })
                    .collect()
            }),
            services: ServiceRow::all(session).map(|rows| {
                rows.into_iter()
                    .map(|row| ShownService::of(view, row))
                    .collect()
            }),
            power: PowerRow::all(session).map(|rows| {
                rows.into_iter()
                    .map(|row| ShownPowerDevice::of(view, row))
                    .collect()
            }),
            endstops: Endstops::of(session, view.seconds_east()).map(|endstops| ShownEndstops {
                asked: endstops.asked,
                rows: endstops
                    .rows
                    .into_iter()
                    .map(|row| ShownEndstop {
                        name: row.name,
                        state: row.state.to_owned(),
                        is_triggered: row.is_triggered,
                    })
                    .collect(),
            }),
            ask_endstops: view.button(MachineDeed::AskEndstops.action()),
            logs: Logs::of(session, view.seconds_east()).map(|logs| ShownLogs {
                rows: logs
                    .rows
                    .into_iter()
                    .map(|row| ShownLog {
                        fetch: row.path.served_at(),
                        name: row.name,
                        size: row.size,
                        changed: row.changed,
                    })
                    .collect(),
                older: logs.older,
                free: logs.free,
                blank: logs.blank,
                roll_over: view.button(MachineDeed::RollKlippersLogOver.action()),
            }),
            devices: DeviceGroup::all(session)
                .into_iter()
                .map(|group| ShownDeviceGroup {
                    title: group.title.to_owned(),
                    rows: devices(group.rows),
                    blank: group.blank,
                })
                .collect(),
            can: CanRow::all(session)
                .into_iter()
                .map(|row| ShownCanBus {
                    look: view.button(row.deed.action()),
                    interface: row.interface,
                    words: row.words,
                    boards: row.boards.map(devices),
                })
                .collect(),
            computer_buttons: MachineDeed::over_the_computer(session)
                .into_iter()
                .map(|action| view.button(action))
                .collect(),
            updates: session.serves_updates().then(|| ShownUpdates::of(view)),
        }
    }
}

fn where_klipper_is_set_up(session: &Session) -> Option<MachineNote> {
    SetupHead::is_offered(session).then(|| MachineNote {
        tone: Tone::Quiet,
        title: SetupHead::TITLE.to_owned(),
        words: SetupHead::NOT_ON_A_PHONE.to_owned(),
    })
}

fn devices(rows: Vec<DeviceRow>) -> Vec<ShownDevice> {
    rows.into_iter()
        .map(|row| ShownDevice {
            name: row.name,
            words: row.words,
            path: row.path,
        })
        .collect()
}

impl From<Section> for ShownSection {
    fn from(section: Section) -> Self {
        Self {
            title: section.title.to_owned(),
            facts: section
                .facts
                .into_iter()
                .map(|(label, value)| ShownFact { label, value })
                .collect(),
        }
    }
}

impl ShownService {
    fn of(view: &View, row: ServiceRow) -> Self {
        Self {
            name: row.name,
            about: row.about.to_owned(),
            headline: row.headline.to_owned(),
            tone: row.tone.into(),
            buttons: row
                .deeds
                .into_iter()
                .map(|deed| view.button(deed.action()))
                .collect(),
        }
    }
}

impl ShownPowerDevice {
    fn of(view: &View, row: PowerRow) -> Self {
        let buttons = row
            .offered()
            .into_iter()
            .map(|deed| view.button(deed.action()))
            .collect();

        Self {
            buttons,
            name: row.name,
            about: row.about,
            is_on: row.is_on,
            state: row.state.to_owned(),
            tone: row.tone.into(),
            trouble: row.trouble.map(str::to_owned),
            afterwards: row.afterwards,
        }
    }
}

impl ShownUpdates {
    fn of(view: &View) -> Self {
        let session = view.session;

        Self {
            blank: UpdatesBlank::of(session)
                .map(|blank| ShownBlank::new(blank.title, blank.words, blank.can_try_again)),
            head: UpdatesHead::of(session).map(|head| ShownUpdatesHead {
                headline: head.headline,
                tone: head.tone.into(),
                words: head.words.to_owned(),
                buttons: head.deeds.iter().map(|deed| view.deed(deed)).collect(),
            }),
            rows: UpdateRow::all(session, view.seconds_east())
                .into_iter()
                .map(|row| ShownProgram::of(view, row))
                .collect(),
            run: ShownRun::of(session).map(|run| ShownUpdateRun {
                headline: run.headline,
                tone: run.tone.into(),
                words: run.words,
                earlier: run.earlier,
                lines: run.lines,
                is_under_way: run.is_under_way,
            }),
        }
    }
}

impl ShownProgram {
    fn of(view: &View, row: UpdateRow) -> Self {
        let buttons = std::iter::once(&row.first)
            .chain(&row.others)
            .map(|deed| view.deed(deed))
            .collect();

        Self {
            buttons,
            name: row.name,
            title: row.title,
            versions: row.versions,
            headline: row.headline,
            tone: row.tone.into(),
            words: row.words,
            commits: row
                .commits
                .into_iter()
                .map(|commit| ShownCommit {
                    sign: commit.sign,
                    subject: commit.subject,
                    about: commit.about,
                    tag: commit.tag,
                })
                .collect(),
            packages: row.packages,
            more: row.more,
        }
    }
}
