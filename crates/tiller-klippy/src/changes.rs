use serde_json::{Map, Value};
use tiller_protocol::StatusTree;

pub fn changed(known: &StatusTree, current: &StatusTree) -> StatusTree {
    compare(known, current, |known, current| {
        current
            .iter()
            .filter(|(field, value)| known.get(*field) != Some(value))
            .map(|(field, value)| (field.clone(), value.clone()))
            .collect()
    })
}

pub fn gone(known: &StatusTree, current: &StatusTree) -> StatusTree {
    compare(known, current, |known, current| {
        known
            .iter()
            .filter(|(field, value)| !value.is_null() && !current.contains_key(*field))
            .map(|(field, _)| (field.clone(), Value::Null))
            .collect()
    })
}

fn compare(
    known: &StatusTree,
    current: &StatusTree,
    differences: impl Fn(&Map<String, Value>, &Map<String, Value>) -> Map<String, Value>,
) -> StatusTree {
    let nothing = Map::new();

    current
        .names()
        .filter_map(|object| {
            let known = known.raw(object).and_then(Value::as_object);
            let current = current.raw(object)?.as_object()?;

            let differences = differences(known.unwrap_or(&nothing), current);

            (!differences.is_empty()).then(|| (object.to_owned(), Value::Object(differences)))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn status(value: Value) -> StatusTree {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn what_changed_and_what_went_away_are_told_apart() {
        let known = status(json!({"fan": {"speed": 1.0, "rpm": 900, "mode": "auto"}}));
        let current = status(json!({"fan": {"speed": 1.0, "rpm": 950}, "extruder": {"power": 0}}));

        assert_eq!(
            changed(&known, &current),
            status(json!({"fan": {"rpm": 950}, "extruder": {"power": 0}}))
        );
        assert_eq!(
            gone(&known, &current),
            status(json!({"fan": {"mode": null}}))
        );
    }
}
