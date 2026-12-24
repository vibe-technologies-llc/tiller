use std::path::Path;

use serde_json::{Map, Value};

use super::{
    ImportError, LeftOut,
    conf::{Comments, Conf, Options, Part, from_home, parts_of, text_of},
};

const BESIDE_THE_DATA: &str = "moonraker.secrets";
const SECRETS: &str = "secrets";
const DATA_PATH: &str = "data_path";

#[derive(Debug, PartialEq, Eq)]
pub enum Unrendered {
    Computed,
    SecretMissing(String),
}

impl Unrendered {
    pub fn why(&self) -> String {
        match self {
            Self::Computed => {
                "it is worked out by a template, which tillerd does not run".to_owned()
            }

            Self::SecretMissing(name) => {
                format!("it names the secret {name}, which is not in {BESIDE_THE_DATA}")
            }
        }
    }
}

pub struct Secrets {
    values: Value,
    data: String,
}

impl Secrets {
    pub fn of(conf: &Conf, data: &Path) -> Result<(Self, Option<LeftOut>), ImportError> {
        let beside = data.join(BESIDE_THE_DATA);
        let named = conf
            .section(SECRETS)
            .and_then(|options| options.get("secrets_path"))
            .map(|path| from_home(path));

        let found = [Some(beside), named]
            .into_iter()
            .flatten()
            .find(|path| path.is_file());

        let mut unread = None;
        let mut values = Value::Null;

        if let Some(path) = found {
            let text = text_of(&path)?;

            values = read(&path, &text).unwrap_or_else(|| {
                unread = Some(LeftOut::new(
                    path.display().to_string(),
                    "it is neither json nor sections with options",
                ));

                Value::Null
            });
        }

        let secrets = Self {
            values,
            data: data.display().to_string(),
        };

        Ok((secrets, unread))
    }

    pub fn put_into(&self, text: &str) -> Result<String, Unrendered> {
        let mut rendered = String::new();
        let mut rest = text;

        while let Some((before, after)) = rest.split_once('{') {
            let (named, left) = after.split_once('}').ok_or(Unrendered::Computed)?;

            rendered.push_str(before);
            rendered.push_str(&self.value_of(named.trim())?);
            rest = left;
        }

        rendered.push_str(rest);

        Ok(rendered)
    }

    fn value_of(&self, named: &str) -> Result<String, Unrendered> {
        if named == DATA_PATH {
            return Ok(self.data.clone());
        }

        let is_a_name = |part: &str| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|sign| sign.is_alphanumeric() || sign == '_')
        };

        let mut parts = named.split('.');

        if parts.next() != Some(SECRETS) || !parts.clone().all(is_a_name) {
            return Err(Unrendered::Computed);
        }

        match parts.try_fold(&self.values, |within, part| within.get(part)) {
            Some(Value::String(text)) => Ok(text.clone()),
            Some(other @ (Value::Number(_) | Value::Bool(_))) => Ok(other.to_string()),
            _ => Err(Unrendered::SecretMissing(named.to_owned())),
        }
    }
}

fn read(path: &Path, text: &str) -> Option<Value> {
    if let Ok(values) = serde_json::from_str::<Value>(text) {
        return values.is_object().then_some(values);
    }

    let as_values = |options: Options| {
        options
            .into_iter()
            .map(|(option, value)| (option, Value::String(value)))
            .collect::<Map<_, _>>()
    };

    let sections = parts_of(path, text, Comments::OnLinesOfTheirOwn)
        .ok()?
        .into_iter()
        .filter_map(|part| match part {
            Part::Section(name, options) => Some((name, Value::Object(as_values(options)))),
            Part::Include(_) => None,
        });

    Some(Value::Object(sections.collect()))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn secrets(written: &str) -> Secrets {
        let folder = tempfile::tempdir().unwrap();

        fs::write(folder.path().join(BESIDE_THE_DATA), written).unwrap();

        let (secrets, unread) = Secrets::of(&Conf::default(), folder.path()).unwrap();

        assert!(unread.is_none());

        Secrets {
            data: "/home/pi/printer_data".to_owned(),
            ..secrets
        }
    }

    #[test]
    fn a_secret_is_put_where_it_is_named_from_either_kind_of_file() {
        for written in [
            r#"{"plug": {"password": "hunter2 #1", "pin": 7}}"#,
            "[plug]\npassword: hunter2 #1\npin = 7\n",
        ] {
            let secrets = secrets(written);

            assert_eq!(
                secrets.put_into("a {secrets.plug.password} b { secrets.plug.pin }"),
                Ok("a hunter2 #1 b 7".to_owned())
            );
            assert_eq!(
                secrets.put_into("{data_path}/x"),
                Ok("/home/pi/printer_data/x".to_owned())
            );
            assert_eq!(
                secrets.put_into("{secrets.plug.user}"),
                Err(Unrendered::SecretMissing("secrets.plug.user".to_owned()))
            );
        }
    }

    #[test]
    fn what_has_to_be_worked_out_is_not_guessed() {
        let secrets = secrets("{}");

        for text in [
            "{% if x %}a{% endif %}",
            "{secrets.a|upper}",
            "{event_name}",
            "{open",
        ] {
            assert_eq!(secrets.put_into(text), Err(Unrendered::Computed), "{text}");
        }
    }
}
