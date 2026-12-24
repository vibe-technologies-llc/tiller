use thiserror::Error;

#[derive(Debug, Error)]
pub enum BeaconError {
    #[error("this computer takes no part in mDNS")]
    NoMulticast(#[source] mdns_sd::Error),
    #[error("the announcement was not taken")]
    NotTaken(#[source] mdns_sd::Error),
    #[error("starting it was broken off")]
    BrokenOff,
}
