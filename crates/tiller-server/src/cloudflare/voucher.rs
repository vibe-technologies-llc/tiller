use std::{
    fmt::{self, Debug, Formatter},
    time::Instant,
};

use crate::until::until;

#[derive(Clone, PartialEq, Eq)]
pub struct Voucher {
    name: String,
    until: Instant,
}

impl Voucher {
    pub(crate) fn new(name: String, until: Instant) -> Self {
        Self { name, until }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub(crate) async fn runs_out(&self) {
        until(Some(self.until.into())).await;
    }
}

impl Debug for Voucher {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Voucher")
            .field("until", &self.until)
            .finish_non_exhaustive()
    }
}
