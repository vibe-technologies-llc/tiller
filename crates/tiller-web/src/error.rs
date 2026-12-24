use thiserror::Error;
use tiller_client::format;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum LinkError {
    #[error(
        "another printer may have this address. Check it before removing and adding the printer again"
    )]
    AnotherPrinter,
    #[error("the browser cannot check this printer’s identity")]
    CannotCheck,
    #[error("the browser does not allow this connection")]
    NotAllowed,
    #[error("the server could not be reached")]
    Unreachable,
    #[error("the server did not answer in time")]
    TimedOut,
    #[error("the server closed the connection")]
    ServerLeft,
    #[error("the connection broke")]
    Broken,
    #[error("the server fell silent")]
    Silent,
    #[error("the server stopped taking what is sent to it")]
    NotReading,
    #[error("your sign-in at Cloudflare is over")]
    SignInOver,
    #[error("you are not let in from outside: this account is not on the printer's list any more")]
    NotLetIn,
    #[error("the tunnel stands, but the printer's server behind it does not answer")]
    NothingBehindTheTunnel,
    #[error(
        "Cloudflare answers, but the tunnel to the printer is down: cloudflared is not running \
         there, or the printer has no internet"
    )]
    TunnelDown,
}

impl LinkError {
    pub fn sentence(self) -> String {
        format::sentence(&self.to_string())
    }
}
