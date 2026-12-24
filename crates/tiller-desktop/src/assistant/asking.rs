use tiller_client::{
    Action, Axis, Homing, MacroArgument, Phase, Printer, Question, Reason, Session, format,
};
use tiller_protocol::{KlippyState, objects::JobState};

use crate::assistant::{
    forbidden, foreign,
    tools::{Axes, Deed, Root},
};

const LONGEST_GCODE: usize = 4_000;
const LARGEST_FILE: usize = 32 * 1024;
const LONGEST_PATH: usize = 200;
const BED: &str = "heater_bed";
const MACRO_SECTION: &str = "[gcode_macro ";
const SAVED_BY_KLIPPER: &str = "#*#";

const NOT_WITHOUT_THE_SWITCH: &str = "G-code as text is not allowed for this printer. The person can allow it in tiller's \
     settings, under Assistant. Use the other tools meanwhile.";

#[derive(Clone, Debug, PartialEq)]
pub struct Proposal {
    pub title: String,
    pub words: String,
    pub script: Option<String>,
    pub behind: Option<String>,
    pub orders: Vec<Order>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Order {
    Press {
        action: Action,
        question: Option<Question>,
    },
    Type(String),
    Write {
        root: Root,
        path: String,
        text: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ground {
    pub proposal: Proposal,
    job: (JobState, String),
}

impl Ground {
    pub fn of(deed: &Deed, session: &Session, may_be_gcode: bool) -> Result<Self, String> {
        let job = session.printer().job();

        Ok(Self {
            proposal: Proposal::of(deed, session, may_be_gcode)?,
            job: (session.printer().job_state(), job.file.clone()),
        })
    }
}

impl Proposal {
    fn of(deed: &Deed, session: &Session, may_be_gcode: bool) -> Result<Self, String> {
        let printer = session.printer();

        match deed {
            Deed::Pause => Self::pressing(session, Action::Pause),
            Deed::Resume => Self::pressing(session, Action::Resume),
            Deed::Cancel => Self::pressing(session, Action::Cancel),

            Deed::Start { file } => {
                fits_a_root(file)?;
                Self::pressing(session, Action::Start { file: file.clone() })
            }

            Deed::SetTemperature { heater, celsius } => {
                let object = heater_called(printer, heater)?;

                Self::pressing(
                    session,
                    Action::SetTemperature {
                        object,
                        celsius: *celsius,
                    },
                )
            }

            Deed::Preheat { nozzle, bed } => preheat(session, *nozzle, *bed),

            Deed::Home { axes } => Self::pressing(
                session,
                Action::Home(match axes {
                    Axes::All => Homing::All,
                    Axes::X => Homing::One(Axis::X),
                    Axes::Y => Homing::One(Axis::Y),
                    Axes::Z => Homing::One(Axis::Z),
                }),
            ),

            Deed::RunMacro { name, parameters } => run_a_macro(session, name, parameters),

            Deed::WriteFile { .. } | Deed::RunGcode { .. } if !may_be_gcode => {
                Err(NOT_WITHOUT_THE_SWITCH.to_owned())
            }

            Deed::WriteFile { root, path, text } => write_a_file(session, *root, path, text),
            Deed::RunGcode { text } => run_gcode(session, text),
        }
    }

    fn pressing(session: &Session, action: Action) -> Result<Self, String> {
        let effect = session.effect(&action).map_err(|reason| told(&reason))?;
        let question = session.offer(&action).question().cloned();

        Ok(Self {
            title: effect.title,
            words: effect.words,
            script: effect.script,
            behind: None,
            orders: vec![Order::Press { action, question }],
        })
    }
}

pub fn told(reason: &Reason) -> String {
    format!("Not possible now: {reason}.")
}

pub fn fits_a_root(path: &str) -> Result<(), String> {
    let is_fit = !path.is_empty()
        && path.chars().count() <= LONGEST_PATH
        && !path.contains(['\\', ':'])
        && !path.chars().any(foreign::is_unseen)
        && path
            .split('/')
            .all(|part| !part.trim().is_empty() && !part.starts_with('.'));

    if is_fit {
        Ok(())
    } else {
        Err(
            "This is not a path tiller takes. Give it as list_files does, relative to its root."
                .to_owned(),
        )
    }
}

pub fn heater_called(printer: &Printer, name: &str) -> Result<String, String> {
    let is_meant =
        |object: &str, shown: &str| object == name || shown.eq_ignore_ascii_case(name.trim());

    let heaters = printer
        .heaters()
        .iter()
        .map(|heater| (&heater.object, &heater.name));
    let fans = printer
        .sensors()
        .iter()
        .filter(|sensor| sensor.has_target())
        .map(|sensor| (&sensor.object, &sensor.name));

    let settable: Vec<_> = heaters.chain(fans).collect();

    settable
        .iter()
        .find(|(object, shown)| is_meant(object, shown))
        .map(|(object, _)| (*object).clone())
        .ok_or_else(|| {
            let known: Vec<_> = settable.iter().map(|(object, _)| object.as_str()).collect();

            format!(
                "There is no heater of that name. There are: {}.",
                known.join(", ")
            )
        })
}

fn preheat(session: &Session, nozzle: Option<f64>, bed: Option<f64>) -> Result<Proposal, String> {
    let printer = session.printer();
    let nozzle = nozzle
        .map(|celsius| {
            printer
                .active_extruder()
                .map(|heater| ("the nozzle", heater.object.clone(), celsius))
                .ok_or_else(|| told(&Reason::NoExtruder))
        })
        .transpose()?;
    let bed = bed.map(|celsius| ("the bed", BED.to_owned(), celsius));

    let wanted: Vec<_> = nozzle.into_iter().chain(bed).collect();

    if wanted.iter().any(|(_, _, celsius)| *celsius <= 0.0) {
        return Err(
            "Preheating takes more than 0 °C. Switch a heater off with set_temperature.".to_owned(),
        );
    }

    let degrees = session.units().degrees;
    let parts: Vec<_> = wanted
        .iter()
        .map(|(name, _, celsius)| format!("{name} to {}", degrees.target(Some(*celsius))))
        .collect();
    let steps = wanted
        .into_iter()
        .map(|(_, object, celsius)| {
            Proposal::pressing(session, Action::SetTemperature { object, celsius })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let scripts: Vec<_> = steps
        .iter()
        .filter_map(|step| step.script.clone())
        .collect();

    Ok(Proposal {
        title: format!("Preheat {}?", parts.join(" and ")),
        words: "The heaters go on right away.".to_owned(),
        script: Some(scripts.join("\n")),
        behind: None,
        orders: steps.into_iter().flat_map(|step| step.orders).collect(),
    })
}

fn run_a_macro(
    session: &Session,
    name: &str,
    parameters: &[(String, String)],
) -> Result<Proposal, String> {
    let printer = session.printer();
    let known = printer
        .find_macro(name)
        .filter(|known| !known.is_hidden)
        .ok_or("There is no macro of that name for you to run. list_macros names them.")?;

    let mut arguments = Vec::new();

    for (key, value) in parameters {
        let parameter = known
            .parameters
            .iter()
            .find(|parameter| parameter.name.eq_ignore_ascii_case(key))
            .ok_or_else(|| {
                format!(
                    "{} has no parameter {}. list_macros names them.",
                    known.name,
                    foreign::bounded(key, 40)
                )
            })?;

        if value.chars().any(foreign::is_unseen) {
            return Err("A parameter holds characters nobody can see.".to_owned());
        }

        arguments.push(MacroArgument {
            name: parameter.name.clone(),
            value: value.clone(),
        });
    }

    let mut proposal = Proposal::pressing(
        session,
        Action::RunMacro {
            name: known.name.clone(),
            arguments,
        },
    )?;

    is_allowed(proposal.script.as_deref().unwrap_or_default(), printer)?;
    proposal.behind = forbidden::body_of(printer, &known.name);

    if printer.has_a_job() {
        proposal.words = format!("A print is under way. {}", proposal.words);
    }

    Ok(proposal)
}

fn run_gcode(session: &Session, text: &str) -> Result<Proposal, String> {
    let printer = session.printer();
    let text = text.trim();

    if text.is_empty() {
        return Err("There is nothing to run.".to_owned());
    }

    if text.chars().count() > LONGEST_GCODE {
        return Err(format!("At most {LONGEST_GCODE} characters at a time."));
    }

    can_be_seen(text)?;
    is_allowed(text, printer)?;
    takes_gcode(session)?;

    Ok(Proposal {
        title: "Run this G-code?".to_owned(),
        words: "It goes to Klipper as it stands here. Read every line of it.".to_owned(),
        script: Some(text.to_owned()),
        behind: None,
        orders: vec![Order::Type(text.to_owned())],
    })
}

fn takes_gcode(session: &Session) -> Result<(), String> {
    let printer = session.printer();
    let reason = if session.phase() == Phase::Offline {
        Reason::NotConnected
    } else if session.phase() != Phase::Live {
        Reason::StillReading
    } else if printer.klippy().state != KlippyState::Ready {
        Reason::KlipperNotRunning
    } else if printer.has_a_job() {
        Reason::Printing
    } else {
        return Ok(());
    };

    Err(told(&reason))
}

fn write_a_file(session: &Session, root: Root, path: &str, text: &str) -> Result<Proposal, String> {
    let ending = match root {
        Root::Gcodes => ".gcode",
        Root::Config => ".cfg",
    };

    fits_a_root(path)?;

    if path.contains('"') {
        return Err("A new file's name holds no quotation marks.".to_owned());
    }

    if !path.ends_with(ending) {
        return Err(format!("In {} a file has to end in {ending}.", root.name()));
    }

    if text.trim().is_empty() {
        return Err("The file would be empty.".to_owned());
    }

    if text.len() > LARGEST_FILE {
        return Err(format!("At most {}.", format::size(LARGEST_FILE as u64)));
    }

    can_be_seen(text)?;
    is_allowed(text, session.printer())?;

    if root == Root::Config {
        holds_only_macros(text)?;
    }

    if session.phase() == Phase::Offline {
        return Err(told(&Reason::NotConnected));
    }

    Ok(Proposal {
        title: format!("Write {}/{path}?", root.name()),
        words: match root {
            Root::Gcodes => "A new file. Nothing is printed by it.",
            Root::Config => "A new file. It does nothing until you include it and restart Klipper.",
        }
        .to_owned(),
        script: Some(text.to_owned()),
        behind: None,
        orders: vec![Order::Write {
            root,
            path: path.to_owned(),
            text: text.to_owned(),
        }],
    })
}

fn can_be_seen(text: &str) -> Result<(), String> {
    match text.chars().find(|letter| foreign::is_unseen(*letter)) {
        Some(unseen) => Err(format!(
            "The text holds a character nobody can see, {}. Leave it out.",
            foreign::shown(&unseen.to_string())
        )),
        None => Ok(()),
    }
}

fn is_allowed(text: &str, printer: &Printer) -> Result<(), String> {
    match forbidden::find(text, printer) {
        None => Ok(()),

        Some(found) => {
            let place = found
                .inside
                .map_or_else(String::new, |name| format!(", which the macro {name} does"));

            Err(format!(
                "{} is never run for an assistant{place}. A person can do it in tiller.",
                found.command
            ))
        }
    }
}

fn holds_only_macros(text: &str) -> Result<(), String> {
    let is_a_macro = |line: &str| {
        line.strip_prefix(MACRO_SECTION)
            .and_then(|rest| rest.split_once(']'))
            .is_some_and(|(name, after)| {
                let is_a_name = !name.is_empty()
                    && name
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');

                is_a_name && (after.trim().is_empty() || after.trim_start().starts_with('#'))
            })
    };
    let mut sections = text
        .lines()
        .filter(|line| line.trim_start().starts_with('['))
        .peekable();

    if text.contains(SAVED_BY_KLIPPER) || sections.peek().is_none() || !sections.all(is_a_macro) {
        return Err("A configuration file may hold only [gcode_macro NAME] sections.".to_owned());
    }

    Ok(())
}

#[cfg(test)]
pub mod tests;
