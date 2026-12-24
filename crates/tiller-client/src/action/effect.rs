use super::{Action, Homing, Order, Reason, printed};
use crate::{Phase, Printer, Session};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effect {
    pub title: String,
    pub words: String,
    pub script: Option<String>,
}

impl Session {
    pub fn effect(&self, action: &Action) -> Result<Effect, Reason> {
        match action {
            Action::Files(work) => work.effect(self),
            Action::Queue(work) => work.effect(self),
            Action::SetUp(work) => work.effect(self),
            Action::Machine(deed) => deed.effect(self),
            Action::Timelapse(deed) => deed.effect(self),
            Action::Camera(deed) => deed.effect(self),
            Action::Users(deed) => deed.effect(self),
            Action::Spool(deed) => deed.effect(self),
            Action::Lights(deed) => deed.effect(self),
            Action::Receiver(deed) => deed.effect(self),
            Action::Settings(deed) => deed.effect(self),
            Action::Update(deed) => deed.effect(self),
            _ => action.effect(self.phase(), self.printer()),
        }
    }
}

impl Action {
    pub(crate) fn effect(&self, phase: Phase, printer: &Printer) -> Result<Effect, Reason> {
        self.may_be_sent(phase, printer)?;

        let script = match self.order(printer)? {
            Order::Gcode(script) | Order::Move { script, .. } => Some(script),
            Order::SaveConfig(save) => Some(save.script().to_owned()),
            _ => None,
        };
        let (title, words) = self.in_words(printer);

        Ok(Effect {
            title,
            words,
            script,
        })
    }

    fn in_words(&self, printer: &Printer) -> (String, String) {
        if let Some(question) = self.question(printer) {
            return (question.title, question.consequence);
        }

        let degrees = printer.units().degrees;

        match self {
            Self::Pause => (
                format!("Pause {}?", printed(printer)),
                "The print stands still until somebody resumes it.".to_owned(),
            ),

            Self::Resume => (
                format!("Resume {}?", printed(printer)),
                "The print goes on where it was paused.".to_owned(),
            ),

            Self::SetTemperature { object, celsius } => {
                let (name, target) = heated(printer, object);

                (
                    if *celsius > 0.0 {
                        format!("Set {name} to {}?", degrees.target(Some(*celsius)))
                    } else {
                        format!("Switch {name} off?")
                    },
                    format!("It is set to {} now.", degrees.target(target)),
                )
            }

            Self::Home(homing) => (
                match homing {
                    Homing::All => "Home all axes?".to_owned(),
                    Homing::One(axis) => format!("Home {axis}?"),
                },
                "The head moves until it finds the ends of its way. The bed has to be clear."
                    .to_owned(),
            ),

            Self::RunMacro { name, .. } => (
                format!("Run {name}?"),
                "What it does is in the printer's configuration.".to_owned(),
            ),

            _ => (format!("{}?", self.label()), String::new()),
        }
    }
}

fn heated<'a>(printer: &'a Printer, object: &'a str) -> (&'a str, Option<f64>) {
    let heater = printer
        .heater(object)
        .map(|heater| (heater.name.as_str(), Some(heater.target)));
    let sensor = || {
        printer
            .sensor(object)
            .map(|sensor| (sensor.name.as_str(), sensor.target))
    };

    heater.or_else(sensor).unwrap_or((object, None))
}
