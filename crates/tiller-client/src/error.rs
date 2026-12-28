use std::time::Duration;

use thiserror::Error;
use tiller_protocol::IncomingError;

use crate::{Question, Reason};

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("nothing is sent while the printer is not connected")]
    NotConnected,
    #[error("the action is not offered: {0}")]
    NotOffered(Reason),
    #[error("nobody has agreed to {:?}", .0.title)]
    NotAgreedTo(Question),
    #[error("the call could not be written")]
    Unwritable(#[source] serde_json::Error),
    #[error("a frame from the server could not be read")]
    Unreadable(#[from] IncomingError),
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum CloudflareError {
    #[error(
        "Cloudflare offers this app no sign-in: Managed OAuth is not turned on for the printer's \
         application"
    )]
    NotOffered,
    #[error("what Cloudflare answered cannot be read")]
    Unreadable,
    #[error("Cloudflare named an address for the sign-in that is not encrypted")]
    Unprotected,
    #[error("the app's own sign-in link cannot be used")]
    UnfitAppLink,
    #[error(
        "Cloudflare does not take this app, which has to be allowed for loopback clients{}",
        in_their_words(.words)
    )]
    NotRegistered { words: String },
    #[error("this answer does not belong to the sign-in that was begun")]
    AnotherSignIn,
    #[error("this sign-in has been answered already")]
    AlreadyAnswered,
    #[error("the answer to the sign-in names somebody else than was asked")]
    AnotherIssuer,
    #[error("Cloudflare did not let you in: this account is not on the printer's list")]
    NotOnTheList,
    #[error("Cloudflare did not let you in{}", in_their_words(.words))]
    Refused { words: String },
    #[error("nobody signed in within {} minutes", .0.as_secs() / 60)]
    NobodyCame(Duration),
}

fn in_their_words(words: &str) -> String {
    match words.trim() {
        "" => String::new(),
        words => format!(": {words}"),
    }
}
