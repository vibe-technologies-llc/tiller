use tiller_protocol::{
    calls::lights::{LightsStatus, StripNow},
    lights::{Look, Rgbw, Shows, Stage, StageNow},
};
use tiller_theme::Colour;

use crate::{
    format,
    readable::readable,
    spools::name_of_a_colour,
    tell_apart::{Named, tell_apart},
};

const LONGEST_NAME: usize = 64;
const DIM_BELOW: u8 = 80;

pub(super) const EVERY_LOOK: [Shows; 7] = [
    Shows::Dark,
    Shows::Still,
    Shows::Bar,
    Shows::Breathe,
    Shows::Blink,
    Shows::Chase,
    Shows::Rainbow,
];

pub(super) const EVERY_STAGE: [Stage; 6] = [
    Stage::Idle,
    Stage::Heating,
    Stage::Printing,
    Stage::Paused,
    Stage::Failed,
    Stage::Done,
];

pub(super) fn capitalised(words: &str) -> String {
    let mut letters = words.chars();

    letters
        .next()
        .map_or_default(|first| first.to_uppercase().chain(letters).collect::<String>())
}

pub(super) fn stage_name(stage: Stage) -> &'static str {
    match stage {
        Stage::Idle => "Idle",
        Stage::Heating => "Heating",
        Stage::Printing => "Printing",
        Stage::Paused => "Paused",
        Stage::Failed => "Failed",
        Stage::Done => "Done",
    }
}

pub(super) fn while_at(stage: Stage) -> &'static str {
    match stage {
        Stage::Idle => "While idle",
        Stage::Heating => "While heating",
        Stage::Printing => "While printing",
        Stage::Paused => "While paused",
        Stage::Failed => "After a failure",
        Stage::Done => "When done",
    }
}

pub(super) fn has_progress(stage: Stage) -> bool {
    matches!(stage, Stage::Heating | Stage::Printing | Stage::Paused)
}

pub(super) fn now_in_words(now: StageNow) -> String {
    let words = match now.stage {
        Stage::Idle => "Nothing is printing.",
        Stage::Heating => "The printer is heating",
        Stage::Printing => "The printer is printing",
        Stage::Paused => "The print is paused",
        Stage::Failed => "The print failed, or Klipper has shut down.",
        Stage::Done => "The print is done.",
    };

    if has_progress(now.stage) {
        format!("{words}, {}.", format::whole_progress(now.progress))
    } else {
        words.to_owned()
    }
}

pub(super) fn look_name(shows: Shows) -> &'static str {
    match shows {
        Shows::Dark => "Dark",
        Shows::Still => "One colour",
        Shows::Bar => "Bar",
        Shows::Breathe => "Breathes",
        Shows::Blink => "Blinks",
        Shows::Chase => "Runs",
        Shows::Rainbow => "Rainbow",
    }
}

pub(super) fn has_a_colour(shows: Shows) -> bool {
    !matches!(shows, Shows::Dark | Shows::Rainbow)
}

pub(super) fn has_a_background(shows: Shows) -> bool {
    matches!(
        shows,
        Shows::Bar | Shows::Breathe | Shows::Blink | Shows::Chase
    )
}

pub(super) fn moves(shows: Shows) -> bool {
    matches!(
        shows,
        Shows::Breathe | Shows::Blink | Shows::Chase | Shows::Rainbow
    )
}

pub(super) fn look_in_words(look: Look) -> String {
    let colour = colour_name(look.color);

    match look.shows {
        Shows::Dark => "dark".to_owned(),
        Shows::Still => colour,
        Shows::Bar => format!("a bar in {colour}"),
        Shows::Breathe => format!("breathes in {colour}"),
        Shows::Blink => format!("blinks in {colour}"),
        Shows::Chase => format!("{colour} lights that run"),
        Shows::Rainbow => "a rainbow".to_owned(),
    }
}

pub(super) fn on_screen(colour: Rgbw) -> [u8; 3] {
    let shown = colour.on_a_strip_without_white();

    [shown.red, shown.green, shown.blue]
}

pub(super) fn colour_name(colour: Rgbw) -> String {
    let [red, green, blue] = on_screen(colour);

    let brightest = red.max(green).max(blue);

    if brightest == 0 {
        return "dark".to_owned();
    }

    let at_full = |channel: u8| {
        let level = u16::from(channel) * 255 / u16::from(brightest);

        u8::try_from(level).unwrap_or(u8::MAX)
    };
    let name = name_of_a_colour(Colour {
        red: at_full(red),
        green: at_full(green),
        blue: at_full(blue),
    });

    if brightest < DIM_BELOW {
        format!("dim {name}")
    } else {
        name.to_owned()
    }
}

struct NamedStrip<'a> {
    strip: &'a str,
    name: String,
}

impl Named for NamedStrip<'_> {
    fn object(&self) -> &str {
        self.strip
    }

    fn name(&mut self) -> &mut String {
        &mut self.name
    }
}

pub(super) fn fit_to_read(name: &str) -> String {
    readable(name, LONGEST_NAME)
}

pub(super) fn name_of_a_strip(status: &LightsStatus, strip: &str) -> String {
    let mut named = status
        .strips
        .iter()
        .map(|known| NamedStrip {
            strip: &known.strip,
            name: fit_to_read(&known.name),
        })
        .collect::<Vec<_>>();

    tell_apart(&mut named);

    named
        .into_iter()
        .find(|known| known.strip == strip)
        .map_or_else(|| fit_to_read(strip), |known| known.name)
}

pub(super) fn strip_called<'a>(status: &'a LightsStatus, strip: &str) -> Option<&'a StripNow> {
    status.strips.iter().find(|known| known.strip == strip)
}
