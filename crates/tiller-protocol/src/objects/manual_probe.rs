use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct ManualProbe {
    pub is_active: bool,
    pub z_position: Option<f64>,
    pub z_position_lower: Option<f64>,
    pub z_position_upper: Option<f64>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn reads_inactive_manual_probe_status() {
        let value = json!({
            "is_active": false,
            "z_position": null,
            "z_position_lower": null,
            "z_position_upper": null
        });

        let probe: ManualProbe = serde_json::from_value(value).unwrap();

        assert_eq!(probe, ManualProbe::default());
    }

    #[test]
    fn reads_active_manual_probe_with_bounds() {
        let value = json!({
            "is_active": true,
            "z_position": 0.125,
            "z_position_lower": 0.05,
            "z_position_upper": 0.2
        });

        let probe: ManualProbe = serde_json::from_value(value).unwrap();

        assert!(probe.is_active);
        assert_eq!(probe.z_position, Some(0.125));
        assert_eq!(probe.z_position_lower, Some(0.05));
        assert_eq!(probe.z_position_upper, Some(0.2));
    }
}
