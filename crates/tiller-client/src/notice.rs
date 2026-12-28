use crate::{CallError, Reason, SessionError};

const TYPED_NOTHING: &str = "The command";
const NO_REASON: &str = "The server gave no reason.";
const LOST: &str = "The connection was lost before the answer came. Look at the printer before \
                    pressing again.";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub words: String,
}

impl Notice {
    pub fn label_of_typed(text: &str) -> String {
        text.lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .unwrap_or(TYPED_NOTHING)
            .to_owned()
    }

    pub fn of_a_problem(pressed: &str, problem: &CallError) -> Self {
        match problem {
            CallError::Refused(refusal) => Self {
                title: format!("{pressed} was refused"),
                words: match refusal.message.trim() {
                    "" => NO_REASON.to_owned(),
                    words => words.to_owned(),
                },
            },

            CallError::Lost => Self {
                title: format!("{pressed} was not answered"),
                words: LOST.to_owned(),
            },

            CallError::Unexpected { .. } => Self {
                title: format!("{pressed} was answered in an unknown way"),
                words: problem.to_string(),
            },
        }
    }

    pub fn not_offered(pressed: &str, reason: &Reason) -> Self {
        Self {
            title: format!("{pressed} is not possible now"),
            words: reason.to_string(),
        }
    }

    pub fn held_back(pressed: &str, why: &str) -> Self {
        Self::never_left(pressed, &why)
    }

    pub fn not_sent(pressed: &str, error: &SessionError) -> Self {
        match error {
            SessionError::NotConnected => Self::never_left(pressed, &Reason::NotConnected),
            SessionError::NotOffered(reason) => Self::not_offered(pressed, reason),

            SessionError::NotAgreedTo(question) => Self {
                title: format!("{pressed} has to be agreed to first"),
                words: question.title.clone(),
            },

            SessionError::Unwritable(_) | SessionError::Unreadable(_) => {
                Self::never_left(pressed, error)
            }
        }
    }

    fn never_left(pressed: &str, why: &impl ToString) -> Self {
        Self {
            title: format!("{pressed} was not sent"),
            words: why.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use tiller_protocol::{ErrorCode, RpcError};

    use super::*;
    use crate::Question;

    fn refused(message: &str) -> CallError {
        CallError::Refused(RpcError {
            code: ErrorCode::METHOD_NOT_FOUND,
            message: message.to_owned(),
        })
    }

    #[test]
    fn a_refusal_is_told_in_the_printers_own_words() {
        let told = Notice::of_a_problem("Move X", &refused("Must home axis first\n"));
        let silent = Notice::of_a_problem("Move X", &refused(""));

        assert_eq!(told.title, "Move X was refused");
        assert_eq!(told.words, "Must home axis first");
        assert_eq!(silent.words, NO_REASON);
    }

    #[test]
    fn a_lost_answer_does_not_claim_that_nothing_happened() {
        let notice = Notice::of_a_problem("Pause", &CallError::Lost);

        assert_eq!(notice.title, "Pause was not answered");
        assert!(notice.words.contains("Look at the printer"));
    }

    #[test]
    fn what_was_typed_is_named_by_its_first_line() {
        assert_eq!(Notice::label_of_typed("\n G28 X \nG1 X10"), "G28 X");
        assert_eq!(Notice::label_of_typed(" \n"), TYPED_NOTHING);
    }

    #[test]
    fn a_press_that_never_left_says_so() {
        let offline = Notice::not_sent("Emergency stop", &SessionError::NotConnected);
        let early = Notice::not_sent("Resume", &SessionError::NotOffered(Reason::NotPaused));
        let unasked = Notice::not_sent(
            "Cancel print",
            &SessionError::NotAgreedTo(Question {
                title: "Cancel benchy.gcode?".to_owned(),
                consequence: String::new(),
                yes: String::new(),
                no: String::new(),
                is_provisional: false,
            }),
        );

        assert_eq!(offline.title, "Emergency stop was not sent");
        assert_eq!(offline.words, "Not connected to the printer");
        assert_eq!(early.title, "Resume is not possible now");
        assert_eq!(early.words, "The print is not paused");
        assert_eq!(unasked.title, "Cancel print has to be agreed to first");
        assert_eq!(unasked.words, "Cancel benchy.gcode?");
    }
}
