#![allow(clippy::used_underscore_binding)]

use std::collections::HashMap;

use zbus::{OwnedVariant, interface, object_server::SignalEmitter};

use super::ShownNotice;

pub const NOTIFICATIONS: &str = "org.freedesktop.Notifications";
pub const NOTIFICATIONS_PATH: &str = "/org/freedesktop/Notifications";

pub struct Teller {
    abilities: Vec<&'static str>,
    pub shown: Vec<ShownNotice>,
}

impl Teller {
    pub fn able_to(abilities: &[&'static str]) -> Self {
        Self {
            abilities: abilities.to_vec(),
            shown: Vec::new(),
        }
    }
}

#[allow(clippy::needless_pass_by_value)]
#[interface(name = "org.freedesktop.Notifications")]
impl Teller {
    fn get_capabilities(&self) -> Vec<&'static str> {
        self.abilities.clone()
    }

    #[allow(clippy::too_many_arguments)]
    fn notify(
        &mut self,
        _app_name: String,
        _replaces_id: u32,
        _app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        mut hints: HashMap<String, OwnedVariant>,
        _expire_timeout: i32,
    ) -> u32 {
        let id = u32::try_from(self.shown.len()).unwrap() + 1;
        let urgency = hints
            .remove("urgency")
            .and_then(|urgency| urgency.try_into().ok())
            .unwrap_or_default();

        self.shown.push(ShownNotice {
            id,
            title: summary,
            body,
            actions,
            urgency,
        });
        id
    }

    #[zbus(signal)]
    pub async fn action_invoked(
        emitter: &SignalEmitter<'_>,
        id: u32,
        action_key: &str,
    ) -> zbus::Result<()>;
}
