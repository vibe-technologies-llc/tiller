use tiller_config::{MqttSection, MqttTopic};

use crate::App;

const USUAL_NAME: &str = "printer";

#[derive(Clone, Debug)]
pub struct Topics {
    instance: String,
}

impl Topics {
    pub async fn of(app: &App, section: &MqttSection) -> Self {
        let instance = match &section.instance_name {
            Some(name) => name.to_string(),
            None => app
                .host()
                .machine()
                .host_name()
                .await
                .ok()
                .flatten()
                .and_then(|name| MqttTopic::try_from(name).ok())
                .map_or_else(|| USUAL_NAME.to_owned(), String::from),
        };

        Self { instance }
    }

    pub fn instance(&self) -> &str {
        &self.instance
    }

    pub fn api_request(&self) -> String {
        format!("{}/moonraker/api/request", self.instance)
    }

    pub fn api_response(&self) -> String {
        format!("{}/moonraker/api/response", self.instance)
    }

    pub fn server_status(&self) -> String {
        format!("{}/moonraker/status", self.instance)
    }

    pub fn klipper_status(&self) -> String {
        format!("{}/klipper/status", self.instance)
    }

    pub fn klipper_state(&self, object: &str, field: &str) -> String {
        format!("{}/klipper/state/{object}/{field}", self.instance)
    }

    pub fn printer_in_short(&self) -> String {
        format!("{}/tiller/state", self.instance)
    }

    pub fn below_the_instance(&self, topic: &str) -> String {
        format!("{}/{topic}", self.instance)
    }
}
