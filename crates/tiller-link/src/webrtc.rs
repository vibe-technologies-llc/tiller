mod crypto;
mod session;
mod signals;

use std::time::Duration;

use async_channel::Sender;
use tiller_client::WebRtcHope;
use tiller_protocol::{Secret, calls::webcams::Signalling};

#[cfg(feature = "test-support")]
pub use self::crypto::provider;
pub use self::session::Session;
use crate::{Address, Vouching};

pub type TokensOnDemand = Sender<Sender<Secret>>;

#[derive(Clone)]
pub struct WebRtcCall {
    pub address: Address,
    pub vouching: Vouching,
    pub path: String,
    pub pass: Option<Secret>,
    pub tokens: Option<TokensOnDemand>,
    pub signalling: Signalling,
    pub answers_within: Duration,
    pub connects_within: Duration,
    pub shows_within: Duration,
    pub silence: Duration,
}

impl WebRtcCall {
    pub fn new(address: Address, vouching: Vouching, path: String, signalling: Signalling) -> Self {
        Self {
            address,
            vouching,
            path,
            pass: None,
            tokens: None,
            signalling,
            answers_within: WebRtcHope::ANSWERS_WITHIN,
            connects_within: WebRtcHope::CONNECTS_WITHIN,
            shows_within: WebRtcHope::SHOWS_WITHIN,
            silence: WebRtcHope::FALLS_SILENT_FOR,
        }
    }
}

#[cfg(all(test, feature = "test-support"))]
mod tests;
