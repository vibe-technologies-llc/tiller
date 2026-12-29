use super::{
    own_tests::OwnTest,
    problem::{ArcTrouble, ConfigProblem, HeatBound, Problem, TemplateTrouble},
};
use crate::language::units::{Unit, plain};

const NOZZLE: &str = "extruder";
const BED: &str = "heater_bed";
const MINUTE: f64 = 60.0;

impl Problem {
    pub fn title(&self) -> String {
        match self {
            Self::Configuration(problem) => problem.title().to_owned(),
            Self::UnknownInstruction { name, .. } => format!("{name} is not known"),
            Self::MisnumberedInstruction { name, meant } => format!("{name} is not {meant}"),
            Self::OtherPrintersInstruction { name, .. } => format!("Klipper has no {name}"),
            Self::RefusedInstruction { name, .. } => format!("Klipper refuses {name}"),
            Self::MissingSection { name, .. } => format!("{name} is not set up on this printer"),
            Self::CommentWithHash => "A comment Klipper does not see as one".to_owned(),
            Self::NotAnInstruction { .. } => "Not an instruction".to_owned(),
            Self::LastLineNotEnded => "The last line is not carried out".to_owned(),

            Self::NotANumber {
                name,
                parameter,
                written,
            } => format!("{parameter} of {name} is “{written}”, not a number"),

            Self::NoValue { name, parameter } => format!("{parameter} of {name} has no value"),
            Self::NoEqualsSign { name, written } => format!("“{written}” after {name} has no ="),
            Self::OpenQuote { name } => format!("A quote after {name} is never closed"),

            Self::MissingParameter { name, parameter } => {
                format!("{name} is missing its {parameter}")
            }

            Self::UnknownParameter {
                name, parameter, ..
            } => format!("{name} knows no {parameter}"),

            Self::NoSpeed { .. } => "A move without speed".to_owned(),
            Self::ArcRefused(_) => "An arc Klipper cannot draw".to_owned(),
            Self::BrokenTemplate(_) => "The template is broken".to_owned(),
            Self::ObjectNotEnded { object } => format!("The object {object} never ends"),

            Self::ObjectNotBegun { object } => object.as_ref().map_or_else(
                || "An object ends that never began".to_owned(),
                |object| format!("The object {object} ends without having begun"),
            ),

            Self::AnotherObjectEnded { open, ended } => {
                format!("{ended} ends while {open} is being printed")
            }

            Self::TooHot { heater, asked, .. } => {
                format!("{} °C is too hot for {}", plain(*asked), called(heater))
            }

            Self::TooCold { heater, asked, .. } => {
                format!("{} °C is too cold for {}", plain(*asked), called(heater))
            }

            Self::NoSuchHeater { heater, .. } => format!("There is no heater called {heater}"),
            Self::PushesColdFilament { .. } => "Filament pushed through a cold nozzle".to_owned(),

            Self::PushesWithoutWaiting { .. } => {
                "Filament pushed without waiting for the heat".to_owned()
            }

            Self::PrintsWhileCooling { .. } => {
                "Printing goes on after the nozzle was switched off".to_owned()
            }

            Self::MovesUnhomed { axis } => format!("{} moves before homing", axis.letter()),

            Self::LeavesTheAxis { axis, to, .. } => {
                format!("{} {} mm is out of reach", axis.letter(), plain(*to))
            }

            Self::LeavesTheCircle { .. } => "A move past the edge of the round bed".to_owned(),
            Self::IntoTheBed { .. } => "The nozzle goes into the bed".to_owned(),
            Self::ScrapesTheBed { .. } => "The nozzle scrapes over the bed".to_owned(),
            Self::ThroughThePrint { .. } => "The nozzle runs into the print".to_owned(),
            Self::LowersOntoThePrint { name, .. } => format!("{name} comes down over the print"),

            Self::TooMuchAtOnce { length, .. } => {
                format!("{} mm of filament in one go", plain(length.abs()))
            }

            Self::LineTooThick { .. } => "Far too much filament for one line".to_owned(),
            Self::TotalsTakenForSteps => "Filament totals are taken for single amounts".to_owned(),

            Self::StepsTakenForTotals => {
                "Single amounts of filament are taken for totals".to_owned()
            }

            Self::HotAndStill { .. } => "The hot nozzle stands still for long".to_owned(),
            Self::LeftOn { heater, .. } => format!("Nothing turns {} off", called(heater)),
            Self::HotendFanOff { fan } => format!("The fan {fan} is switched off while it is hot"),
            Self::TooFast { .. } => "Faster than this printer is set up for".to_owned(),

            Self::RaisesTheSpeed { .. } => {
                "A higher top speed than this printer is set up for".to_owned()
            }

            Self::TooQuick { .. } => "More acceleration than this printer is set up for".to_owned(),
            Self::EndsThePrint { name } => format!("{name} ends the print"),
            Self::MovesUnchecked { name } => format!("{name} switches a protection off"),

            Self::TooMuchCurrent { stepper, .. } => {
                format!("More current for {stepper} than set up")
            }

            Self::MotorOffWhilePrinting { stepper } => {
                format!("{stepper} is switched off in the middle of the print")
            }

            Self::CalibratesWhilePrinting { name } => format!("{name} in the middle of a print"),
            Self::OwnTestFailed { test, .. } => format!("Your own test: {}", test.title()),
        }
    }

