use std::collections::BTreeMap;

use serde_json::{Map, Value};
use tiller_protocol::calls::printer::ObjectSelection;

use crate::{
    refusal::Refusal,
    sight::{Edition, Sight},
};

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
    editions: BTreeMap<String, Edition>,
}

impl Subscription {
    pub fn new(query: Query, template: Fields, known: BTreeMap<String, Fields>) -> Self {
        Self {
            query,
            template,
            known,
            editions: BTreeMap::new(),
        }
    }

    pub fn update(&mut self, now: f64, sight: &mut Sight) -> Option<Value> {
        let mut status = Map::new();

        for (name, wanted) in &self.query.0 {
            let edition = sight.edition(name);

            if edition.is_some() && self.editions.get(name) == edition.as_ref() {
                continue;
            }

            if let Some(known) = self.known.get_mut(name) {
                let changed = take_changes(known, sight.fields(name), wanted.as_deref());

                if !changed.is_empty() {
                    status.insert(name.clone(), Value::Object(changed));
                }
            }

            if let Some(edition) = edition {
                self.editions.insert(name.clone(), edition);
            }
        }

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

fn take_changes(known: &mut Fields, current: &Fields, wanted: Option<&[String]>) -> Fields {
    let Some(wanted) = wanted else {
        let changed = changes(known, current);

        if !changed.is_empty() {
            known.clone_from(current);
        }

        return changed;
    };

    let mut changed = Map::new();

    for field in wanted {
        let value = current.get(field).unwrap_or(&Value::Null);

        if known.get(field) != Some(value) {
            known.insert(field.clone(), value.clone());
            changed.insert(field.clone(), value.clone());
        }
    }

    changed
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
        let mut known = fields(json!({"speed": 1.0, "rpm": 900, "mode": "auto"}));
        let current = fields(json!({"speed": 1.0, "rpm": 950}));

        assert_eq!(
            take_changes(&mut known, &current, None),
            fields(json!({"rpm": 950, "mode": null}))
        );
        assert_eq!(take_changes(&mut known, &current, None), Fields::new());
    }

    #[test]
    fn only_the_fields_asked_for_are_sent_and_each_change_once() {
        let mut known = fields(json!({"speed": 1.0, "mode": null}));
        let current = fields(json!({"speed": 0.5, "rpm": 950}));
        let wanted = ["speed".to_owned(), "mode".to_owned()];

        assert_eq!(
            take_changes(&mut known, &current, Some(&wanted)),
            fields(json!({"speed": 0.5}))
        );
        assert_eq!(
            take_changes(&mut known, &current, Some(&wanted)),
            Fields::new()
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
