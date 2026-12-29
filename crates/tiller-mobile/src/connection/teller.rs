use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use tiller_client::{Likeness, Page, Phase, Topic};
use tiller_link::Standing;
use tiller_protocol::{KlippyState, objects::JobState};

use super::{bell::Woken, core::Core, offered_pages, view::View};
use crate::{
    MobileError, PrinterArea, PrinterListener, ShownByHand, ShownDashboard, ShownJobCard,
    ShownMacro, ShownMovement, ShownNotice, ShownOutputs, ShownPrint, ShownSignIn, ShownStanding,
    ShownTemperatures, shown::ConsoleMark,
};

const THREAD_NAME: &str = "tiller-teller";
const A_COUNTDOWNS_STEP: Duration = Duration::from_secs(1);

#[derive(PartialEq)]
struct Picture {
    standing: ShownStanding,
    dashboard: ShownDashboard,
    print: Option<ShownPrint>,
    job: ShownJobCard,
    by_hand: Option<ShownByHand>,
    temperatures: ShownTemperatures,
    movement: ShownMovement,
    outputs: ShownOutputs,
    macros: Vec<ShownMacro>,
    console: ConsoleMark,
    notices: Vec<ShownNotice>,
    likeness: Option<Likeness>,
    sign_in: ShownSignIn,
    credential: Option<String>,
    pass: Option<String>,
    pages: Vec<(PrinterArea, Mark)>,
    offered: Vec<Page>,
    pictures: u64,
    checks: u64,
}

#[derive(PartialEq)]
struct Mark {
    circumstances: Circumstances,
    topics: u64,
    wish: u64,
    of_its_own: u64,
}

#[derive(Clone, Copy, PartialEq)]
struct Circumstances {
    phase: Phase,
    klippy: KlippyState,
    job: JobState,
    is_paused: bool,
    is_old: bool,
    turns: u64,
}

pub fn start(core: Arc<Core>, listener: Box<dyn PrinterListener>) -> Result<(), MobileError> {
    thread::Builder::new()
        .name(THREAD_NAME.to_owned())
        .spawn(move || tell(&core, &*listener))
        .map(drop)
        .map_err(MobileError::ThreadNotStarted)
}

fn tell(core: &Arc<Core>, listener: &dyn PrinterListener) {
    let mut last = None;
    let mut look_again = None;

    while let Some(woken) = core.bell.wait(look_again) {
        if woken == Woken::Anew {
            last = None;
        }

        let until_released = core.let_go_of_what_has_settled();
        let notices = core.notices();
        let likeness = core.likeness();
        let credential = core.credential().and_then(|kept| kept.to_be_kept());
        let pass = core.pass().and_then(|kept| kept.to_be_kept());
        let is_protected = core.is_answering_at().0.is_protected_on_the_way();
        let viewer = core.follow_the_viewer();
        let pictures = core.painter.changes();

        let (mut picture, until_counted) = core.look(|view| {
            (
                Picture::of(
                    view,
                    notices,
                    likeness,
                    credential,
                    pass,
                    is_protected,
                    viewer,
                ),
                is_counting(view).then_some(A_COUNTDOWNS_STEP),
            )
        });

        picture.pictures = pictures;

        let areas = picture.unlike(last.as_ref());

        last = Some(picture);
        look_again = until_released
            .into_iter()
            .chain(until_counted)
            .min()
            .map(|wait| Instant::now() + wait);

        if !areas.is_empty() {
            core.bell.ring(|| listener.changed(areas));
        }
    }
}

fn is_counting(view: &View) -> bool {
    matches!(view.standing, Standing::Waiting { .. }) || view.is_old()
}

impl Picture {
    fn of(
        view: &View,
        notices: Vec<ShownNotice>,
        likeness: Option<Likeness>,
        credential: Option<String>,
        pass: Option<String>,
        is_protected: bool,
        viewer: u64,
    ) -> Self {
        Self {
            standing: ShownStanding::of(view),
            dashboard: ShownDashboard::of(view),
            print: ShownPrint::of(view),
            job: ShownJobCard::of(view),
            by_hand: ShownByHand::of(view),
            temperatures: ShownTemperatures::of(view),
            movement: ShownMovement::of(view),
            outputs: ShownOutputs::of(view),
            macros: ShownMacro::all(view),
            console: ConsoleMark::of(view),
            notices,
            likeness,
            sign_in: ShownSignIn::of(view, is_protected),
            credential,
            pass,
            pages: marks(view, viewer),
            offered: offered_pages(view.session),
            pictures: 0,
            checks: view.desk.ticks_of(&[Topic::Checks]),
        }
    }

