use axum::http::StatusCode;
use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum Refusal {
    #[error("Unauthorized")]
    Unknown,
    #[error("Unauthorized, Force Logins Enabled")]
    LoginsForced,
    #[error("JWT Decode Error")]
    InvalidToken,
    #[error("Invalid API Key")]
    InvalidApiKey,
}

#[derive(Debug, Error)]
pub enum AccessError {
    #[error(transparent)]
    Refused(#[from] Refusal),
    #[error("{0} may not be called over MQTT")]
    NotOverABroker(String),
    #[error("Invalid challenge, expected 32 bytes in unpadded base64url")]
    InvalidChallenge,
    #[error("Too many requests for proof, try again in 1 s")]
    TooManyProofs,
    #[error("Invalid username or password")]
    WrongCredentials,
    #[error("Invalid Password")]
    WrongPassword,
    #[error("Invalid Refresh Token")]
    InvalidRefreshToken,
    #[error("Too many failed attempts to sign in, try again in {seconds} s")]
    SlowDown { seconds: u128 },
    #[error("Too many are signing in at once, try again later")]
    TooManySignIns,
    #[error("LDAP authentication not available")]
    NoLdap,
    #[error("Invalid 'source': neither moonraker nor ldap")]
    UnknownSource,
    #[error("No user logged in")]
    NobodySignedIn,
    #[error(
        "Signed in through Cloudflare Access: sign out at /cdn-cgi/access/logout, there is no \
         password here"
    )]
    SignedInAtCloudflare,
    #[error("Invalid Request for user {0}")]
    ReservedUser(String),
    #[error("User {0} already exists")]
    UserExists(String),
    #[error("No registered user: {0}")]
    UserMissing(String),
    #[error("Cannot delete logged in user {0}")]
    OwnUser(String),
    #[error("a username is made of 1 to {longest} bytes and has no control characters")]
    UnfitUsername { longest: usize },
    #[error("a password is made of 1 to {longest} bytes")]
    UnfitPassword { longest: usize },
    #[error("Internal Server Error")]
    NoRandomness(#[from] getrandom::Error),
    #[error("Internal Server Error")]
    Hashing(#[from] argon2::password_hash::Error),
    #[error("Internal Server Error")]
    HashingStopped,
}

impl AccessError {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::Refused(_)
            | Self::WrongCredentials
            | Self::InvalidRefreshToken
            | Self::NoLdap => StatusCode::UNAUTHORIZED,

            Self::SlowDown { .. } | Self::TooManySignIns | Self::TooManyProofs => {
                StatusCode::TOO_MANY_REQUESTS
            }

            Self::InvalidChallenge
            | Self::WrongPassword
            | Self::UnknownSource
            | Self::NobodySignedIn
            | Self::SignedInAtCloudflare
            | Self::ReservedUser(_)
            | Self::UserExists(_)
            | Self::UserMissing(_)
            | Self::OwnUser(_)
            | Self::UnfitUsername { .. }
            | Self::UnfitPassword { .. } => StatusCode::BAD_REQUEST,

            Self::NotOverABroker(_) => StatusCode::FORBIDDEN,

            Self::NoRandomness(_) | Self::Hashing(_) | Self::HashingStopped => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        }
    }
}
