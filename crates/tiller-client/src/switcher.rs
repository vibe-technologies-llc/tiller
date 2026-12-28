mod rank;

use std::{cmp::Reverse, ops::Range};

use self::rank::{Rank, Wanted};
use crate::{
    Depth, FilePath, Icon, OverviewRow, Page, Phase, Session, SetupHead, format, plain::plain,
};

const MOST_ROWS: usize = 50;
const TOOLPATHS: &str = "Toolpaths";
const CAMERA_SETTINGS: &str = "Camera settings";
const ALL_PRINTERS_HOLD: &str = "Watch and stop each printer";
const SETUP_HOLDS: &str = "What Klipper’s configuration lacks";
const SETUP_ALSO_CALLED: [&str; 2] = ["Klipper setup", "Macros"];
const COMPONENT_OF_OURS: &str = "tiller";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Destination {
    Page(Page),
    AllPrinters,
    Printer(String),
    KlipperSetup,
    File(FilePath),
    Toolpaths(FilePath),
    Camera(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrinterElsewhere {
    pub key: String,
    pub name: String,
}

#[derive(Clone, Copy)]
pub struct SwitcherAround<'a> {
    pub session: &'a Session,
    pub here: Option<&'a Destination>,
    pub printers: &'a [PrinterElsewhere],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwitcherRow {
    pub icon: Icon,
    pub title: String,
    pub detail: Option<String>,
    pub group: &'static str,
    pub destination: Destination,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Switcher {
    typed: String,
    rows: Vec<SwitcherRow>,
    reached: usize,
    is_reading: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Group {
    Pages,
    Printers,
    Cameras,
    Files,
}

struct Candidate {
    rank: Rank,
    group: Group,
    place: usize,
    row: SwitcherRow,
}

impl Group {
    fn title(self) -> &'static str {
        match self {
            Self::Pages => "Pages",
            Self::Printers => "Printers",
            Self::Cameras => "Cameras",
            Self::Files => "Files",
        }
    }

    fn row(
        self,
        icon: Icon,
        title: impl Into<String>,
        detail: Option<String>,
        destination: Destination,
    ) -> SwitcherRow {
        SwitcherRow {
            icon,
            title: title.into(),
            detail,
            group: self.title(),
            destination,
        }
    }
}

impl Switcher {
    pub const TITLE: &str = "Go to";
    pub const BUTTON: &str = "Go to…";
    pub const PLACEHOLDER: &str = "A page, a file, a camera or a printer";
    pub const LIST: &str = "Places";
    pub const HINTS: [(&str, &str); 3] = [("↑ ↓", "choose"), ("Enter", "go"), ("Esc", "close")];
    const NOTHING: &str = "Nothing found. Try another name or fewer letters.";
    const NOTHING_YET: &str = "Nothing found so far. Still reading the files.";

    pub fn ask_for_what_it_lists(session: &mut Session) {
        session.look_into_folder(&FilePath::gcodes(), Depth::Below);
        session.read_cameras();
    }

    pub fn open(around: SwitcherAround<'_>) -> Self {
        let mut switcher = Self::default();

        switcher.look(around);
        switcher
    }

    pub fn text(&self) -> &str {
        &self.typed
    }

    pub fn rows(&self) -> &[SwitcherRow] {
        &self.rows
    }

    pub fn reached(&self) -> Option<usize> {
        (!self.rows.is_empty()).then_some(self.reached)
    }

    pub fn destination(&self) -> Option<&Destination> {
        self.destination_of(self.reached)
    }

    pub fn destination_of(&self, index: usize) -> Option<&Destination> {
        self.rows.get(index).map(|row| &row.destination)
    }

    pub fn groups(&self) -> Vec<(&'static str, Range<usize>)> {
        let mut groups: Vec<(&str, Range<usize>)> = Vec::new();

        for (index, row) in self.rows.iter().enumerate() {
            match groups.last_mut() {
                Some((title, within)) if *title == row.group => within.end = index + 1,
                _ => groups.push((row.group, index..index + 1)),
            }
        }

        groups
    }

    pub fn nothing(&self) -> Option<&'static str> {
        self.rows.is_empty().then_some(if self.is_reading {
            Self::NOTHING_YET
        } else {
            Self::NOTHING
        })
    }

    pub fn in_words(&self) -> String {
        self.nothing()
            .map_or_else(|| format::counted(self.rows.len(), "place"), str::to_owned)
    }

    pub fn typed(&mut self, text: &str, around: SwitcherAround<'_>) {
        text.clone_into(&mut self.typed);
        self.reached = 0;
        self.look(around);
    }

    pub fn look(&mut self, around: SwitcherAround<'_>) {
        let was_reached = (self.reached > 0)
            .then(|| self.destination().cloned())
            .flatten();

        self.rows = if self.typed.trim().is_empty() {
            unasked(around)
        } else {
            found(&Wanted::new(&self.typed), around)
        };
        self.is_reading = is_still_reading(around.session);
        self.reached = was_reached
            .and_then(|reached| self.rows.iter().position(|row| row.destination == reached))
            .unwrap_or_default();
    }

    pub fn up(&mut self) {
        self.reached = self
            .reached
            .checked_sub(1)
            .unwrap_or_else(|| self.rows.len().saturating_sub(1));
    }

    pub fn down(&mut self) {
        let next = self.reached + 1;

        self.reached = if next < self.rows.len() { next } else { 0 };
    }

    pub fn first(&mut self) {
        self.reached = 0;
    }

    pub fn last(&mut self) {
        self.reached = self.rows.len().saturating_sub(1);
    }
}

fn is_still_reading(session: &Session) -> bool {
    let files = session.files();

    matches!(session.phase(), Phase::Waiting | Phase::Live)
        && !files.is_absent()
        && files.problem().is_none()
        && !files.is_read_below(&FilePath::gcodes())
}

fn unasked(around: SwitcherAround<'_>) -> Vec<SwitcherRow> {
    let pages = Page::ALL
        .into_iter()
        .filter(|page| page.is_offered(around.session))
        .map(page_row);
    let all_printers = Group::Printers.row(
        Icon::Printer,
        OverviewRow::TITLE,
        Some(ALL_PRINTERS_HOLD.to_owned()),
        Destination::AllPrinters,
    );
    let others = around.printers.iter().map(printer_row);

    pages
        .chain([all_printers])
        .chain(others)
        .filter(|row| around.here != Some(&row.destination))
        .take(MOST_ROWS)
        .collect()
}

fn page_row(page: Page) -> SwitcherRow {
    Group::Pages.row(
        page.into(),
        page.title(),
        Some(holds(page).to_owned()),
        Destination::Page(page),
    )
}

fn printer_row(printer: &PrinterElsewhere) -> SwitcherRow {
    Group::Printers.row(
        Icon::Printer,
        printer.name.as_str(),
        (printer.name != printer.key).then(|| printer.key.clone()),
        Destination::Printer(printer.key.clone()),
    )
}

fn holds(page: Page) -> &'static str {
    match page {
        Page::Dashboard => "The print, temperatures and movement",
        Page::Files => "G-code, configuration and logs",
        Page::Queue => "Prints lined up",
        Page::History => "Finished prints and statistics",
        Page::Console => "Commands and what Klipper answers",
        Page::BedMesh => "The shape of the bed",
        Page::Viewer => "Toolpaths, layer by layer",
        Page::Cameras => "What the cameras see",
        Page::Timelapse => "Videos of prints",
        Page::Lights => "Strips that follow a print",
        Page::Machine => "Load, services, updates and power",
        Page::Settings => "Themes, units and presets",
    }
}

