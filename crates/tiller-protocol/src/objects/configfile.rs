use serde::{Deserialize, Deserializer, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct HeaterSettings {
    pub min_temp: Option<f64>,
    pub max_temp: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct ExtruderSettings {
    pub min_extrude_temp: Option<f64>,
    pub max_extrude_only_distance: Option<f64>,
    pub filament_diameter: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct MacroSettings {
    pub gcode: String,
    pub description: Option<String>,
    pub rename_existing: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct OutputPinSettings {
    pub pwm: bool,
    pub scale: Option<f64>,
    pub static_value: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct CartographerTouchSettings {
    pub unsafe_max_touch_temperature: Option<f64>,
    pub samples: Option<u32>,
    pub max_samples: Option<u32>,
    pub sample_range: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct LightSettings {
    pub red_pin: Option<String>,
    pub green_pin: Option<String>,
    pub blue_pin: Option<String>,
    pub white_pin: Option<String>,
    #[serde(deserialize_with = "one_or_one_for_each")]
    pub color_order: Vec<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OneOrMany {
    One(String),
    Many(Vec<String>),
}

fn one_or_one_for_each<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<String>, D::Error> {
    Ok(match OneOrMany::deserialize(deserializer)? {
        OneOrMany::One(order) => vec![order],
        OneOrMany::Many(orders) => orders,
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_color_order_reads_as_one_word_and_as_one_for_each_led() {
        let written = [
            (json!({}), vec![]),
            (json!({"color_order": "RGBW"}), vec!["RGBW"]),
            (json!({"color_order": ["GRB", "GRBW"]}), vec!["GRB", "GRBW"]),
        ];

        for (section, orders) in written {
            let settings: LightSettings = serde_json::from_value(section).unwrap();

            assert_eq!(settings.color_order, orders);
        }
    }
}
