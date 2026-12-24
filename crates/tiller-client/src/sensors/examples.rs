use super::{SensorRow, SensorTrace};

impl SensorRow {
    pub fn examples() -> Vec<Self> {
        let trace = SensorTrace {
            strokes: vec![vec![
                [0.0, 20.0],
                [90.0, 16.0],
                [150.0, 6.0],
                [220.0, 4.0],
                [300.0, 9.0],
            ]],
            range: "38.0 % to 46.5 %".to_owned(),
            words: "Enclosure · humidity: 44.5 %, lowest 38.0 %, highest 46.5 %".to_owned(),
        };
        let row = |key: &str, name: &str, value: &str| Self {
            key: key.to_owned(),
            name: name.to_owned(),
            value: value.to_owned(),
            room: value.chars().count(),
            line: None,
            is_silent: false,
            is_old: false,
            trace: None,
        };

        vec![
            Self {
                trace: Some(trace.clone()),
                ..row("humidity", "Enclosure · humidity", "44.5 %")
            },
            Self {
                line: Some(2),
                ..row("temperature", "Enclosure · temperature", "31.5 °C")
            },
            Self {
                is_silent: true,
                ..row(
                    "plug",
                    "Smart plug in the workshop with a very long name",
                    "no value",
                )
            },
            Self {
                is_old: true,
                trace: Some(trace),
                ..row("meter", "Meter", "120.125 kWh")
            },
        ]
    }
}
