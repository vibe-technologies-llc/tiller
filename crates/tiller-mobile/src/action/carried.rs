use std::sync::Arc;

use tiller_client::Action;

#[derive(Debug, PartialEq, uniffi::Object)]
pub struct CarriedDeed(Action);

impl CarriedDeed {
    pub(super) fn holding(action: Action) -> Arc<Self> {
        Arc::new(Self(action))
    }

    pub(super) fn action(&self) -> Action {
        self.0.clone()
    }
}
