use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use serde_json::{Map, Value};
use tiller_protocol::{
    KlippyState, StatusTree,
    calls::printer::ObjectSelection,
    objects::{CONFIGFILE, WEBHOOKS},
};

const SAFE_BEFORE_READY: [&str; 3] = [WEBHOOKS, CONFIGFILE, "gcode"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    BeforeReady,
    Everything,
}

impl Reach {
    pub fn on_connecting(state: KlippyState) -> Self {
        match state {
            KlippyState::Ready | KlippyState::Shutdown => Self::Everything,
            _ => Self::BeforeReady,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Selection(BTreeMap<String, Option<BTreeSet<String>>>);

impl Selection {
    pub fn everything_about(object: &str) -> Self {
        Self(BTreeMap::from([(object.to_owned(), None)]))
    }

    pub fn add(&mut self, other: &Self) {
        for (object, more) in &other.0 {
            let fields = self
                .0
                .entry(object.clone())
                .or_insert_with(|| Some(BTreeSet::new()));

            match (fields.as_mut(), more) {
                (Some(fields), Some(more)) => fields.extend(more.iter().cloned()),
                _ => *fields = None,
            }
        }
    }

    pub fn covers(&self, other: &Self) -> bool {
        other
            .0
            .iter()
            .all(|(object, wanted)| match (self.0.get(object), wanted) {
                (None, _) | (Some(Some(_)), None) => false,
                (Some(None), _) => true,
                (Some(Some(fields)), Some(wanted)) => wanted.is_subset(fields),
            })
    }

    pub fn within(&self, reach: Reach) -> Self {
        let mut within = self.clone();

        if reach == Reach::BeforeReady {
            within
                .0
                .retain(|object, _| SAFE_BEFORE_READY.contains(&object.as_str()));
        }

        within
    }

    pub fn answer_from(&self, status: &StatusTree) -> StatusTree {
        self.look_up(status, |fields, wanted| {
            wanted
                .iter()
                .map(|field| {
                    let value = fields.get(field).cloned().unwrap_or_default();

                    (field.clone(), value)
                })
                .collect()
        })
        .collect()
    }

    pub fn pick_from(&self, changes: &StatusTree) -> StatusTree {
        self.look_up(changes, |fields, wanted| {
            fields
                .iter()
                .filter(|(field, _)| wanted.contains(*field))
                .map(|(field, value)| (field.clone(), value.clone()))
                .collect()
        })
        .filter(|(_, fields)| fields.as_object().is_none_or(|fields| !fields.is_empty()))
        .collect()
    }

    fn look_up(
        &self,
        status: &StatusTree,
        choose: impl Fn(&Map<String, Value>, &BTreeSet<String>) -> Map<String, Value>,
    ) -> impl Iterator<Item = (String, Value)> {
        self.0.iter().filter_map(move |(object, wanted)| {
            let known = status.raw(object)?;

            let chosen = match (known, wanted) {
                (Value::Object(fields), Some(wanted)) => Value::Object(choose(fields, wanted)),
                _ => known.clone(),
            };

            Some((object.clone(), chosen))
        })
    }
}

impl From<ObjectSelection> for Selection {
    fn from(objects: ObjectSelection) -> Self {
        Self(
            objects
                .into_iter()
                .map(|(object, fields)| (object, fields.map(BTreeSet::from_iter)))
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn selection(value: Value) -> Selection {
        Selection::from(serde_json::from_value::<ObjectSelection>(value).unwrap())
    }

    fn status(value: Value) -> StatusTree {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_union_covers_both_and_asking_for_everything_wins() {
        let one = selection(json!({"fan": ["speed"], "extruder": ["target"]}));
        let other = selection(json!({"fan": ["rpm"], "extruder": null, "toolhead": []}));

        let mut union = one.clone();

        union.add(&other);

        assert_eq!(
            union,
            selection(json!({"fan": ["rpm", "speed"], "extruder": null, "toolhead": []}))
        );
        assert!(union.covers(&one));
        assert!(union.covers(&other));
        assert!(!one.covers(&other));
        assert!(!one.covers(&selection(json!({"fan": null}))));
    }

    #[test]
    fn an_answer_names_what_klipper_does_not_have_and_changes_do_not() {
        let wanted = selection(json!({"fan": ["speed", "wobble"], "extruder": null}));
        let known = status(json!({"fan": {"speed": 1.0, "rpm": 900}, "toolhead": {"x": 1}}));

        assert_eq!(
            wanted.answer_from(&known),
            status(json!({"fan": {"speed": 1.0, "wobble": null}}))
        );
        assert_eq!(
            wanted.pick_from(&known),
            status(json!({"fan": {"speed": 1.0}}))
        );
        assert!(
            wanted
                .pick_from(&status(json!({"fan": {"rpm": 950}})))
                .is_empty()
        );
    }

    #[test]
    fn before_klipper_is_ready_only_what_exists_from_the_start_is_asked_for() {
        let wanted = selection(json!({"webhooks": null, "extruder": null}));

        assert_eq!(
            wanted.within(Reach::BeforeReady),
            selection(json!({"webhooks": null}))
        );
        assert_eq!(wanted.within(Reach::Everything), wanted);
    }
}