    fn unlike(&self, last: Option<&Self>) -> Vec<PrinterArea> {
        let differs = |is_the_same: fn(&Self, &Self) -> bool| {
            last.is_none_or(|last| !is_the_same(self, last))
        };

        [
            (
                PrinterArea::Standing,
                differs(|one, other| one.standing == other.standing),
            ),
            (
                PrinterArea::Dashboard,
                differs(|one, other| one.dashboard == other.dashboard),
            ),
            (
                PrinterArea::Print,
                differs(|one, other| one.print == other.print && one.job == other.job),
            ),
            (
                PrinterArea::ByHand,
                differs(|one, other| one.by_hand == other.by_hand),
            ),
            (
                PrinterArea::Temperatures,
                differs(|one, other| one.temperatures == other.temperatures),
            ),
            (
                PrinterArea::Movement,
                differs(|one, other| one.movement == other.movement),
            ),
            (
                PrinterArea::Outputs,
                differs(|one, other| one.outputs == other.outputs),
            ),
            (
                PrinterArea::Macros,
                differs(|one, other| one.macros == other.macros),
            ),
            (
                PrinterArea::Console,
                differs(|one, other| one.console == other.console),
            ),
            (
                PrinterArea::Notices,
                differs(|one, other| one.notices == other.notices),
            ),
            (
                PrinterArea::Likeness,
                differs(|one, other| one.likeness == other.likeness),
            ),
            (
                PrinterArea::SignIn,
                differs(|one, other| one.sign_in == other.sign_in),
            ),
            (
                PrinterArea::Questions,
                differs(|one, other| one.checks == other.checks),
            ),
            (
                PrinterArea::Pages,
                differs(|one, other| one.offered == other.offered),
            ),
            (
                PrinterArea::Credential,
                differs(|one, other| one.credential == other.credential),
            ),
            (
                PrinterArea::Pass,
                differs(|one, other| one.pass == other.pass),
            ),
        ]
        .into_iter()
        .chain([(
            PrinterArea::Picture,
            self.pictures != last.map_or(0, |last| last.pictures),
        )])
        .filter_map(|(area, has_changed)| has_changed.then_some(area))
        .chain(self.pages.iter().filter_map(|(area, mark)| {
            let was = last.and_then(|last| last.pages.iter().find(|(known, _)| known == area));

            was.is_none_or(|(_, known)| known != mark).then_some(*area)
        }))
        .collect()
    }
}

fn marks(view: &View, viewer: u64) -> Vec<(PrinterArea, Mark)> {
    let wishes = view.wishes;
    let printer = view.printer();
    let circumstances = Circumstances {
        phase: view.session.phase(),
        klippy: printer.klippy().state,
        job: printer.job().state,
        is_paused: printer.is_paused(),
        is_old: view.is_old(),
        turns: view.desk.turns(),
    };

    let mark = |area, topics: &[Topic], of_its_own: u64| {
        wishes.times_asked_for(area).map(|wish| {
            let mark = Mark {
                circumstances,
                topics: view.desk.ticks_of(topics),
                wish,
                of_its_own,
            };

            (area, mark)
        })
    };

    [
        mark(PrinterArea::Files, &[Topic::Files, Topic::Prints], 0),
        mark(PrinterArea::Queue, &[Topic::Queue], 0),
        mark(PrinterArea::History, &[Topic::Prints, Topic::Units], 0),
        mark(PrinterArea::BedMesh, &[Topic::Mesh], 0),
        mark(PrinterArea::Viewer, &[Topic::Files], viewer),
        mark(PrinterArea::Cameras, &[Topic::Cameras], 0),
        mark(PrinterArea::Timelapse, &[Topic::Timelapse, Topic::Files], 0),
        mark(PrinterArea::Lights, &[Topic::Lights], 0),
        mark(
            PrinterArea::Machine,
            &[
                Topic::Machine,
                Topic::Load,
                Topic::Updates,
                Topic::UpdateSteps,
                Topic::Power,
                Topic::Files,
            ],
            0,
        ),
        mark(
            PrinterArea::Settings,
            &[Topic::Settings, Topic::Units, Topic::Cameras, Topic::Spools],
            0,
        ),
        mark(
            PrinterArea::TemperatureCurves,
            &[Topic::Temperatures, Topic::Sensors, Topic::Units],
            0,
        ),
        mark(PrinterArea::Spools, &[Topic::Spools], 0),
        mark(PrinterArea::Receivers, &[Topic::Receivers], 0),
        mark(PrinterArea::Users, &[Topic::Users, Topic::ApiKey], 0),
    ]
    .into_iter()
    .flatten()
    .collect()
}
