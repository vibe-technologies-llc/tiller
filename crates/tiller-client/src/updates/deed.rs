use tiller_protocol::calls::updates::Updater;

use super::{
    UpdateReason,
    losses::cannot_be_told,
    program::{KLIPPER, MOONRAKER, Program, called, is_the_system},
    run::capital,
    work::Work,
};
use crate::{
    Action, Effect, Offer, Question, Reason, Session, action::server_listens, format,
    readable::readable, setup::in_a_row,
};

const LONGEST_VERSION: usize = 60;

const KLIPPER_RESTARTS: &str = "Klipper restarts for it: heaters and motors go off, and the printer \
                                has to be homed again.";
const BOARDS_MAY_WANT: &str = "The boards of the printer may want new firmware after it.";
const SERVICES_RESTART: &str = "If services belong to it, they restart.";
const SERVER_RESTARTS: &str = "The server restarts for it. The apps lose the printer meanwhile.";
const GOES_BACK_BY_ITSELF: &str = "If a step fails, it goes back to how it is now by itself.";
const DOES_NOT_GO_BACK: &str = "If a step fails, this server does not undo it.";
const OWN_COMMITS_GO: &str =
    "It has commits that its remote does not have. This server throws them away.";
const CHANGES_GO: &str = "Files of it were changed here. This server throws the changes away.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateDeed {
    Look,
    Forward { name: String },
    Everything,
    Back { name: String },
    Recover { name: String, is_hard: bool },
}

impl From<UpdateDeed> for Action {
    fn from(deed: UpdateDeed) -> Self {
        Self::Update(deed)
    }
}

impl UpdateDeed {
    pub fn label(&self) -> String {
        match self {
            Self::Look => "Look for updates".to_owned(),
            Self::Everything => "Update everything".to_owned(),
            Self::Forward { name } => format!("Update {}", called(name)),
            Self::Back { name } => format!("Take {name} back"),
            Self::Recover {
                name,
                is_hard: false,
            } => format!("Recover {name}"),
            Self::Recover {
                name,
                is_hard: true,
            } => format!("Clone {name} anew"),
        }
    }

