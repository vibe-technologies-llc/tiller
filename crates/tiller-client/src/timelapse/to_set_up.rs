use tiller_protocol::{KlippyState, calls::timelapse::TimelapseMode};

use crate::{Phase, Session};

const TAKES_A_PICTURE: &str = "TIMELAPSE_TAKE_FRAME";
const LONG_ENOUGH_FOR_A_LAYER: u64 = 120;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToSetUp {
    pub title: &'static str,
    pub words: &'static str,
    pub line: &'static str,
    pub is_done_in_the_setup: bool,
}

impl ToSetUp {
    pub fn of(session: &Session) -> Option<Self> {
        let timelapse = session.timelapse();
        let printer = session.printer();
        let settings = timelapse.settings();

        let klipper_answers =
            session.phase() == Phase::Live && printer.klippy().state == KlippyState::Ready;

        if !timelapse.is_known() || !settings.enabled || !klipper_answers {
            return None;
        }

        let by_layer = settings.mode == TimelapseMode::LayerMacro;
        let has_the_macros = printer.find_macro(TAKES_A_PICTURE).is_some();

        if !timelapse.is_ours() {
            return (!has_the_macros).then_some(Self {
                title: "Klipper lacks the macros for it",
                words: "Without them no picture is taken. Put timelapse.cfg of moonraker-timelapse beside \
                        printer.cfg and this line into printer.cfg, then restart Klipper. The slicer has to \
                        call TIMELAPSE_TAKE_FRAME at every change of layer.",
                line: "[include timelapse.cfg]",
                is_done_in_the_setup: false,
            });
        }

        if by_layer && settings.parkhead && !has_the_macros {
            return Some(Self {
                title: "The nozzle is not parked yet",
                words: "Klipper lacks the macros for it. Pictures are taken all the same. \
                        \"Set up Klipper\", under Machine on the website and in the desktop app, puts \
                        tiller-timelapse.cfg beside printer.cfg and a line into it, once you have read it.",
                line: "[include tiller-timelapse.cfg]",
                is_done_in_the_setup: true,
            });
        }

        (by_layer && says_nothing_of_its_layers(session)).then_some(Self {
            title: "This print does not tell its layers",
            words: "So no picture is taken. Put this line where the slicer changes the layer, slice the file \
                    again, or take pictures by the clock.",
            line: "SET_PRINT_STATS_INFO CURRENT_LAYER={layer_num + 1}",
            is_done_in_the_setup: false,
        })
    }
}

fn says_nothing_of_its_layers(session: &Session) -> bool {
    let printer = session.printer();
    let recorded = session.timelapse().recorded();

    let tells_a_layer = printer
        .raw("print_stats")
        .and_then(|stats| stats.pointer("/info/current_layer"))
        .is_some_and(|layer| !layer.is_null());

    printer.has_a_job()
        && recorded.is_recording == Some(false)
        && !tells_a_layer
        && printer.job().elapsed.as_secs() >= LONG_ENOUGH_FOR_A_LAYER
}