    pub fn explanation(&self) -> String {
        match self {
            Self::Configuration(problem) => problem.explanation().to_owned(),
            Self::UnknownInstruction { nearest, .. } => format!(
                "Klipper says that it does not know it and goes on with the next line, so whatever it was for does not happen.{}",
                did_you_mean(nearest.as_deref())
            ),

            Self::MisnumberedInstruction { name, meant } => format!(
                "Klipper does not take {name} for {meant}: it leaves the line out. A move that is left out is missing from the print."
            ),

            Self::OtherPrintersInstruction { instead, .. } => format!(
                "Printers with other firmware know it. Klipper says that it does not and goes on. Instead: {instead}."
            ),

            Self::RefusedInstruction { instead, .. } => {
                format!("Klipper answers it with an error, which ends a print. Instead: {instead}.")
            }

            Self::MissingSection { section, .. } => format!(
                "Klipper only knows it with {} in the printer's configuration. Without that it leaves the line out and goes on.",
                sections_in_words(section)
            ),

            Self::CommentWithHash => "In a file only a semicolon begins a comment. Klipper takes this for an instruction it does not know.".to_owned(),
            Self::NotAnInstruction { written } => format!("Klipper can make nothing of “{written}”. It says so and goes on with the next line."),
            Self::LastLineNotEnded => "While printing a file Klipper only carries out lines that end with a line break, and this last one has none.".to_owned(),
            Self::NotANumber { .. } => "Klipper needs a number here. It refuses the line, and the print ends.".to_owned(),
            Self::NoValue { .. } => "Klipper needs a number right behind it. It refuses the line, and the print ends.".to_owned(),
            Self::NoEqualsSign { .. } => "Here Klipper reads only names with a value, such as SPEED=0.5. It refuses the line, and the print ends.".to_owned(),
            Self::OpenQuote { .. } => "Klipper looks for the second quote, does not find it and refuses the line, which ends the print.".to_owned(),
            Self::MissingParameter { parameter, .. } => format!("Klipper cannot do it without {parameter}. It refuses the line, and the print ends."),

            Self::UnknownParameter { nearest, .. } => format!(
                "Klipper passes over it without a word, as if it were not there.{}",
                did_you_mean(nearest.as_deref())
            ),

            Self::NoSpeed { written } => format!("The speed is given as {written}, and has to be more than 0. Klipper refuses the line, and the print ends."),

            Self::ArcRefused(trouble) => match trouble {
                ArcTrouble::AfterRelative => "Klipper draws arcs only while positions are places on the bed. After G91 it refuses them, and the print ends. G90 goes back.",
                ArcTrouble::Radius => "The arc is given by a radius R, which Klipper refuses. It needs the centre, as I and J. Have the slicer write straight lines, or arcs for Klipper.",
                ArcTrouble::NoCentre => "The centre of the arc is missing. Klipper needs I or J that is not 0, refuses the line without it, and the print ends.",
            }
            .to_owned(),

            Self::BrokenTemplate(trouble) => match trouble {
                TemplateTrouble::NeverClosed => "A brace is opened and never closed. Klipper does not start with a macro like this.".to_owned(),
                TemplateTrouble::BlockNeverEnds { block } => format!("“{block}” begins a part that never ends: “end{block}” is missing. Klipper does not start with a macro like this."),
                TemplateTrouble::EndsNothing { ending } => format!("“{ending}” stands where nothing is open that it could belong to. Klipper does not start with a macro like this."),
                TemplateTrouble::NotUnderstood { reason } => format!("The template cannot be read: {reason}. Klipper would most likely not start with it."),
            },

            Self::ObjectNotEnded { .. } => "Everything after it counts as part of this object. Leaving the object out of the print would leave out all of that too.".to_owned(),
            Self::ObjectNotBegun { .. } => "The lines before it belong to no object, so they stay in the print when the object is left out.".to_owned(),
            Self::AnotherObjectEnded { .. } => "The names do not fit together, so leaving one of the two out may leave out lines of the other.".to_owned(),

            Self::TooHot { highest, .. } => match highest {
                HeatBound::Printer(highest) => format!("This printer allows {} °C at most. Klipper refuses the line, and the print ends.", plain(*highest)),
                HeatBound::Reason(highest) => format!("Hardly any printer is built for more than {} °C here. It looks like a slip of the keys. Too much heat melts parts and can start a fire.", plain(*highest)),
            },

            Self::TooCold { lowest, .. } => format!("The lowest this printer allows is {} °C, or 0 for off. Klipper refuses the line, and the print ends.", plain(*lowest)),
            Self::NoSuchHeater { nearest, .. } => format!("Klipper refuses the line, and the print ends.{}", did_you_mean(nearest.as_deref())),

            Self::PushesColdFilament { asked, needed, .. } => {
                let why = match (asked, needed) {
                    (Some(asked), _) if *asked <= 0.0 => "The nozzle is switched off here.".to_owned(),
                    (Some(asked), Some(needed)) => format!("The nozzle is set to {} °C, and Klipper wants {} °C before it moves filament.", plain(*asked), plain(*needed)),
                    (Some(asked), None) => format!("The nozzle is set to only {} °C.", plain(*asked)),
                    (None, _) => "Nothing before this heats the nozzle. If it is not hot from before, it is cold.".to_owned(),
                };

                format!("{why} Klipper refuses to push filament through a cold nozzle, since it would grind it down, and the print ends. `M109` heats the nozzle and waits.")
            }

            Self::PushesWithoutWaiting { asked, .. } => format!("The nozzle is set to {} °C, but nothing waits until it is there. If it is still too cold, Klipper refuses and the print ends. `M109` heats and waits.", plain(*asked)),
            Self::PrintsWhileCooling { .. } => "The nozzle was hot before and cools down from here. Before long it is too cold, Klipper refuses, and the print ends unfinished.".to_owned(),
            Self::MovesUnhomed { .. } => "The printer does not know yet where the head is. Klipper refuses to move it, and the print ends. `G28` finds out.".to_owned(),
            Self::LeavesTheAxis { end, .. } => format!("This axis ends at {} mm. Klipper refuses to go past it, and the print ends. Perhaps the file was sliced for another printer.", plain(*end)),
            Self::LeavesTheCircle { distance, radius } => format!("It ends {} mm from the middle, and the printer reaches {} mm. Klipper refuses it, and the print ends.", plain(*distance), plain(*radius)),
            Self::IntoTheBed { height } => format!("The height is {} mm, which is below the surface of the bed. The nozzle presses into the bed and can damage both.", plain(*height)),
            Self::ScrapesTheBed { height } => format!("The head travels fast at a height of {} mm, with the nozzle all but touching the bed. It can scratch the bed. Raise it first, by 2 mm or more.", plain(*height)),
            Self::ThroughThePrint { height, printed } => format!("The head moves at a height of {} mm where the print is about {} mm high already. It can knock the print over, or break something. Raise it first.", plain(*height), plain(*printed)),
            Self::LowersOntoThePrint { printed, .. } => format!("The print is about {} mm high by now. The head comes down to find the bed, and can meet the print instead.", plain(*printed)),
            Self::TooMuchAtOnce { longest, .. } => format!("This printer moves {} mm at most without printing. Klipper refuses more, and the print ends.", plain(*longest)),
            Self::LineTooThick { area, largest } => format!("The line would be {} mm² thick, and this printer allows {} mm². Klipper refuses it, and the print ends. Often the amounts of filament are written one way and read the other: `M82` is for totals, `M83` for single amounts.", plain(rounded(*area)), plain(rounded(*largest))),
            Self::TotalsTakenForSteps => "The amounts of filament only ever grow, as if each were a total, but `M83` has every one of them pushed anew. That is far too much filament. If the file counts totals, it needs `M82`.".to_owned(),
            Self::StepsTakenForTotals => "Many lines are drawn and hardly any filament is pushed. The amounts look as if each were for one line, but `M82` has them read as totals. If so, the file needs `M83`, or nothing is printed.".to_owned(),
            Self::HotAndStill { seconds } => format!("It waits for {} minutes in one place with a hot nozzle. Filament oozes out and burns in, and what lies under the nozzle melts.", plain((seconds / MINUTE).round())),

            Self::LeftOn { heater, asked, idle_timeout } => {
                let until = idle_timeout.map_or_else(
                    || "until Klipper has been idle for some time, which is 10 minutes unless the printer is set up otherwise".to_owned(),
                    |timeout| format!("until Klipper has been idle for {} minutes", plain((timeout / MINUTE).round())),
                );

                format!("At the end of the file {} is still set to {} °C. It stays on {until}. `TURN_OFF_HEATERS` turns every heater off.", called(heater), plain(*asked))
            }

            Self::HotendFanOff { .. } => "By its name it cools the hotend. Without it the heat creeps up, softens the filament where it should stay firm, and the hotend clogs or its holder melts.".to_owned(),
            Self::TooFast { asked, fastest } => format!("{} are asked for, and the configuration allows {}. Klipper holds moves to what is set, so prints only take longer.", speed(*asked), speed(*fastest)),
            Self::RaisesTheSpeed { asked, configured } => format!("{} are allowed from here on, and the configuration says {}. Klipper takes what the file says. If motors lose steps, the print shifts.", speed(*asked), speed(*configured)),
            Self::TooQuick { asked, quickest } => format!("{} are asked for, and the configuration says {}. Klipper takes what the file says. If motors lose steps, the print shifts.", acceleration(*asked), acceleration(*quickest)),
            Self::EndsThePrint { .. } => "In a file it restarts or stops the printer, or is refused, and the print does not go on. It belongs at the console, when nothing is being printed.".to_owned(),
            Self::MovesUnchecked { .. } => "It is made for finding faults. Klipper no longer checks where the head is or how far it can go, so the next move can run into the bed or the end of an axis.".to_owned(),
            Self::TooMuchCurrent { asked, configured, .. } => format!("{} A are asked for, and the configuration gives this motor {} A. More makes the motor and its driver hotter, and too much damages them.", plain(*asked), plain(*configured)),
            Self::MotorOffWhilePrinting { .. } => "The motor lets go, the axis can slip, and Klipper goes on as if it had not. The rest of the print is then shifted. Only homing puts it right.".to_owned(),
            Self::CalibratesWhilePrinting { .. } => "It takes some minutes, holds the hot nozzle where it is, and leaves the heater switched off. It belongs at the console, when nothing is being printed.".to_owned(),

            Self::OwnTestFailed { test, found } => match (test, found) {
                (OwnTest::NozzleAtMost(_) | OwnTest::BedAtMost(_), Some(found)) => format!("Here it is set to {} °C.", plain(*found)),
                (OwnTest::SpeedAtMost(_), Some(found)) => format!("Here it moves at {}.", speed(*found)),
                (OwnTest::HeightAtLeast(_), Some(found)) => format!("Here it goes down to {} mm.", plain(*found)),
                (OwnTest::Always(_), _) => "It is not in this file.".to_owned(),
                _ => "It is used here.".to_owned(),
            },
        }
    }
}

