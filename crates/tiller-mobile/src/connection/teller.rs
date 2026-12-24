use std::{
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use tiller_client::Likeness;
use tiller_link::Standing;

use super::{bell::Woken, core::Core, view::View};
use crate::{
    MobileError, PrinterArea, PrinterListener, ShownMacro, ShownMovement, ShownNotice,
    ShownOutputs, ShownPrint, ShownStanding, ShownTemperatures, shown::ConsoleMark,
};

const THREAD_NAME: &str = "tiller-teller";
const A_COUNTDOWNS_STEP: Duration = Duration::from_secs(1);

#[derive(PartialEq)]
struct Picture {
    standing: ShownStanding,
    print: Option<ShownPrint>,
    temperatures: ShownTemperatures,
    movement: ShownMovement,
    outputs: ShownOutputs,
    macros: Vec<ShownMacro>,
    console: ConsoleMark,
    notices: Vec<ShownNotice>,
    likeness: Option<Likeness>,
}

pub fn start(core: Arc<Core>, listener: Box<dyn PrinterListener>) -> Result<(), MobileError> {
    thread::Builder::new()
        .name(THREAD_NAME.to_owned())
        .spawn(move || tell(&core, &*listener))
        .map(drop)
        .map_err(MobileError::ThreadNotStarted)
}

fn tell(core: &Core, listener: &dyn PrinterListener) {
    let mut last = None;
    let mut look_again = None;

    while let Some(woken) = core.bell.wait(look_again) {
        if woken == Woken::Anew {
            last = None;
        }

        let until_released = core.let_go_of_what_has_settled();
        let notices = core.notices();
        let likeness = core.likeness();

        let (picture, until_counted) = core.look(|view| {
            (
                Picture::of(view, notices, likeness),
                is_counting(view).then_some(A_COUNTDOWNS_STEP),
            )
        });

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
    fn of(view: &View, notices: Vec<ShownNotice>, likeness: Option<Likeness>) -> Self {
        Self {
            standing: ShownStanding::of(view),
            print: ShownPrint::of(view),
            temperatures: ShownTemperatures::of(view),
            movement: ShownMovement::of(view),
            outputs: ShownOutputs::of(view),
            macros: ShownMacro::all(view),
            console: ConsoleMark::of(view),
            notices,
            likeness,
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
                PrinterArea::Print,
                differs(|one, other| one.print == other.print),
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
        ]
        .into_iter()
        .filter_map(|(area, has_changed)| has_changed.then_some(area))
        .collect()
    }
}
