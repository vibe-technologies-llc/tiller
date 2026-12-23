use tiller_protocol::{
    KlippyState, StatusTree,
    calls::printer::PrinterInfo,
    objects::{WEBHOOKS, Webhooks},
};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub state: KlippyState,
    pub reason: String,
    pub listening_process: Option<u32>,
    pub info: Option<PrinterInfo>,
    pub endpoints: Vec<String>,
    pub objects: Vec<String>,
    pub eventtime: f64,
    pub status: StatusTree,
}

impl Snapshot {
    pub fn klippers_process(&self) -> Option<u32> {
        let told = u32::try_from(self.info.as_ref()?.process_id?).ok()?;

        self.listening_process
            .filter(|listening| *listening == told)
    }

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
