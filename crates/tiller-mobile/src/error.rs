use std::io;

use thiserror::Error;
use tiller_client::{CloudflareError, SigningIn, format::sentence};
use tiller_link::{AuthorityError, LinkError};

#[derive(Debug, Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum MobileError {
    #[error("This is not an address of a printer.")]
    NotAnAddress,
    #[error("From outside only an address with https:// will do, since others can read along.")]
    UnprotectedAway,
    #[error("The key or the token is empty.")]
    EmptyCredential,
    #[error("What was kept of the printer's likeness cannot be read.")]
    LikenessNotUnderstood,
    #[error("{}", sentence(&.0.to_string()))]
    UnfitAuthority(#[source] AuthorityError),
    #[error("{}", sentence(&.0.to_string()))]
    LinkNotStarted(#[source] LinkError),
    #[error("{}", sentence(&.0.to_string()))]
    Cloudflare(#[from] CloudflareError),
    #[error("This phone could not start another thread.")]
    ThreadNotStarted(#[source] io::Error),
    #[error("This is not a number.")]
    NotANumber,
    #[error("{words}")]
    HeldBack { words: String },
    #[error("Nothing lies between {lowest} and {highest}.")]
    NotAScale { lowest: f64, highest: f64 },
    #[error(
        "Klipper is set up on the website or in the desktop app, so “{label}” does nothing here."
    )]
    SetupNotBuilt { label: String },
    #[error("This is not a place for a file.")]
    NotAPath,
    #[error("The time-lapse has no setting “{setting}”.")]
    UnknownSetting { setting: String },
    #[error("The setting “{setting}” has no such choice.")]
    NoSuchChoice { setting: String },
    #[error("{}", SigningIn::USERNAME_MISSING)]
    UsernameMissing,
    #[error("{}", SigningIn::PASSWORD_MISSING)]
    PasswordMissing,
    #[error("{}", SigningIn::API_KEY_MISSING)]
    ApiKeyMissing,
    #[error(
        "The phone gave a time zone that cannot be: {offset_seconds} seconds from UTC since \
         {since_epoch_seconds}."
    )]
    ZoneOutOfReason {
        since_epoch_seconds: i64,
        offset_seconds: i32,
    },
    #[error("This is not a kept sign-in.")]
    SignInNotUnderstood,
    #[error("The camera has no setting “{setting}” to change.")]
    UnknownCameraSetting { setting: String },
    #[error("The setting “{setting}” of the camera cannot be set to that.")]
    NoSuchCameraChoice { setting: String },
    #[error("{words}")]
    UnfitCameraName { words: String },
    #[error("A picture of {width} by {height} pixels cannot be painted.")]
    NotAPictureSize { width: u32, height: u32 },
    #[error("“{colour}” is not a colour.")]
    NotAColour { colour: String },
}
