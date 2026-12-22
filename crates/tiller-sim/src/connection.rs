use std::collections::BTreeMap;

use serde_json::{Map, Value};
use tiller_protocol::calls::printer::ObjectSelection;

use crate::refusal::Refusal;

pub type Fields = Map<String, Value>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ConnectionId(pub u64);

#[derive(Clone, Debug, Default)]
pub struct Connection {
    pub subscription: Option<Subscription>,
    pub output: Option<Fields>,
    pub remote_methods: BTreeMap<String, Fields>,
}

#[derive(Clone, Debug)]
pub struct Subscription {
    pub query: Query,
    template: Fields,
    known: BTreeMap<String, Fields>,
}

impl Subscription {
    pub fn new(query: Query, template: Fields, known: BTreeMap<String, Fields>) -> Self {
        Self {
            query,
            template,
            known,
        }
    }

    pub fn update(&mut self, now: f64, current: BTreeMap<String, Fields>) -> Option<Value> {
        let status: Fields = current
            .iter()
            .filter_map(|(object, fields)| {
                let changed = changes(self.known.get(object)?, fields);

                (!changed.is_empty()).then(|| (object.clone(), Value::Object(changed)))
            })
            .collect();

        self.known = current;

        (!status.is_empty()).then(|| {
            with_params(
                &self.template,
                Map::from_iter([
                    ("eventtime".to_owned(), now.into()),
                    ("status".to_owned(), Value::Object(status)),
                ]),
            )
        })
    }
}

#[derive(Clone, Debug)]
pub struct Query(ObjectSelection);

impl Query {
    pub fn parse(objects: &Fields) -> Result<Self, Refusal> {
        objects
            .iter()
            .map(|(object, wanted)| Ok((object.clone(), wanted_fields(wanted)?)))
            .collect::<Result<_, _>>()
            .map(Self)
    }

    pub fn answer(&self, object: impl Fn(&str) -> Fields) -> BTreeMap<String, Fields> {
        self.0
            .iter()
            .map(|(name, wanted)| {
                let mut fields = object(name);

                let answer = match wanted {
                    None => fields,

                    Some(wanted) => wanted
                        .iter()
                        .map(|field| {
                            let value = fields.remove(field).unwrap_or_default();

                            (field.clone(), value)
                        })
                        .collect(),
                };

                (name.clone(), answer)
            })
            .collect()
    }

    pub fn selection(&self) -> &ObjectSelection {
        &self.0
    }

    pub fn objects(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(String::as_str)
    }
}

pub fn with_params(template: &Fields, params: Fields) -> Value {
    let mut message = template.clone();

    message.insert("params".to_owned(), Value::Object(params));

    Value::Object(message)
}

fn wanted_fields(wanted: &Value) -> Result<Option<Vec<String>>, Refusal> {
    match wanted {
        Value::Null => Ok(None),

        Value::Array(fields) => fields
            .iter()
            .map(|field| field.as_str().map(str::to_owned))
            .collect::<Option<_>>()
            .map(Some)
            .ok_or(Refusal::InvalidArgument),

        _ => Err(Refusal::InvalidArgument),
    }
}

fn changes(known: &Fields, current: &Fields) -> Fields {
    let changed = current
        .iter()
        .filter(|(field, value)| known.get(*field) != Some(value))
        .map(|(field, value)| (field.clone(), value.clone()));
    let gone = known
        .keys()
        .filter(|field| !current.contains_key(*field))
        .map(|field| (field.clone(), Value::Null));

    changed.chain(gone).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn fields(value: Value) -> Fields {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_field_that_went_away_is_sent_as_null() {
        let known = fields(json!({"speed": 1.0, "rpm": 900, "mode": "auto"}));
        let current = fields(json!({"speed": 1.0, "rpm": 950}));

        assert_eq!(
            changes(&known, &current),
            fields(json!({"rpm": 950, "mode": null}))
        );
    }

    #[test]
    fn a_query_may_only_list_field_names() {
        for objects in [json!({"fan": "speed"}), json!({"fan": [1]})] {
            assert_eq!(
                Query::parse(&fields(objects)).unwrap_err(),
                Refusal::InvalidArgument
            );
        }
    }
}
