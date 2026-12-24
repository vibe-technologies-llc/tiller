use std::sync::Arc;

use tiller_protocol::{KlippyState, StatusTree, calls::printer::PrinterInfo};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Peer {
    pub process: Option<u32>,
    pub user: u32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub state: KlippyState,
    pub reason: String,
    pub peer: Option<Peer>,
    pub info: Option<PrinterInfo>,
    pub endpoints: Vec<String>,
    pub objects: Vec<String>,
    pub eventtime: f64,
    pub status: StatusTree,
    pub before_the_link_went: Option<Arc<Snapshot>>,
}

impl Snapshot {
    pub fn process(&self) -> Option<u32> {
        let told = u32::try_from(self.info.as_ref()?.process_id?).ok()?;

        self.peer?.process.filter(|listening| *listening == told)
    }

    pub fn runs_as(&self) -> Option<u32> {
        self.peer.map(|peer| peer.user)
    }
}
