use super::program::called;

const EVERYTHING: &str = "full";
const GOING_BACK: &str = "rollback_";
const RECOVERY: &str = "recover_";
const UNDOING: &str = "undo_";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Work {
    Update(String),
    Everything,
    GoingBack(String),
    Recovery(String),
    Undoing(String),
}

impl Work {
    pub fn told_as(application: &str) -> Self {
        let after = |start: &str| application.strip_prefix(start).map(str::to_owned);

        if application == EVERYTHING {
            Self::Everything
        } else if let Some(name) = after(GOING_BACK) {
            Self::GoingBack(name)
        } else if let Some(name) = after(RECOVERY) {
            Self::Recovery(name)
        } else if let Some(name) = after(UNDOING) {
            Self::Undoing(name)
        } else {
            Self::Update(application.to_owned())
        }
    }

    pub fn application(&self) -> String {
        match self {
            Self::Update(name) => name.clone(),
            Self::Everything => EVERYTHING.to_owned(),
            Self::GoingBack(name) => format!("{GOING_BACK}{name}"),
            Self::Recovery(name) => format!("{RECOVERY}{name}"),
            Self::Undoing(name) => format!("{UNDOING}{name}"),
        }
    }

    pub fn under_way(&self) -> String {
        match self {
            Self::Update(name) => format!("{} {} being updated", called(name), is(name)),
            Self::Everything => "everything is being updated".to_owned(),
            Self::GoingBack(name) => format!("{} is going back", called(name)),
            Self::Recovery(name) => format!("{} is being recovered", called(name)),
            Self::Undoing(name) => format!("an update of {} is being undone", called(name)),
        }
    }

    pub fn as_a_thing(&self) -> String {
        match self {
            Self::Update(name) => format!("the update of {}", called(name)),
            Self::Everything => "the update of everything".to_owned(),
            Self::GoingBack(name) => format!("the way back of {}", called(name)),
            Self::Recovery(name) => format!("the recovery of {}", called(name)),
            Self::Undoing(name) => format!("undoing the update of {}", called(name)),
        }
    }

    pub fn went_well(&self) -> String {
        match self {
            Self::Update(name) => format!("{} {} updated", called(name), was(name)),
            Self::Everything => "the update of everything went through".to_owned(),
            Self::GoingBack(name) => format!("{} went back", called(name)),
            Self::Recovery(name) => format!("{} was recovered", called(name)),
            Self::Undoing(name) => format!("the update of {} was undone", called(name)),
        }
    }

    pub fn failed(&self) -> String {
        match self {
            Self::Update(name) => format!("{} {} not updated", called(name), was(name)),
            Self::Everything => "the update of everything failed".to_owned(),
            Self::GoingBack(name) => format!("{} did not go back", called(name)),
            Self::Recovery(name) => format!("{} was not recovered", called(name)),

            Self::Undoing(name) => {
                format!("the update of {} could not be undone", called(name))
            }
        }
    }
}

fn is(name: &str) -> &'static str {
    if super::program::is_the_system(name) {
        "are"
    } else {
        "is"
    }
}

fn was(name: &str) -> &'static str {
    if super::program::is_the_system(name) {
        "were"
    } else {
        "was"
    }
}