fn also_called(page: Page) -> &'static [&'static str] {
    match page {
        Page::Dashboard => &["Temperatures", "Heaters", "Movement", "Home"],
        Page::Files => &["G-code files", "Uploads", "Configuration"],
        Page::Queue => &["Jobs"],
        Page::History => &["Past prints", "Statistics"],
        Page::Console => &["Terminal", "Commands"],
        Page::BedMesh => &["Levelling", "Leveling"],
        Page::Viewer => &["Toolpaths", "Layers", "Preview"],
        Page::Cameras => &["Webcam"],
        Page::Timelapse => &["Videos"],
        Page::Lights => &["LEDs"],
        Page::Machine => &[
            "Updates", "Services", "Restart", "Shutdown", "Power", "Logs",
        ],
        Page::Settings => &["Themes", "Units", "Presets", "Notifications"],
    }
}

fn found(wanted: &Wanted, around: SwitcherAround<'_>) -> Vec<SwitcherRow> {
    let mut candidates = Vec::new();

    candidates.extend(pages(wanted, around.session));
    candidates.extend(printers(wanted, around.printers));
    candidates.extend(cameras(wanted, around.session));
    candidates.extend(files(wanted, around.session));
    candidates.sort_by_key(|candidate| (candidate.rank, candidate.group, candidate.place));
    candidates.truncate(MOST_ROWS);

    let mut seen = Vec::new();

    for candidate in &candidates {
        if !seen.contains(&candidate.group) {
            seen.push(candidate.group);
        }
    }

    candidates.sort_by_key(|candidate| seen.iter().position(|group| *group == candidate.group));

    candidates
        .into_iter()
        .map(|candidate| candidate.row)
        .collect()
}