    pub fn short_label(&self) -> &'static str {
        match self {
            Self::Look => "Look for updates",
            Self::Everything => "Update everything",
            Self::Forward { .. } => "Update",
            Self::Back { .. } => "Go back",
            Self::Recover { is_hard: false, .. } => "Recover",
            Self::Recover { is_hard: true, .. } => "Clone anew",
        }
    }

    pub(crate) fn work(&self) -> Option<Work> {
        match self.clone() {
            Self::Look => None,
            Self::Forward { name } => Some(Work::Update(name)),
            Self::Everything => Some(Work::Everything),
            Self::Back { name } => Some(Work::GoingBack(name)),
            Self::Recover { name, .. } => Some(Work::Recovery(name)),
        }
    }

    pub(crate) fn offer(&self, session: &Session) -> Offer {
        match self.refusal(session) {
            Err(reason) => Offer::Refused(reason),
            Ok(()) => Offer::Ask(self.question(session)),
        }
    }

    pub(crate) fn effect(&self, session: &Session) -> Result<Effect, Reason> {
        self.refusal(session)?;

        let question = self.question(session);

        Ok(Effect {
            title: question.title,
            words: question.consequence,
            script: None,
        })
    }

    fn refusal(&self, session: &Session) -> Result<(), Reason> {
        server_listens(session.phase())?;

        let updates = session.updates();

        if updates.status().is_absent() {
            return Err(UpdateReason::NotServed.into());
        }

        self.is_refused_for_good(session)?;

        if session.printer().has_a_job() {
            return Err(Reason::Printing);
        }

        updates
            .what_is_under_way()
            .map_or(Ok(()), |what| Err(UpdateReason::UnderWay(what).into()))
    }

    fn is_refused_for_good(&self, session: &Session) -> Result<(), UpdateReason> {
        let programs = programs(session);

        let find = |name: &str| {
            programs
                .iter()
                .copied()
                .find(|program| program.name == name)
                .ok_or_else(|| UpdateReason::Unknown(name.to_owned()))
        };

        if *self == Self::Look {
            return Ok(());
        }

        if session.updates().status().told().is_none() {
            return Err(UpdateReason::NotReadYet);
        }

        match self {
            Self::Look => Ok(()),
            Self::Forward { name } => find(name)?.may_go_forward(),
            Self::Back { name } => find(name)?.may_go_back(),

            Self::Everything => programs
                .iter()
                .any(|program| program.may_go_forward().is_ok())
                .then_some(())
                .ok_or(UpdateReason::NothingNew),

            Self::Recover { name, .. } => find(name)?
                .repository()
                .map(|_| ())
                .ok_or(UpdateReason::Unfit),
        }
    }

    fn question(&self, session: &Session) -> Question {
        let programs = programs(session);
        let find = |name: &str| programs.iter().copied().find(|it| it.name == name);
        let is_beside_tillerd = is_beside_tillerd(session);

        let (title, words, yes) = match self {
            Self::Look => (
                "Look for updates?".to_owned(),
                vec![
                    "The server fetches what is new from the internet. Nothing is changed by it."
                        .to_owned(),
                ],
                "Look",
            ),

            Self::Forward { name } => (
                format!("Update {}?", called(name)),
                find(name).map_or_else(Vec::new, |program| forward(program, is_beside_tillerd)),
                "Update",
            ),

            Self::Everything => (
                "Update everything?".to_owned(),
                everything(&programs, is_beside_tillerd),
                "Update",
            ),

            Self::Back { name } => (
                format!("Take {name} back?"),
                find(name).map_or_else(Vec::new, |program| back(program, is_beside_tillerd)),
                "Go back",
            ),

            Self::Recover { name, is_hard } => (
                if *is_hard {
                    format!("Clone {name} anew?")
                } else {
                    format!("Recover {name}?")
                },
                recovery(session, name, *is_hard),
                if *is_hard { "Clone anew" } else { "Recover" },
            ),
        };

        Question {
            title,
            consequence: words.join("\n\n"),
            yes: yes.to_owned(),
            no: "Back".to_owned(),
            is_provisional: self.waits_for_the_losses(session),
        }
    }

    pub(crate) fn waits_for_the_losses(&self, session: &Session) -> bool {
        let Self::Recover { name, .. } = self else {
            return false;
        };

        is_beside_tillerd(session)
            && session
                .updates()
                .losses_of(name)
                .is_none_or(super::AskedLosses::is_awaited)
    }
}

pub(super) fn programs(session: &Session) -> Vec<Program<'_>> {
    session
        .updates()
        .status()
        .told()
        .map_or_else(Vec::new, |status| {
            Program::all(status, is_beside_tillerd(session))
        })
}

pub(super) fn is_beside_tillerd(session: &Session) -> bool {
    session.has_component(super::TILLER)
}

pub(super) fn shown_version(version: &str) -> String {
    readable(version, LONGEST_VERSION)
}

fn forward(program: Program<'_>, is_beside_tillerd: bool) -> Vec<String> {
    let packages = program.packages().len();
    let commits = usize::try_from(program.commits_behind()).unwrap_or(usize::MAX);

    let moves = match (program.version(), program.newer()) {
        (_, None) if packages > 0 => format!(
            "The system installs {}.",
            format::counted(packages, "package")
        ),
        (_, None) => String::new(),
        (None, Some(newer)) => format!("It goes to {}.", shown_version(newer)),

        (Some(version), Some(newer)) => {
            let commits = match commits {
                0 => String::new(),
                commits => format!(", {} further", format::counted(commits, "commit")),
            };

            format!(
                "It goes from {} to {}{commits}.",
                shown_version(version),
                shown_version(newer)
            )
        }
    };

    let loses_commits =
        (!is_beside_tillerd && program.has_diverged()).then(|| OWN_COMMITS_GO.to_owned());
    let boards = (program.name == KLIPPER).then(|| BOARDS_MAY_WANT.to_owned());
    let if_it_fails = if is_beside_tillerd {
        GOES_BACK_BY_ITSELF
    } else {
        DOES_NOT_GO_BACK
    };

    paragraphs([
        Some(moves),
        loses_commits,
        what_restarts(program),
        boards,
        Some(if_it_fails.to_owned()),
    ])
}

