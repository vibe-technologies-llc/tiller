use serde::{Deserialize, Serialize};

use crate::ConfigError;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PurgeStyle {
    #[default]
    Line,
    Blob,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct PurgeSection {
    pub style: PurgeStyle,
    pub length_mm: f64,
    pub flow_mm3_per_s: f64,
    pub height_mm: f64,
    pub margin_mm: f64,
    pub bed_margin_mm: f64,
    pub tip_distance_mm: f64,
    pub retract_mm: f64,
    pub touch_before_mesh: bool,
}

impl Default for PurgeSection {
    fn default() -> Self {
        Self {
            style: PurgeStyle::Line,
            length_mm: 30.0,
            flow_mm3_per_s: 12.0,
            height_mm: 0.8,
            margin_mm: 10.0,
            bed_margin_mm: 5.0,
            tip_distance_mm: 0.0,
            retract_mm: 0.5,
            touch_before_mesh: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PurgeNumber {
    pub key: &'static str,
    pub value: f64,
    pub least: f64,
    pub most: f64,
}

impl PurgeSection {
    pub fn numbers(&self) -> [PurgeNumber; 7] {
        [
            ("length_mm", self.length_mm, 0.1, 1000.0),
            ("flow_mm3_per_s", self.flow_mm3_per_s, 0.1, 200.0),
            ("height_mm", self.height_mm, 0.05, 5.0),
            ("margin_mm", self.margin_mm, 0.0, 1000.0),
            ("bed_margin_mm", self.bed_margin_mm, 0.0, 1000.0),
            ("tip_distance_mm", self.tip_distance_mm, 0.0, 1000.0),
            ("retract_mm", self.retract_mm, 0.0, 10.0),
        ]
        .map(|(key, value, least, most)| PurgeNumber {
            key,
            value,
            least,
            most,
        })
    }

    pub fn set_number(&mut self, key: &str, value: f64) {
        let number = match key {
            "length_mm" => &mut self.length_mm,
            "flow_mm3_per_s" => &mut self.flow_mm3_per_s,
            "height_mm" => &mut self.height_mm,
            "margin_mm" => &mut self.margin_mm,
            "bed_margin_mm" => &mut self.bed_margin_mm,
            "tip_distance_mm" => &mut self.tip_distance_mm,
            "retract_mm" => &mut self.retract_mm,
            _ => return,
        };

        *number = value;
    }

    pub(crate) fn refuse_what_the_macro_refuses(&self) -> Result<(), ConfigError> {
        let refused = self
            .numbers()
            .into_iter()
            .find(|number| !(number.least..=number.most).contains(&number.value));

        match refused {
            None => Ok(()),

            Some(PurgeNumber {
                key,
                value,
                least,
                most,
            }) => Err(ConfigError::PurgeOutOfRange {
                key,
                value,
                least,
                most,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::Config;

    #[test]
    fn a_purge_section_without_the_newer_settings_takes_their_defaults() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");
        let older = "[purge]\nstyle = \"blob\"\nlength_mm = 20.0\nflow_mm3_per_s = 8.0\n\
                     height_mm = 0.6\nmargin_mm = 7.0\ntip_distance_mm = 2.0\n";

        fs::write(&path, older).unwrap();

        assert_eq!(
            Config::load(&path).unwrap().purge,
            PurgeSection {
                style: PurgeStyle::Blob,
                length_mm: 20.0,
                flow_mm3_per_s: 8.0,
                height_mm: 0.6,
                margin_mm: 7.0,
                bed_margin_mm: 5.0,
                tip_distance_mm: 2.0,
                retract_mm: 0.5,
                touch_before_mesh: false,
            }
        );

        fs::write(&path, "[purge]\ntouch_before_mesh = true\n").unwrap();

        assert!(Config::load(&path).unwrap().purge.touch_before_mesh);
    }

    #[test]
    fn every_number_is_set_under_its_key() {
        let unlike_any_default: f64 = 3.25;

        for number in PurgeSection::default().numbers() {
            let mut section = PurgeSection::default();

            section.set_number(number.key, unlike_any_default);

            let changed = section
                .numbers()
                .into_iter()
                .filter(|now| now.value.to_bits() == unlike_any_default.to_bits())
                .map(|now| now.key)
                .collect::<Vec<_>>();

            assert_eq!(changed, [number.key]);
        }
    }

    #[test]
    fn a_number_the_macro_would_refuse_is_refused_with_its_key_and_its_range() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("tiller.toml");
        let load = |written: String| {
            fs::write(&path, format!("[purge]\n{written}\n")).unwrap();

            Config::load(&path).map(|config| config.purge)
        };

        for number in PurgeSection::default().numbers() {
            let PurgeNumber {
                key, least, most, ..
            } = number;

            for fine in [least, most] {
                assert!(load(format!("{key} = {fine:?}")).is_ok(), "{key} = {fine}");
            }

            for wrong in ["-0.01", "1000.1", "nan", "inf", "-inf"] {
                let refusal = load(format!("{key} = {wrong}")).unwrap_err().to_string();

                assert!(
                    refusal.starts_with(&format!("{key} in [purge] ")),
                    "{refusal}"
                );
                assert!(
                    refusal.ends_with(&format!("from {least} to {most}")),
                    "{refusal}"
                );
            }
        }
    }
}
