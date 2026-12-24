use std::sync::Arc;

use tiller_config::MqttApi;
use tiller_protocol::{Call as _, calls::printer::EmergencyStop};

const OF_LOGINS: &str = "access.";
const OF_THE_BROKER: &str = "server.mqtt.";

#[derive(Clone, Debug)]
pub(crate) struct BrokerRights(Arc<MqttApi>);

impl BrokerRights {
    pub fn new(api: MqttApi) -> Self {
        Self(Arc::new(api))
    }

    pub fn user(&self) -> Option<&str> {
        self.0.user.as_deref()
    }

    pub fn include(&self, method: &str) -> bool {
        if method == EmergencyStop::METHOD {
            return true;
        }

        let is_never_told_a_broker = [OF_LOGINS, OF_THE_BROKER]
            .iter()
            .any(|prefix| method.starts_with(prefix));
        let is_named = self
            .0
            .methods
            .as_ref()
            .is_none_or(|named| named.iter().any(|name| name == method));

        is_named && !is_never_told_a_broker
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rights(methods: Option<&[&str]>) -> BrokerRights {
        BrokerRights::new(MqttApi {
            user: None,
            methods: methods.map(|names| names.iter().map(ToString::to_string).collect()),
        })
    }

    #[test]
    fn only_what_is_named_may_be_called_and_the_stop_always() {
        let narrow = rights(Some(&["printer.info", "access.get_api_key"]));

        assert!(narrow.include("printer.info"));
        assert!(narrow.include("printer.emergency_stop"));
        assert!(!narrow.include("printer.gcode.script"));
        assert!(!narrow.include("access.get_api_key"));
    }

    #[test]
    fn nothing_that_answers_with_a_token_is_ever_said_over_a_broker() {
        let whole = rights(None);

        assert!(whole.include("printer.gcode.script"));
        assert!(!whole.include("access.oneshot_token"));
        assert!(!whole.include("access.login"));
        assert!(!whole.include("server.mqtt.subscribe"));
    }
}
