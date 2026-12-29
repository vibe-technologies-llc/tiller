use tiller_protocol::KlippyState;

use crate::{Action, CallId, Reason, Session, action::script::Script, format, shared_reason};

const STEPS: [f64; 4] = [1.0, 0.1, 0.05, 0.01];
const STARTED_LINE: &str = "Starting manual Z probe.";
const FAILED_LINE: &str = "Manual probe failed!";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bisect {
    DownHalf,
    UpHalf,
    DownFull,
    UpFull,
}

impl Bisect {
    fn parameter(self) -> &'static str {
        match self {
            Self::DownHalf => "-",
            Self::UpHalf => "+",
            Self::DownFull => "--",
            Self::UpFull => "++",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::DownHalf => "Halfway down",
            Self::UpHalf => "Halfway up",
            Self::DownFull => "Previous lower",
            Self::UpFull => "Previous upper",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ByHandDeed {
    Move { millimetres: f64 },
    Bisect(Bisect),
    Accept,
    Abort,
}

impl ByHandDeed {
    pub fn label(self) -> String {
        match self {
            Self::Move { millimetres } => format!("Move Z by {}", step_label(millimetres)),
            Self::Bisect(bisect) => bisect.label().to_owned(),
            Self::Accept => "Accept".to_owned(),
            Self::Abort => "Abort".to_owned(),
        }
    }

    pub(crate) fn adds_up(self) -> bool {
        matches!(self, Self::Move { .. } | Self::Bisect(_))
    }

    pub(crate) fn script(self) -> Result<String, Reason> {
        match self {
            Self::Move { millimetres } => {
                if !millimetres.is_finite() {
                    return Err(Reason::NotANumber);
                }

                if millimetres == 0.0 {
                    return Err(Reason::NotAboveZero);
                }

                Ok(Script::command("TESTZ").number("Z", millimetres)?.finish())
            }

            Self::Bisect(bisect) => Ok(format!("TESTZ Z={}", bisect.parameter())),
            Self::Accept => Ok("ACCEPT".to_owned()),
            Self::Abort => Ok("ABORT".to_owned()),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeshPoint {
    pub current: usize,
    pub total: usize,
}

impl MeshPoint {
    pub fn words(self) -> String {
        format!("Point {} of {}", self.current, self.total)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HandButton {
    pub label: String,
    pub spoken: String,
    pub action: Action,
    pub refusal: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ByHand {
    pub is_active: bool,
    pub is_old: bool,
    pub height: String,
    pub lower: Option<String>,
    pub upper: Option<String>,
    pub point: Option<MeshPoint>,
    pub lower_steps: Vec<HandButton>,
    pub raise_steps: Vec<HandButton>,
    pub bisect_down: HandButton,
    pub bisect_up: HandButton,
    pub accept: HandButton,
    pub abort: HandButton,
    pub shared_refusal: Option<String>,
}

impl ByHand {
    pub const TITLE: &str = "Manual Z probe";
    pub const IDLE: &str = "No manual Z probe is running.";
    pub const GUIDE: &str = "Clean the nozzle and slide a sheet of paper between the nozzle and \
                             the bed. Lower the nozzle in small steps until the paper drags \
                             slightly when you move it.";
    pub const AFTER_ACCEPT: &str = "Accept records this height for Klipper. Commands that change \
                                    the configuration, such as PROBE_CALIBRATE or \
                                    Z_ENDSTOP_CALIBRATE, still need Save configuration afterwards.";
    pub const BELOW_LABEL: &str = "Below";
    pub const CURRENT_LABEL: &str = "Current Z";
    pub const ABOVE_LABEL: &str = "Above";
    pub const LOWER_LABEL: &str = "Lower (mm)";
    pub const RAISE_LABEL: &str = "Raise (mm)";
    pub const HALFWAY_LABEL: &str = "Halfway";
    pub const ON_THE_WAY: &str = "The head goes to the next point";
    pub const BAR_OPEN: &str = "Open bed mesh";

    pub fn of(session: &Session) -> Self {
        let known = session.known();
        let probe = known.printer.manual_probe();

        let is_ready = known.printer.klippy().state == KlippyState::Ready;
        let is_on_the_way = is_ready && !probe.is_active && session.is_between_mesh_points();

        let is_active = is_ready && probe.is_active || is_on_the_way;
        let is_old = known.old_since.is_some();

        let height = if is_active {
            format_height(probe.z_position)
        } else {
            format::UNKNOWN.to_owned()
        };
        let lower = is_active
            .then_some(probe.z_position_lower)
            .flatten()
            .map(format_z);
        let upper = is_active
            .then_some(probe.z_position_upper)
            .flatten()
            .map(format_z);
        let point = is_active.then(|| session.manual_mesh_point()).flatten();

        let mut refusals = Vec::new();

        let mut button = |label: String, spoken: String, deed: ByHandDeed| {
            let action = Action::ByHand(deed);
            let refusal = if is_on_the_way {
                Some(Self::ON_THE_WAY.to_owned())
            } else {
                session.offer(&action).reason().map(ToString::to_string)
            };

            refusals.push(refusal.clone());

            HandButton {
                label,
                spoken,
                action,
                refusal,
            }
        };

        let lower_steps = STEPS
            .into_iter()
            .map(|step| {
                let millimetres = -step;

                button(
                    step_label(millimetres),
                    format!("Lower nozzle by {}", step_size(step)),
                    ByHandDeed::Move { millimetres },
                )
            })
            .collect();
        let raise_steps = STEPS
            .into_iter()
            .rev()
            .map(|step| {
                button(
                    step_label(step),
                    format!("Raise nozzle by {}", step_size(step)),
                    ByHandDeed::Move { millimetres: step },
                )
            })
            .collect();
        let bisect_down = button(
            Bisect::DownHalf.label().to_owned(),
            bisect_spoken("down", lower.as_deref()),
            ByHandDeed::Bisect(Bisect::DownHalf),
        );
        let bisect_up = button(
            Bisect::UpHalf.label().to_owned(),
            bisect_spoken("up", upper.as_deref()),
            ByHandDeed::Bisect(Bisect::UpHalf),
        );
        let accept = button(
            ByHandDeed::Accept.label(),
            "Accept the current Z height".to_owned(),
            ByHandDeed::Accept,
        );
        let abort = button(
            ByHandDeed::Abort.label(),
            "Abort the manual Z probe".to_owned(),
            ByHandDeed::Abort,
        );

        Self {
            is_active,
            is_old,
            height,
            lower,
            upper,
            point,
            lower_steps,
            raise_steps,
            bisect_down,
            bisect_up,
            accept,
            abort,
            shared_refusal: shared_reason(refusals),
        }
    }

    pub fn bar_summary(&self) -> String {
        match self.point {
            Some(point) => format!("{} · {} · {}", Self::TITLE, point.words(), self.height),
            None => format!("{} · {}", Self::TITLE, self.height),
        }
    }

    pub fn example_active() -> Self {
        Self::example(true)
    }

    pub fn example_idle() -> Self {
        Self::example(false)
    }

    fn example(is_active: bool) -> Self {
        let refusal = (!is_active).then(|| Reason::NoManualProbe.to_string());
        let button = |label: String, spoken: String, deed: ByHandDeed| HandButton {
            label,
            spoken,
            action: Action::ByHand(deed),
            refusal: refusal.clone(),
        };

        let lower = is_active.then(|| "0.050 mm".to_owned());
        let upper = is_active.then(|| "0.200 mm".to_owned());

        Self {
            is_active,
            is_old: false,
            height: if is_active {
                "0.125 mm".to_owned()
            } else {
                format::UNKNOWN.to_owned()
            },
            lower: lower.clone(),
            upper: upper.clone(),
            point: is_active.then_some(MeshPoint {
                current: 4,
                total: 25,
            }),
            lower_steps: STEPS
                .into_iter()
                .map(|step| {
                    button(
                        step_label(-step),
                        format!("Lower nozzle by {}", step_size(step)),
                        ByHandDeed::Move { millimetres: -step },
                    )
                })
                .collect(),
            raise_steps: STEPS
                .into_iter()
                .rev()
                .map(|step| {
                    button(
                        step_label(step),
                        format!("Raise nozzle by {}", step_size(step)),
                        ByHandDeed::Move { millimetres: step },
                    )
                })
                .collect(),
            bisect_down: button(
                Bisect::DownHalf.label().to_owned(),
                bisect_spoken("down", lower.as_deref()),
                ByHandDeed::Bisect(Bisect::DownHalf),
            ),
            bisect_up: button(
                Bisect::UpHalf.label().to_owned(),
                bisect_spoken("up", upper.as_deref()),
                ByHandDeed::Bisect(Bisect::UpHalf),
            ),
            accept: button(
                ByHandDeed::Accept.label(),
                "Accept the current Z height".to_owned(),
                ByHandDeed::Accept,
            ),
            abort: button(
                ByHandDeed::Abort.label(),
                "Abort the manual Z probe".to_owned(),
                ByHandDeed::Abort,
            ),
            shared_refusal: refusal,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ManualMesh {
    call: CallId,
    current: usize,
    total: usize,
    seen_active: bool,
    accepting: Option<CallId>,
}

impl ManualMesh {
    pub fn started(call: CallId, total: usize) -> Self {
        Self {
            call,
            current: 0,
            total,
            seen_active: false,
            accepting: None,
        }
    }

    pub fn ends_with(&self, call: CallId) -> bool {
        self.call == call || self.accepting == Some(call)
    }

    pub fn accepted(&mut self, call: CallId) {
        self.accepting = Some(call);
    }

    pub fn is_between_points(&self) -> bool {
        self.accepting.is_some() && self.current > 0 && self.current < self.total
    }

    pub fn heard(&mut self, line: &str) -> bool {
        if line.contains(FAILED_LINE) {
            self.accepting = None;
        }

        if !line.contains(STARTED_LINE) {
            return false;
        }

        self.accepting = None;
        self.current += 1;
        true
    }

    pub fn follow(&mut self, is_active: bool) -> bool {
        if is_active {
            self.seen_active = true;

            if self.current == 0 {
                self.current = 1;
            }

            true
        } else {
            !self.seen_active || self.is_between_points()
        }
    }

    pub fn point(&self) -> Option<MeshPoint> {
        (self.total > 0 && self.current > 0 && self.current <= self.total).then_some(MeshPoint {
            current: self.current,
            total: self.total,
        })
    }
}

fn format_height(value: Option<f64>) -> String {
    value.map_or_else(|| format::UNKNOWN.to_owned(), format_z)
}

fn format_z(value: f64) -> String {
    format!("{} mm", format::fixed(value, 3))
}

fn step_label(millimetres: f64) -> String {
    let sign = if millimetres > 0.0 { "+" } else { "−" };
    let digits = format!("{:.2}", millimetres.abs());
    let short = digits.trim_end_matches('0').trim_end_matches('.');

    format!("{sign}{short}")
}

fn step_size(millimetres: f64) -> String {
    let digits = format!("{:.2}", millimetres.abs());
    let short = digits.trim_end_matches('0').trim_end_matches('.');

    format!("{short} mm")
}

fn bisect_spoken(direction: &str, bound: Option<&str>) -> String {
    match bound {
        Some(bound) => format!("Move halfway {direction} toward {bound}"),
        None => format!("Move halfway {direction}"),
    }
}
