use serde_json::{Map, Value};
use tiller_protocol::calls::timelapse::TimelapseSettings;

use crate::ticket::Settle;

pub struct Waiting {
    pub id: i64,
    pub caller: Box<dyn Settle>,
}

pub fn with(settings: &TimelapseSettings, changed: Map<String, Value>) -> TimelapseSettings {
    let Ok(Value::Object(mut whole)) = serde_json::to_value(settings) else {
        return settings.clone();
    };

    whole.extend(changed);
    serde_json::from_value(Value::Object(whole)).unwrap_or_else(|_| settings.clone())
}
