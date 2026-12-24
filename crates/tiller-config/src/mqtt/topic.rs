use std::fmt::{self, Display, Formatter};

use serde::{Deserialize, Serialize};

use crate::ConfigError;

const LONGEST: usize = 512;
const WILDCARDS: [char; 2] = ['+', '#'];
const OF_THE_BROKER_ITSELF: char = '$';

#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct MqttTopic(String);

impl MqttTopic {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for MqttTopic {
    type Error = ConfigError;

    fn try_from(topic: String) -> Result<Self, Self::Error> {
        let fits = !topic.is_empty()
            && topic.len() <= LONGEST
            && !topic.starts_with(OF_THE_BROKER_ITSELF)
            && !topic.contains(WILDCARDS)
            && !topic.contains(char::is_control);

        if fits {
            Ok(Self(topic))
        } else {
            Err(ConfigError::MqttTopic { topic })
        }
    }
}

impl From<MqttTopic> for String {
    fn from(topic: MqttTopic) -> Self {
        topic.0
    }
}

impl Display for MqttTopic {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
