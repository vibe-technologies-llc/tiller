use serde_json::Value;

use super::SensorTrouble;
use crate::json_path::at_path;

const MILLIONTHS: f64 = 1_000_000.0;

pub fn in_an_answer(body: &[u8], path: Option<&str>) -> Result<f64, SensorTrouble> {
    let Some(path) = path else {
        return match serde_json::from_slice(body) {
            Ok(answer) => in_a_value(&answer),
            Err(_) => Err(SensorTrouble::NotANumber),
        };
    };

    let answer: Value = serde_json::from_slice(body).map_err(|_| SensorTrouble::NotJson)?;

    in_a_value(at_path(&answer, path).ok_or_else(|| SensorTrouble::NothingAt(path.to_owned()))?)
}

pub fn in_text(text: &str) -> Result<f64, SensorTrouble> {
    text.trim().parse().map_err(|_| SensorTrouble::NotANumber)
}

pub fn scaled(number: f64, scale: f64) -> Result<f64, SensorTrouble> {
    let value = number * scale;
    let rounded = (value * MILLIONTHS).round() / MILLIONTHS;

    [rounded, value]
        .into_iter()
        .find(|value| value.is_finite())
        .ok_or(SensorTrouble::NotANumber)
}

fn in_a_value(value: &Value) -> Result<f64, SensorTrouble> {
    match value {
        Value::Number(number) => number.as_f64().ok_or(SensorTrouble::NotANumber),
        Value::String(text) => in_text(text),
        _ => Err(SensorTrouble::NotANumber),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_is_found_where_the_path_leads() {
        for (body, path, number) in [
            ("21.5\n", None, Some(21.5)),
            ("\"21.5\"", None, Some(21.5)),
            (r#"{"t": 1}"#, None, None),
            (
                r#"{"sensors": [{"t": -3}]}"#,
                Some("sensors.0.t"),
                Some(-3.0),
            ),
            (r#"{"state": " 48.2 "}"#, Some("state"), Some(48.2)),
            (r#"{"state": "unavailable"}"#, Some("state"), None),
            (r#"{"state": null}"#, Some("state"), None),
            (r#"{"state": 1}"#, Some("other"), None),
            ("<html>", Some("state"), None),
            ("", None, None),
        ] {
            assert_eq!(
                in_an_answer(body.as_bytes(), path).ok(),
                number,
                "{body} {path:?}"
            );
        }
    }

    #[test]
    fn a_scaled_number_has_no_tail_and_is_always_a_finite_one() {
        assert!(matches!(scaled(21_437.0, 0.001), Ok(21.437)));
        assert!(matches!(scaled(3.0, 0.1), Ok(0.3)));
        assert!(matches!(scaled(1e306, 1.0), Ok(1e306)));
        assert!(scaled(f64::NAN, 1.0).is_err());
        assert!(scaled(f64::MAX, 10.0).is_err());
        assert!(
            in_text("inf")
                .and_then(|number| scaled(number, 1.0))
                .is_err()
        );
    }
}
