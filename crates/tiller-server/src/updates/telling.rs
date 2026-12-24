use std::sync::atomic::{AtomicU64, Ordering};

use tiller_protocol::{Notification, calls::updates::UpdateResponse};

use crate::{ApiError, App, api_error::in_full};

static NEXT: AtomicU64 = AtomicU64::new(1);

pub(super) struct Telling<'a> {
    app: &'a App,
    application: String,
    proc_id: u64,
}

impl<'a> Telling<'a> {
    pub fn about(app: &'a App, application: impl Into<String>) -> Self {
        Self {
            app,
            application: application.into(),
            proc_id: NEXT.fetch_add(1, Ordering::Relaxed),
        }
    }

    pub fn say(&self, message: impl Into<String>) {
        self.send(message.into(), false);
    }

    pub fn end<T>(&self, how: Result<T, ApiError>) -> Result<T, ApiError> {
        let message = match &how {
            Ok(_) => UpdateResponse::FINISHED.to_owned(),
            Err(error) => format!("{}{}", UpdateResponse::FAILED, in_full(error)),
        };

        self.send(message, true);

        how
    }

    fn send(&self, message: String, complete: bool) {
        tracing::info!(application = self.application, message, "an update");
        self.app.notify(&Notification::UpdateResponded {
            response: UpdateResponse {
                application: self.application.clone(),
                proc_id: self.proc_id,
                message,
                complete,
            },
        });
    }
}