fn pages<'a>(wanted: &'a Wanted, session: &'a Session) -> impl Iterator<Item = Candidate> + 'a {
    let offered = Page::ALL
        .into_iter()
        .filter(|page| page.is_offered(session))
        .enumerate()
        .filter_map(|(place, page)| {
            let names = [page.title()]
                .into_iter()
                .chain(also_called(page).iter().copied());

            Some(Candidate {
                rank: wanted.best_of(names)?,
                group: Group::Pages,
                place,
                row: page_row(page),
            })
        });
    let setup = session
        .has_component(COMPONENT_OF_OURS)
        .then(|| wanted.best_of([SetupHead::TITLE].into_iter().chain(SETUP_ALSO_CALLED)))
        .flatten()
        .map(|rank| Candidate {
            rank,
            group: Group::Pages,
            place: Page::ALL.len(),
            row: Group::Pages.row(
                Icon::Machine,
                SetupHead::TITLE,
                Some(SETUP_HOLDS.to_owned()),
                Destination::KlipperSetup,
            ),
        });

    offered.chain(setup)
}

fn printers<'a>(
    wanted: &'a Wanted,
    others: &'a [PrinterElsewhere],
) -> impl Iterator<Item = Candidate> + 'a {
    let all = wanted.best_of([OverviewRow::TITLE]).map(|rank| Candidate {
        rank,
        group: Group::Printers,
        place: 0,
        row: Group::Printers.row(
            Icon::Printer,
            OverviewRow::TITLE,
            Some(ALL_PRINTERS_HOLD.to_owned()),
            Destination::AllPrinters,
        ),
    });
    let each = others.iter().enumerate().filter_map(|(place, printer)| {
        Some(Candidate {
            rank: wanted.best_of([printer.name.as_str()])?,
            group: Group::Printers,
            place: place + 1,
            row: printer_row(printer),
        })
    });

    all.into_iter().chain(each)
}

fn cameras<'a>(wanted: &'a Wanted, session: &'a Session) -> impl Iterator<Item = Candidate> + 'a {
    let cameras = session.cameras();

    cameras
        .ours()
        .iter()
        .enumerate()
        .filter_map(move |(place, camera)| {
            let name = cameras.settings_as_changed(camera).name.as_str().to_owned();

            Some(Candidate {
                rank: wanted.best_of([name.as_str()])?,
                group: Group::Cameras,
                place,
                row: Group::Cameras.row(
                    Icon::Cameras,
                    name,
                    Some(CAMERA_SETTINGS.to_owned()),
                    Destination::Camera(camera.uid.clone()),
                ),
            })
        })
}

fn files(wanted: &Wanted, session: &Session) -> Vec<Candidate> {
    let gcodes = FilePath::gcodes();

    let mut matching: Vec<_> = session
        .files()
        .items_below(&gcodes)
        .filter(|item| item.path.is_a_gcode() && !is_hidden(&item.path, &gcodes))
        .filter_map(|item| {
            let name = item.name();
            let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);

            let rank = if wanted.names_an_ending() {
                wanted.best_of([stem, name])
            } else {
                wanted.best_of([stem])
            };

            Some((rank?, Reverse(item.modified), plain(name), item))
        })
        .collect();

    matching.sort_by(|one, other| (one.0, one.1, &one.2).cmp(&(other.0, other.1, &other.2)));
    matching.truncate(MOST_ROWS);

    let mut candidates = Vec::with_capacity(matching.len() + 1);

    for (rank, _, _, item) in matching {
        let folder = item.path.parent().filter(|folder| *folder != gcodes);
        let folder = folder
            .as_ref()
            .map(|folder| folder.in_its_root().to_owned());
        let is_first = candidates.is_empty();

        candidates.push(Candidate {
            rank,
            group: Group::Files,
            place: candidates.len(),
            row: Group::Files.row(
                Icon::File,
                item.name(),
                folder.clone(),
                Destination::File(item.path.clone()),
            ),
        });

        if is_first && item.path.has_toolpaths() {
            let detail = folder.map_or_else(
                || TOOLPATHS.to_owned(),
                |folder| format!("{TOOLPATHS} · {folder}"),
            );

            candidates.push(Candidate {
                rank,
                group: Group::Files,
                place: candidates.len(),
                row: Group::Files.row(
                    Icon::Viewer,
                    item.name(),
                    Some(detail),
                    Destination::Toolpaths(item.path.clone()),
                ),
            });
        }
    }

    candidates
}

fn is_hidden(path: &FilePath, root: &FilePath) -> bool {
    path.beneath(root)
        .is_some_and(|rest| rest.split('/').any(|segment| segment.starts_with('.')))
}
