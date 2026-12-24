use std::fmt::{self, Display, Formatter};

use serde::{Deserialize, Serialize};

use crate::ConfigError;

const FIELDS_FOLLOW: char = '=';

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct StatusObject {
    pub name: String,
    pub fields: Option<Vec<String>>,
}

impl StatusObject {
    fn read(written: &str) -> Option<Self> {
        let (name, fields) = match written.split_once(FIELDS_FOLLOW) {
            Some((name, fields)) => (name, Some(fields)),
            None => (written, None),
        };

        let name = Some(name.trim()).filter(|name| !name.is_empty())?;
        let fields = fields
            .filter(|fields| !fields.trim().is_empty())
            .map(|fields| {
                fields
                    .split(',')
                    .map(|field| Some(field.trim().to_owned()).filter(|field| !field.is_empty()))
                    .collect::<Option<Vec<_>>>()
            });

        Some(Self {
            name: name.to_owned(),
            fields: match fields {
                Some(fields) => Some(fields?),
                None => None,
            },
        })
    }
}

impl TryFrom<String> for StatusObject {
    type Error = ConfigError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        Some(written.trim())
            .filter(|written| !written.contains(char::is_control))
            .and_then(Self::read)
            .ok_or(ConfigError::MqttStatusObject { object: written })
    }
}

impl From<StatusObject> for String {
    fn from(object: StatusObject) -> Self {
        object.to_string()
    }
}

impl Display for StatusObject {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.name)?;

        match &self.fields {
            Some(fields) => write!(formatter, "{FIELDS_FOLLOW}{}", fields.join(",")),
            None => Ok(()),
        }
    }
}