fn did_you_mean(nearest: Option<&str>) -> String {
    nearest.map_or_else(String::new, |nearest| {
        format!(" Perhaps {nearest} was meant.")
    })
}

pub fn called(heater: &str) -> String {
    match heater {
        NOZZLE => "the nozzle".to_owned(),
        BED => "the bed".to_owned(),
        other => format!("the heater {other}"),
    }
}

fn speed(speed: f64) -> String {
    Unit::MillimetresPerSecond.in_words(&rounded(speed).to_string())
}

fn acceleration(acceleration: f64) -> String {
    Unit::MillimetresPerSecondSquared.in_words(&rounded(acceleration).to_string())
}

fn rounded(number: f64) -> f64 {
    (number * 100.0).round() / 100.0
}

impl ConfigProblem {
    fn title(self) -> &'static str {
        match self {
            Self::OutsideSection => "An option outside a section",
            Self::MissingSeparator => "Neither a section nor an option",
            Self::RepeatedSection => "The same section twice",
            Self::MissingInclude => "The file to include is missing",
            Self::ContinuedOption => "Part of the value above",
            Self::DamagedAutosave => "Klipper cannot read the saved block",
            Self::ChangedAutosave => "The block saved by Klipper has changed",
        }
    }

    fn explanation(self) -> &'static str {
        match self {
            Self::OutsideSection => {
                "Put a section name in square brackets before its options. An include ends the section above it."
            }

            Self::MissingSeparator => {
                "Put a section name in square brackets or separate an option from its value with : or =."
            }

            Self::RepeatedSection => "Klipper reads both sets of options as one section.",

            Self::MissingInclude => {
                "Klipper needs a file of this name beside the file that includes it. Check the name and folder."
            }

            Self::ContinuedOption => {
                "The space or tab at the start makes this part of the previous value. Line it up with the option above to start another one."
            }

            Self::DamagedAutosave => {
                "Klipper ignores the saved settings if the header or a line below it has lost its mark. Keep your settings above the block."
            }

            Self::ChangedAutosave => {
                "SAVE_CONFIG writes this block again. Put changes you want to keep above it."
            }
        }
    }
}

fn sections_in_words(section: &str) -> String {
    section
        .split('|')
        .map(|name| format!("[{name}]"))
        .collect::<Vec<_>>()
        .join(" or ")
}
