use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Cartographer {
    #[serde(deserialize_with = "null_as_default")]
    pub scan: CartographerMode,
    #[serde(deserialize_with = "null_as_default")]
    pub touch: CartographerMode,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct CartographerMode {
    #[serde(deserialize_with = "null_as_default")]
    pub current_model: String,
    #[serde(deserialize_with = "null_as_default")]
    pub models: String,
    pub last_z_result: Option<f64>,
}

impl CartographerMode {
    pub fn current_model(&self) -> Option<&str> {
        let name = self.current_model.trim();

        (!name.is_empty() && !name.eq_ignore_ascii_case("none")).then_some(name)
    }

    pub fn has_model(&self) -> bool {
        self.current_model().is_some()
    }

    pub fn models(&self) -> Vec<&str> {
        self.models
            .split(',')
            .map(str::trim)
            .filter(|name| !name.is_empty())
            .collect()
    }
}

fn null_as_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_empty_and_missing_parts_as_uncalibrated() {
        for value in [
            json!({}),
            json!({"scan": null, "touch": null}),
            json!({"scan": {"current_model": null, "models": null}}),
            json!({
                "scan": {"current_model": "none", "models": "", "last_z_result": null},
                "touch": {"current_model": "none", "models": "", "last_z_result": null},
                "mcu": {"last_sample": null, "constants": null}
            }),
        ] {
            let cartographer: Cartographer = serde_json::from_value(value).unwrap();

            assert!(!cartographer.scan.has_model());
            assert_eq!(cartographer.scan.current_model(), None);
            assert_eq!(cartographer.scan.models(), [] as [&str; 0]);
            assert!(!cartographer.touch.has_model());
            assert_eq!(cartographer.touch.current_model(), None);
            assert_eq!(cartographer.touch.models(), [] as [&str; 0]);
        }
    }

    #[test]
    fn reads_loaded_models_and_model_lists() {
        let value = json!({
            "scan": {
                "current_model": "default",
                "models": "default, warm, smooth",
                "last_z_result": 1.234_567
            },
            "touch": {
                "current_model": "textured",
                "models": "default, textured",
                "last_z_result": null
            },
            "mcu": {"last_sample": {"frequency": 12345.0}}
        });

        let cartographer: Cartographer = serde_json::from_value(value).unwrap();

        assert!(cartographer.scan.has_model());
        assert_eq!(cartographer.scan.current_model(), Some("default"));
        assert_eq!(cartographer.scan.models(), ["default", "warm", "smooth"]);
        assert_eq!(cartographer.scan.last_z_result, Some(1.234_567));
        assert!(cartographer.touch.has_model());
        assert_eq!(cartographer.touch.current_model(), Some("textured"));
        assert_eq!(cartographer.touch.models(), ["default", "textured"]);
        assert_eq!(cartographer.touch.last_z_result, None);
    }
}
