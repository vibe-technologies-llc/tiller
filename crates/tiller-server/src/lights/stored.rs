use serde::de::DeserializeOwned;
use serde_json::{Map, Value};
use tiller_protocol::lights::LightsSettings;
use tiller_store::Store;

pub fn settings(store: &Store) -> LightsSettings {
    let kept = store
        .lights()
        .inspect_err(|error| tracing::warn!(%error, "the settings of the lights were not read"))
        .ok()
        .flatten();

    let Some(Value::Object(mut kept)) = kept else {
        return LightsSettings::default();
    };

    let usual = LightsSettings::default();
    let strips = match kept.remove("strips") {
        Some(Value::Object(strips)) => strips
            .into_iter()
            .filter_map(|(id, strip)| Some((id, readable(strip)?)))
            .collect(),

        _ => usual.strips,
    };
    let scenes = match kept.remove("scenes") {
        Some(Value::Array(scenes)) => scenes.into_iter().filter_map(readable).collect(),
        _ => usual.scenes,
    };

    LightsSettings {
        strips,
        scenes,
        looks: taken(&mut kept, "looks").unwrap_or(usual.looks),
        goes_out_after_minutes: taken(&mut kept, "goes_out_after_minutes")
            .unwrap_or(usual.goes_out_after_minutes),
    }
}

fn taken<T: DeserializeOwned>(kept: &mut Map<String, Value>, setting: &str) -> Option<T> {
    readable(kept.remove(setting)?)
}

fn readable<T: DeserializeOwned>(kept: Value) -> Option<T> {
    serde_json::from_value(kept)
        .inspect_err(|error| tracing::warn!(%error, "a setting of the lights is left out"))
        .ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    use tiller_store::Bounds;

    use super::*;

    #[test]
    fn what_cannot_be_read_costs_nothing_else() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::open(folder.path(), Bounds::default()).unwrap();

        assert_eq!(settings(&store), LightsSettings::default());

        store
            .keep_lights(&json!({
                "strips": {"wled case": {"is_used": true}, "wled bad": {"is_used": "perhaps"}},
                "looks": {"done": {"shows": "of_a_later_version"}},
                "goes_out_after_minutes": 3,
                "scenes": [{"name": "bad"}, {"name": "evening", "looks": []}]
            }))
            .unwrap();

        let read = settings(&store);

        assert_eq!(read.strips.keys().collect::<Vec<_>>(), ["wled case"]);
        assert_eq!(read.looks, LightsSettings::default().looks);
        assert_eq!(read.goes_out_after_minutes, 3);
        assert_eq!(read.scenes.len(), 1);
    }
}
