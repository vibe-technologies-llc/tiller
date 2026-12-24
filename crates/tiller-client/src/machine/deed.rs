use tiller_protocol::calls::power::{PowerDevice, SwitchAction};

use super::{
    Computer, Parting,
    services::{is_the_server, runs_klipper},
};
use crate::{
    Action, Effect, Offer, Question, Reason, Session,
    action::{klipper_answers, server_listens},
    shared_reason,
};

const CONTAINER: &str = "container";
const KLIPPER_GOES: &str = "heaters and motors go off, and the printer has to be homed again.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MachineDeed {
    Reboot,
    ShutDown,
    RestartServer,
    StartService { name: String },
    StopService { name: String },
    RestartService { name: String },
    SwitchDevice { name: String, is_on: bool },
    RollKlippersLogOver,
    AskEndstops,
    LookForBoards { interface: String },
}

impl MachineDeed {
    pub fn over_the_computer(session: &Session) -> Vec<Action> {
        let server_is_a_service = session.computer().system().told().is_some_and(|system| {
            system
                .available_services
                .iter()
                .any(|name| is_the_server(system, name))
        });
        let server = (!server_is_a_service).then_some(Self::RestartServer);

        [Action::RestartKlipper, Action::RestartFirmware]
            .into_iter()
            .chain(server.map(Self::action))
            .chain([Self::Reboot.action(), Self::ShutDown.action()])
            .collect()
    }

    pub fn shared_refusal(session: &Session) -> Option<String> {
        let refusals = [
            Action::RestartKlipper,
            Action::RestartFirmware,
            Self::Reboot.action(),
            Self::ShutDown.action(),
        ]
        .map(|action| session.offer(&action).reason().map(ToString::to_string));

        shared_reason(refusals)
    }

    pub fn action(self) -> Action {
        Action::Machine(self)
    }

    pub fn label(&self) -> String {
        match self {
            Self::StartService { name } => format!("Start {name}"),
            Self::StopService { name } => format!("Stop {name}"),
            Self::RestartService { name } => format!("Restart {name}"),
            Self::SwitchDevice { name, is_on: true } => format!("Switch {name} on"),
            Self::SwitchDevice { name, is_on: false } => format!("Switch {name} off"),
            Self::LookForBoards { interface } => format!("Look for boards on {interface}"),
            _ => self.short_label().to_owned(),
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            Self::Reboot => "Restart the computer",
            Self::ShutDown => "Switch the computer off",
            Self::RestartServer => "Restart the server",
            Self::StartService { .. } => "Start",
            Self::StopService { .. } => "Stop",
            Self::RestartService { .. } => "Restart",
            Self::SwitchDevice { is_on: true, .. } => "Switch on",
            Self::SwitchDevice { is_on: false, .. } => "Switch off",
            Self::RollKlippersLogOver => "Begin a new log",
            Self::AskEndstops => "Ask the endstops",
            Self::LookForBoards { .. } => "Look for boards",
        }
    }

    pub(crate) fn parting(&self, computer: &Computer) -> Option<Parting> {
        match self {
            Self::Reboot => Some(Parting::Reboot),
            Self::ShutDown => Some(Parting::ShutDown),
            Self::RestartServer => Some(Parting::ServerRestart),

            Self::RestartService { name } => computer
                .system()
                .told()
                .is_some_and(|system| is_the_server(system, name))
                .then_some(Parting::ServerRestart),

            _ => None,
        }
    }

    pub(crate) fn switch(is_on: bool) -> SwitchAction {
        if is_on {
            SwitchAction::On
        } else {
            SwitchAction::Off
        }
    }

    pub(crate) fn offer(&self, session: &Session) -> Offer {
        match (self.refusal(session), self.question(session)) {
            (Some(reason), _) => Offer::Refused(reason),
            (None, Some(question)) => Offer::Ask(question),
            (None, None) => Offer::Ready,
        }
    }

    pub(crate) fn effect(&self, session: &Session) -> Result<Effect, Reason> {
        if let Some(reason) = self.refusal(session) {
            return Err(reason);
        }

        let (title, words) = self.question(session).map_or_else(
            || (format!("{}?", self.label()), String::new()),
            |question| (question.title, question.consequence),
        );

        Ok(Effect {
            title,
            words,
            script: None,
        })
    }

