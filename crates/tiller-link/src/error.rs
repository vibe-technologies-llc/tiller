use std::{io, path::PathBuf, sync::Arc};

#[cfg(feature = "webrtc")]
use str0m::{RtcError, error::SdpError};
use thiserror::Error;
use tiller_client::{CloudflareError, Stranger};
#[cfg(feature = "webrtc")]
use tiller_protocol::calls::webcams::SignallingError;
use tokio_rustls::rustls;
use tokio_tungstenite::tungstenite;

use crate::Address;

#[derive(Debug, Error)]
pub enum LinkError {
    #[error("{0:?} is not an address of a printer")]
    NotAnAddress(String),
    #[error("encryption could not be set up")]
    EncryptionUnavailable(#[source] rustls::Error),
    #[error("the connection's runtime could not be started")]
    RuntimeNotStarted(#[source] io::Error),
    #[error("the connection's thread could not be started")]
    ThreadNotStarted(#[source] io::Error),

    #[error("no machine named {host} was found")]
    NameNotFound {
        host: String,
        #[source]
        source: io::Error,
    },
    #[error("{0} refused the connection: nothing is listening there")]
    Refused(Address),
    #[error("{address} could not be reached")]
    Unreachable {
        address: Address,
        #[source]
        source: io::Error,
    },
    #[error("{0} did not answer in time")]
    TimedOut(Address),

    #[error("{0} does not speak https")]
    NotEncrypted(Address),
    #[error("the certificate of {0} has expired, or this device's clock is wrong")]
    CertificateExpired(Address),
    #[error("the certificate of {0} is not valid yet, or this device's clock is wrong")]
    CertificateNotValidYet(Address),
    #[error("the certificate {0} shows was made for another name")]
    CertificateForAnotherName(Address),
    #[error(
        "the certificate of {0} comes from an authority that is not known here; if it is your \
         own, add it under \"Certificate authority\" for the printer"
    )]
    AuthorityUnknown(Address),
    #[error(
        "the server at {0} shows an authority in place of a certificate of its own; make one, sign a \
         certificate for this name with it, and add the authority under \"Certificate \
         authority\" for the printer"
    )]
    AuthorityShownAsTheServer(Address),
    #[error("the certificate of {address} is not trusted")]
    CertificateNotTrusted {
        address: Address,
        #[source]
        source: rustls::Error,
    },
    #[error("no encrypted connection to {address} could be agreed on")]
    EncryptionFailed {
        address: Address,
        #[source]
        source: io::Error,
    },

    #[error("what answers at {0} is not a printer's server")]
    NotAPrintersServer(Address),
    #[error("the server at {0} does not let this app in")]
    Unauthorised(Address),
    #[error("{0} answers, but the printer's server behind it does not")]
    NothingBehindProxy(Address),
    #[error("{address} sends visitors on to {location:?}")]
    Redirected { address: Address, location: String },
    #[error("the server at {address} turned the connection down with status {status}")]
    TurnedDown { address: Address, status: u16 },
    #[error("the server at {address} has nothing at {path}")]
    NothingThere { address: Address, path: String },
    #[error("the address of the camera at {host} cannot be asked")]
    UnfitCameraAddress { host: String },
    #[error("what {0} sends is no stream of pictures")]
    NoPictures(Address),
    #[cfg(feature = "video")]
    #[error("the head of the camera's video cannot be read")]
    UnreadableVideoHead,
    #[cfg(feature = "video")]
    #[error("the camera's video is larger than this app takes")]
    VideoTooLarge,
    #[cfg(feature = "video")]
    #[error("the camera's video has more pictures in one piece than this app takes")]
    CrowdedVideo,
    #[cfg(feature = "video")]
    #[error("the camera's video could not be decoded")]
    UndecodableVideo(#[source] rusty_h264_decoder::DecodeError),
    #[cfg(feature = "webrtc")]
    #[error("what the streamer at {address} said about its video was not understood")]
    SignalNotUnderstood {
        address: Address,
        #[source]
        source: SignallingError,
    },
    #[cfg(feature = "webrtc")]
    #[error("the connection the streamer at {address} offers cannot be read")]
    UnfitOffer {
        address: Address,
        #[source]
        source: SdpError,
    },
    #[cfg(feature = "webrtc")]
    #[error("the streamer at {0} has no video in H.264")]
    NoKnownVideo(Address),
    #[cfg(feature = "webrtc")]
    #[error("no way was found for the camera's video from the streamer to here")]
    NoWayThrough,
    #[cfg(feature = "webrtc")]
    #[error("no port on this device could be opened for the camera's video")]
    NoPortForVideo(#[source] io::Error),
    #[cfg(feature = "webrtc")]
    #[error("the connection for the camera's video broke")]
    BrokenVideoConnection(#[source] RtcError),
    #[cfg(feature = "webrtc")]
    #[error("the app has no token to be let in with")]
    NoToken,
    #[error("{words}")]
    RefusedInWords { address: Address, words: String },

    #[error("{} could not be read", .file.display())]
    FileNotRead {
        file: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} became shorter while it was sent", .0.display())]
    FileChanged(PathBuf),
    #[error("{} could not be written", .file.display())]
    FileNotWritten {
        file: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("the printer's likeness changed while connecting")]
    LikenessChanged,
    #[error("{address} is another printer than the one tiller knows")]
    AnotherPrinter {
        address: Address,
        stranger: Box<Stranger>,
    },
    #[error("{0} asks for a key, which the printer at home never did")]
    AsksForAKeyAllOfASudden(Address),

    #[error("{host} could not be found: there is no internet here, or the name is wrong")]
    NoInternet { host: String },
    #[error("Cloudflare asks for a sign-in before it lets anybody through to {0}")]
    AsksToSignIn(Address),
    #[error("the sign-in at Cloudflare is over")]
    SignInOver(Address),
    #[error("Cloudflare does not let you in: this account is not on the list of {0}")]
    NotOnTheList(Address),
    #[error("{address} refuses what Cloudflare said of you: {words}")]
    DoorClosed { address: Address, words: String },
    #[error(
        "Cloudflare answers, but the tunnel to the printer is down: cloudflared is not running \
         there, or the printer has no internet"
    )]
    TunnelDown(Address),
    #[error("{home}; and from outside, {away}")]
    NowhereFound {
        home: Arc<LinkError>,
        #[source]
        away: Arc<LinkError>,
    },
    #[error(transparent)]
    Cloudflare(#[from] CloudflareError),
    #[error("no port on this device could be opened for the browser to answer to")]
    NotListening(#[source] io::Error),
    #[error("this system gives no random numbers")]
    NoRandomness(#[from] getrandom::Error),

    #[error("the server closed the connection")]
    ServerLeft,
    #[error("the server fell silent")]
    Silent,
    #[error("the server stopped taking what is sent to it")]
    NotReading,
    #[error("the server sent more at once than this app takes")]
    TooLarge,
    #[error("the connection broke")]
    Broken(#[source] Box<tungstenite::Error>),
}

impl LinkError {
    pub fn only_a_sign_in_is_missing(&self) -> bool {
        match self {
            Self::NowhereFound { home, away } => {
                let is_worth_telling = matches!(
                    **home,
                    Self::AnotherPrinter { .. } | Self::AsksForAKeyAllOfASudden(_)
                );

                matches!(**away, Self::AsksToSignIn(_)) && !is_worth_telling
            }

            _ => false,
        }
    }

    pub fn stranger(&self) -> Option<(&Address, &Stranger)> {
        match self {
            Self::AnotherPrinter { address, stranger } => Some((address, stranger)),
            Self::NowhereFound { home, away } => home.stranger().or_else(|| away.stranger()),
            _ => None,
        }
    }

    pub fn from_outside(&self) -> Option<&Self> {
        match self {
            Self::NowhereFound { away, .. } => Some(away),
            _ => None,
        }
    }

    pub fn is_answered_by_signing_in(&self) -> bool {
        match self {
            Self::AsksToSignIn(_) | Self::SignInOver(_) | Self::NotOnTheList(_) => true,
            Self::NowhereFound { away, .. } => away.is_answered_by_signing_in(),
            _ => false,
        }
    }
}

#[derive(Debug, PartialEq, Error)]
pub enum AuthorityError {
    #[error("the file is larger than 64 KB, so it is no certificate")]
    TooLarge,
    #[error("the file holds no certificate in PEM or DER form")]
    NoCertificate,
    #[error("the file holds a private key, which tiller never wants: choose the certificate alone")]
    PrivateKey,
    #[error("a certificate in the file cannot be read")]
    Unreadable,
    #[error(
        "{0} is a certificate but no authority: make an authority, sign the printer's certificate \
         with it, and add the authority"
    )]
    NotAnAuthority(String),
    #[error("{0} is out of date")]
    Expired(String),
    #[error("{0} does not hold yet, or this device's clock is wrong")]
    NotValidYet(String),
    #[error("{name} cannot be used as an authority")]
    Unusable {
        name: String,
        #[source]
        source: rustls::Error,
    },
}