fn everything(programs: &[Program<'_>], is_beside_tillerd: bool) -> Vec<String> {
    let goes = |program: &&Program<'_>| program.may_go_forward().is_ok();
    let stays = |program: &&Program<'_>| {
        !program.is_tiller_itself() && program.has_news() && program.may_go_forward().is_err()
    };
    let named = |programs: &[&Program<'_>]| {
        let names: Vec<_> = programs
            .iter()
            .map(|program| called(program.name).to_owned())
            .collect();

        in_a_row(&names)
    };

    let going: Vec<_> = programs.iter().filter(goes).collect();
    let staying: Vec<_> = programs.iter().filter(stays).collect();
    let commits_go: Vec<_> = going
        .iter()
        .copied()
        .filter(|program| !is_beside_tillerd && program.has_diverged())
        .collect();

    let klipper = going.iter().any(|program| program.name == KLIPPER);
    let server = going
        .iter()
        .any(|program| program.name == MOONRAKER && program.repository().is_some());
    let if_it_fails = if is_beside_tillerd {
        "It ends at the first that fails, which goes back to how it is now. Those before it stay \
         updated."
    } else {
        "It ends at the first that fails, and this server does not undo that."
    };

    paragraphs([
        Some(format!(
            "{}.",
            capital(&format!("{} goes forward", named(&going)))
        )),
        (!staying.is_empty()).then(|| {
            format!(
                "{}.",
                capital(&format!("{} cannot be updated and stays", named(&staying)))
            )
        }),
        (!commits_go.is_empty()).then(|| {
            format!(
                "Commits that are only here are thrown away in {}.",
                named(&commits_go)
            )
        }),
        klipper.then(|| format!("{KLIPPER_RESTARTS}\n\n{BOARDS_MAY_WANT}")),
        server.then(|| SERVER_RESTARTS.to_owned()),
        Some(if_it_fails.to_owned()),
    ])
}

fn back(program: Program<'_>, is_beside_tillerd: bool) -> Vec<String> {
    let before = program.way_back().map(|before| {
        format!(
            "It goes back to {}, where it was before the last update.",
            shown_version(before)
        )
    });
    let changes = (!is_beside_tillerd && program.is_changed()).then(|| CHANGES_GO.to_owned());

    paragraphs([before, changes, what_restarts(program)])
}

fn recovery(session: &Session, name: &str, is_hard: bool) -> Vec<String> {
    let is_beside_tillerd = is_beside_tillerd(session);
    let losses = session.updates().losses_of(name);

    let losses = match losses {
        _ if !is_beside_tillerd => cannot_be_told(is_hard),
        Some(losses) => losses.in_words(is_hard),
        None => super::AskedLosses::of(name).in_words(is_hard),
    };
    let does = match (is_hard, is_beside_tillerd) {
        (false, true) => {
            "Its branch is put in order. Files that Git does not know stay.".to_owned()
        }

        (false, false) => "Its branch is put to the newest version.".to_owned(),

        (true, true) => format!(
            "It is cloned from its remote again. The folder of now is kept beside the new one, as \
             {name}.before- and the time."
        ),

        (true, false) => {
            "Its folder is deleted, and it is cloned from its remote again.".to_owned()
        }
    };

    let restarts = programs(session)
        .into_iter()
        .find(|program| program.name == name)
        .and_then(what_restarts);

    paragraphs([Some(losses), Some(does), restarts])
}

fn what_restarts(program: Program<'_>) -> Option<String> {
    let restarts = match program.updater {
        _ if program.name == KLIPPER => KLIPPER_RESTARTS,
        _ if program.name == MOONRAKER => SERVER_RESTARTS,
        _ if is_the_system(program.name) => return None,
        Updater::GitRepo(_) | Updater::Zip(_) | Updater::Other(_) => SERVICES_RESTART,
        Updater::Web(_) | Updater::System(_) => return None,
    };

    Some(restarts.to_owned())
}

fn paragraphs<const N: usize>(all: [Option<String>; N]) -> Vec<String> {
    all.into_iter()
        .flatten()
        .filter(|words| !words.is_empty())
        .collect()
}
