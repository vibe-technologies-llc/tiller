use tiller_protocol::{
    KlippyState, StatusTree,
    calls::printer::PrinterInfo,
    objects::{WEBHOOKS, Webhooks},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub state: KlippyState,
    pub reason: String,
    pub info: Option<PrinterInfo>,
    pub endpoints: Vec<String>,
    pub objects: Vec<String>,
    pub eventtime: f64,
    pub status: StatusTree,
}

impl Snapshot {
    pub(crate) fn adopt_state_from_status(&mut self) -> bool {
        let Some(webhooks) = self.status.read::<Webhooks>(WEBHOOKS) else {
            return false;
        };
        let has_changed = self.state != webhooks.state;

        self.state = webhooks.state;
        self.reason.clone_from(&webhooks.state_message);

        if let Some(info) = &mut self.info {
            info.state = webhooks.state;
            info.state_message = webhooks.state_message;
        }

        has_changed
    }
}