    fn refusal(&self, session: &Session) -> Option<Reason> {
        let phase = session.phase();
        let printer = session.printer();

        if let Err(reason) = server_listens(phase) {
            return Some(reason);
        }

        let is_out_of_reach = matches!(self, Self::Reboot | Self::ShutDown)
            && session.computer().system().told().is_some_and(|system| {
                system
                    .virtualization
                    .virt_type
                    .eq_ignore_ascii_case(CONTAINER)
            });

        if is_out_of_reach {
            return Some(Reason::InsideAContainer);
        }

        if let Self::SwitchDevice { name, .. } = self
            && self.device(session).is_none()
        {
            return Some(Reason::NotFound(name.clone()));
        }

        if printer.has_a_job() && self.disturbs_a_print(session) {
            return Some(Reason::Printing);
        }

        match self {
            Self::AskEndstops => klipper_answers(phase, printer).err(),
            _ => None,
        }
    }

    fn disturbs_a_print(&self, session: &Session) -> bool {
        match self {
            Self::Reboot
            | Self::ShutDown
            | Self::RollKlippersLogOver
            | Self::AskEndstops
            | Self::LookForBoards { .. } => true,

            Self::RestartServer => false,

            Self::StartService { name }
            | Self::StopService { name }
            | Self::RestartService { name } => is_klippers(session, name),

            Self::SwitchDevice { .. } => self
                .device(session)
                .is_some_and(|device| device.locked_while_printing),
        }
    }

    fn device<'a>(&self, session: &'a Session) -> Option<&'a PowerDevice> {
        let Self::SwitchDevice { name, .. } = self else {
            return None;
        };

        session
            .computer()
            .power()
            .told()?
            .iter()
            .find(|device| device.device == *name)
    }

    fn question(&self, session: &Session) -> Option<Question> {
        let computer = session.hostname().map_or_else(
            || "the computer".to_owned(),
            |name| format!("the computer {name}"),
        );

        let (title, consequence, yes) = match self {
            Self::Reboot => (
                format!("Restart {computer}?"),
                format!(
                    "Klipper ends with it: {KLIPPER_GOES} Nothing answers for a minute or two."
                ),
                "Restart",
            ),

            Self::ShutDown => (
                format!("Switch {computer} off?"),
                format!(
                    "Klipper ends with it: {KLIPPER_GOES} Nothing can be reached from here until \
                     somebody switches the computer on by hand."
                ),
                "Switch off",
            ),

            Self::RestartServer => (
                "Restart the server?".to_owned(),
                what_a_restart_of_the_server_does(),
                "Restart",
            ),

            Self::RestartService { name } if self.parting(session.computer()).is_some() => (
                format!("Restart the service {name}?"),
                what_a_restart_of_the_server_does(),
                "Restart",
            ),

            Self::RestartService { name } => (
                format!("Restart the service {name}?"),
                if is_klippers(session, name) {
                    format!("Klipper starts anew: {KLIPPER_GOES}")
                } else {
                    "What it does is missing until it is up again.".to_owned()
                },
                "Restart",
            ),

            Self::StopService { name } => (
                format!("Stop the service {name}?"),
                if is_klippers(session, name) {
                    format!("Klipper ends: {KLIPPER_GOES} It stays off until somebody starts it.")
                } else {
                    "What it does is missing until somebody starts it.".to_owned()
                },
                "Stop",
            ),

            Self::SwitchDevice { name, is_on: false } => (
                format!("Switch {name} off?"),
                what_loses_its_power(session),
                "Switch off",
            ),

            Self::RollKlippersLogOver => (
                "Begin a new log of Klipper's?".to_owned(),
                format!(
                    "Klipper is stopped for that and started again: {KLIPPER_GOES} The log as it \
                     is now stays beside the new one."
                ),
                "Begin a new log",
            ),

            Self::StartService { .. }
            | Self::SwitchDevice { is_on: true, .. }
            | Self::AskEndstops
            | Self::LookForBoards { .. } => return None,
        };

        Some(Question {
            title,
            consequence,
            yes: yes.to_owned(),
            no: "Back".to_owned(),
            is_provisional: false,
        })
    }
}

fn what_loses_its_power(session: &Session) -> String {
    let cut = "What hangs on it loses its power at once.";
    let job = session.printer().job();

    if !session.printer().has_a_job() {
        return cut.to_owned();
    }

    match job.name() {
        "" => format!("{cut} A print is on, and may be lost."),
        name => format!("{cut} {name} is being printed, and may be lost."),
    }
}

fn is_klippers(session: &Session, name: &str) -> bool {
    session.computer().system().told().map_or_else(
        || {
            runs_klipper(
                &tiller_protocol::calls::machine::InstanceIds::default(),
                name,
            )
        },
        |system| runs_klipper(&system.instance_ids, name),
    )
}

fn what_a_restart_of_the_server_does() -> String {
    "The apps lose the printer for a few seconds. A print goes on meanwhile.".to_owned()
}
