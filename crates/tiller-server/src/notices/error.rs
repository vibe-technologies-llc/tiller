use std::{error, iter::successors};

use hyper::StatusCode;
use thiserror::Error;
use tiller_protocol::calls::notices::NoticeService;

use crate::WayOutError;

#[derive(Debug, Error)]
pub enum NoticeError {
    #[error("Notice receiver {0} not found")]
    ReceiverUnknown(String),
    #[error("there are {limit} receivers of notices already, no more fit")]
    TooManyReceivers { limit: usize },
    #[error("a receiver of notices needs a name of at most {limit} characters")]
    UnfitName { limit: usize },
    #[error("there is a receiver of notices called '{0}' already")]
    NameTaken(String),
    #[error("a share of the print lies between 1 and 99 percent, {0} does not")]
    UnfitShare(u8),
    #[error("at most {limit} shares of a print can be told")]
    TooManyShares { limit: usize },
    #[error("a quiet time ends at another time than it begins")]
    QuietTimeWithoutEnd,
    #[error("that is not an address, which looks like https://ntfy.example.com")]
    UnfitAddress,
    #[error("a user and a password have no place in an address, use a token")]
    CredentialsInAddress,
    #[error("only the server is needed here, without anything after its name")]
    MoreThanAServer,
    #[error(
        "{host} is not on the home network, so its address has to begin with https, or anybody \
         on the way could read along"
    )]
    NotEncryptedOutsideHome { host: String },
    #[error("{0:?} needs an address")]
    AddressMissing(NoticeService),
    #[error("{0:?} needs a token")]
    TokenMissing(NoticeService),
    #[error("that is not a token of the kind {0:?} gives out")]
    UnfitToken(NoticeService),
    #[error("{0:?} needs to know where the notices go")]
    DestinationMissing(NoticeService),
    #[error("{service:?} has no use for '{field}'")]
    NotForThisService {
        service: NoticeService,
        field: &'static str,
    },
    #[error(
        "that is not the address of a Discord webhook, which begins with \
         https://discord.com/api/webhooks/"
    )]
    NotADiscordWebhook,
    #[error("a chat of Telegram is a number such as -1001234567890, or a name such as @printers")]
    UnfitChat,
    #[error("a room of Matrix is named by its id, which begins with an exclamation mark")]
    UnfitRoom,
    #[error("a topic of ntfy is at most 64 letters, digits, `-` and `_`")]
    UnfitTopic,
}

impl NoticeError {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::ReceiverUnknown(_) => StatusCode::NOT_FOUND,
            _ => StatusCode::BAD_REQUEST,
        }
    }
}

#[derive(Debug, Error)]
pub enum DeliveryError {
    #[error("the notice did not get to {host}")]
    NotHandedOver {
        host: String,
        #[source]
        source: WayOutError,
    },
    #[error("{host} refused the notice: {}", in_words(*.status, .said.as_deref()))]
    Refused {
        host: String,
        status: StatusCode,
        said: Option<String>,
    },
    #[error("{host} points to another address ({status}), where a notice is not sent after it")]
    SentElsewhere { host: String, status: StatusCode },
    #[error("{host} did not say where it put the picture")]
    PictureLost { host: String },
}

fn in_words(status: StatusCode, said: Option<&str>) -> String {
    match said {
        Some(said) => format!("{said} ({status})"),
        None => status.to_string(),
    }
}

impl DeliveryError {
    pub fn may_be_tried_again(&self, does_not_count_twice: bool) -> bool {
        match self {
            Self::NotHandedOver { source, .. } if source.may_have_arrived() => does_not_count_twice,
            Self::NotHandedOver { source, .. } => source.may_pass(),

            Self::Refused { status, .. } => match *status {
                StatusCode::TOO_MANY_REQUESTS | StatusCode::SERVICE_UNAVAILABLE => true,
                StatusCode::REQUEST_TIMEOUT => does_not_count_twice,
                status => status.is_server_error() && does_not_count_twice,
            },

            Self::SentElsewhere { .. } | Self::PictureLost { .. } => false,
        }
    }

    pub fn is_a_refusal(&self) -> bool {
        matches!(self, Self::Refused { status, .. } if status.is_client_error()
            && *status != StatusCode::TOO_MANY_REQUESTS
            && *status != StatusCode::REQUEST_TIMEOUT)
    }

    pub fn in_full(&self) -> String {
        successors(Some(self as &dyn error::Error), |error| error.source())
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(": ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_may_have_arrived_is_sent_again_only_where_it_cannot_count_twice() {
        let not_handed_over = |source| DeliveryError::NotHandedOver {
            host: "ntfy.sh".to_owned(),
            source,
        };
        let refused = |status| DeliveryError::Refused {
            host: "ntfy.sh".to_owned(),
            status,
            said: None,
        };

        for (error, whatever_happens, where_it_cannot_count_twice) in [
            (
                not_handed_over(WayOutError::NoAnswer { seconds: 1 }),
                false,
                true,
            ),
            (
                not_handed_over(WayOutError::TookTooLong { seconds: 1 }),
                true,
                true,
            ),
            (not_handed_over(WayOutError::OutsideHome), false, false),
            (refused(StatusCode::TOO_MANY_REQUESTS), true, true),
            (refused(StatusCode::BAD_GATEWAY), false, true),
            (refused(StatusCode::FORBIDDEN), false, false),
        ] {
            assert_eq!(error.may_be_tried_again(false), whatever_happens, "{error}");
            assert_eq!(
                error.may_be_tried_again(true),
                where_it_cannot_count_twice,
                "{error}"
            );
        }
    }
}
