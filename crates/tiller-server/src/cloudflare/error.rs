use axum::http::StatusCode;
use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum DoorError {
    #[error(
        "this name is only for those Cloudflare Access let through, and it said nothing of this \
         request; at home, use the printer's own address"
    )]
    NotVouchedFor,
    #[error("what Cloudflare Access said of this request cannot be read")]
    Unreadable,
    #[error("what Cloudflare Access said is not signed with RS256")]
    AnotherAlgorithm,
    #[error("Cloudflare Access signed for another team than `team` under `[cloudflare]`")]
    AnotherTeam,
    #[error(
        "Cloudflare Access signed for another application than `audience` under `[cloudflare]`"
    )]
    AnotherApplication,
    #[error("the session with Cloudflare Access is over, sign in again")]
    Expired,
    #[error("the session with Cloudflare Access has not begun yet; is this printer's clock right?")]
    NotYetValid,
    #[error("Cloudflare Access named nobody")]
    NamesNobody,
    #[error("the keys of the team at Cloudflare Access could not be fetched, try again shortly")]
    KeysOutOfReach,
    #[error("the team at Cloudflare Access has no such key")]
    UnknownKey,
    #[error("the signature is not that of Cloudflare Access")]
    WrongSignature,
}

impl DoorError {
    pub fn status(self) -> StatusCode {
        match self {
            Self::KeysOutOfReach => StatusCode::SERVICE_UNAVAILABLE,

            Self::NotVouchedFor
            | Self::Unreadable
            | Self::AnotherAlgorithm
            | Self::AnotherTeam
            | Self::AnotherApplication
            | Self::Expired
            | Self::NotYetValid
            | Self::NamesNobody
            | Self::UnknownKey
            | Self::WrongSignature => StatusCode::FORBIDDEN,
        }
    }
}
