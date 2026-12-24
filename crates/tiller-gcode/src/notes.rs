use std::{borrow::Cow, collections::BTreeMap};

use crate::number;

const SEPARATORS: [char; 3] = ['=', ':', ','];
const CURA_SETTINGS: &str = "SETTING_3 ";
const MOST_VALUES: usize = 100;
const LONGEST_CURA_SETTING: usize = 40;

const KEYS: [&str; 101] = [
    "--- filament used",
    "--- print time",
    "Bounding Box",
    "Build Time",
    "Build time",
    "Dimension",
    "Filament Density",
    "Filament Diameter",
    "Filament Name",
    "Filament Type",
    "Filament length",
    "Filament name",
    "Filament type",
    "Filament used",
    "Filament weight",
    "LAYER_COUNT",
    "Layer height",
    "MAXZ",
    "MINZ",
    "Material Length",
    "Material Used",
    "Material Weight",
    "Nozzle diameter",
    "Plastic weight",
    "Print Time",
    "TIME",
    "bed_temp_degree_c",
    "brim_type",
    "brim_width",
    "chamber_temp_degree_c",
    "chamber_temperature",
    "chamber_temperatures",
    "complete_objects",
    "cool_plate_temp_initial_layer",
    "curr_bed_type",
    "eng_plate_temp_initial_layer",
    "estimated printing time",
    "estimated printing time (normal mode)",
    "estimated_print_time_s",
    "extruderDiameter",
    "extruder_colour",
    "extruder_temp_degree_c_0",
    "filament used [g]",
    "filament used [mm]",
    "filament_colour",
    "filament_name",
    "filament_settings_id",
    "filament_type",
    "filament_used_g",
    "filament_used_mm",
    "firstLayerBedTemp",
    "firstLayerNozzleTemp",
    "firstSliceHeight",
    "first_layer_bed_temperature",
    "first_layer_height",
    "first_layer_temperature",
    "hot_plate_temp_initial_layer",
    "initial_layer_print_height",
    "layerHeight",
    "layer_count",
    "layer_height",
    "makerBotModelMaterial",
    "max_z_height",
    "model printing time",
    "nozzleDiameter",
    "nozzle_diameter",
    "nozzle_diameter_mm_0",
    "nozzle_temperature",
    "nozzle_temperature_initial_layer",
    "outputBedTemp",
    "outputTemp",
    "printMaterial",
    "print_height_mm",
    "print_sequence",
    "printer_model",
    "printer_variant",
    "printer_vendor",
    "profile_version",
    "referenced_tools",
    "single_extruder_multi_material",
    "skirtOffset",
    "skirt_loops",
    "sliceHeight",
    "supertack_plate_temp_initial_layer",
    "temperature",
    "temperatureName",
    "temperatureSetpointCount",
    "temperatureSetpointTemperatures",
    "temperatureSetpoints",
    "temperatureType",
    "textured_cool_plate_temp_initial_layer",
    "textured_plate_temp_initial_layer",
    "total filament change",
    "total filament length [mm]",
    "total filament used [g]",
    "total filament weight [g]",
    "total layer number",
    "total layers count",
    "total toolchanges",
    "z_layer_height_first_layer_mm",
    "z_layer_height_mm",
];

#[derive(Debug, Default)]
pub struct Notes {
    values: BTreeMap<&'static str, Vec<String>>,
    cura: CuraSettings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CuraAdhesion {
    Brim,
    Other,
}

#[derive(Debug, Default)]
struct CuraSettings {
    end_of_the_last: String,
    adhesion: Option<CuraAdhesion>,
    prints_one_at_a_time: bool,
}

impl CuraSettings {
    fn read(&mut self, chunk: &str) {
        let text = format!("{}{chunk}", self.end_of_the_last);

        if text.contains("adhesion_type = brim") {
            self.adhesion = Some(CuraAdhesion::Brim);
        } else if text.contains("adhesion_type = skirt")
            || text.contains("adhesion_type = none")
            || text.contains("adhesion_type = raft")
        {
            self.adhesion = Some(CuraAdhesion::Other);
        }

        self.prints_one_at_a_time |= text.contains("print_sequence = one_at_a_time");

        let characters_before = text.chars().count().saturating_sub(LONGEST_CURA_SETTING);

        self.end_of_the_last = text.chars().skip(characters_before).collect();
    }
}

impl Notes {
    pub fn read(&mut self, comment: &str) {
        if let Some(chunk) = comment.strip_prefix(CURA_SETTINGS) {
            self.cura.read(chunk);
            return;
        }

        let Some((key, value)) = comment.split_once(SEPARATORS) else {
            return;
        };
        let key = without_index(key);

        if let Ok(index) = KEYS.binary_search(&key.as_ref()) {
            let values = self.values.entry(KEYS[index]).or_default();

            if values.len() < MOST_VALUES {
                values.push(value.trim().to_owned());
            }
        }
    }

    pub fn all(&self, key: &str) -> &[String] {
        debug_assert!(KEYS.contains(&key), "{key} is not among the keys");

        self.values.get(key).map_or(&[], Vec::as_slice)
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        self.all(key)
            .first()
            .map(|value| number::unquoted(value))
            .filter(|value| !value.is_empty())
    }

    pub fn owned(&self, key: &str) -> Option<String> {
        self.text(key).map(str::to_owned)
    }

    pub fn number(&self, key: &str) -> Option<f64> {
        self.text(key).and_then(number::leading)
    }

    pub fn integer(&self, key: &str) -> Option<u32> {
        self.text(key).and_then(number::leading_integer)
    }

    pub fn numbers(&self, key: &str) -> Option<Vec<f64>> {
        self.text(key)
            .map(number::numbers)
            .filter(|numbers| !numbers.is_empty())
    }

    pub fn texts(&self, key: &str) -> Option<Vec<String>> {
        self.all(key)
            .first()
            .map(|value| number::texts(value))
            .filter(|texts| !texts.is_empty())
    }

    pub fn integers(&self, key: &str) -> Option<Vec<u32>> {
        self.texts(key)?
            .iter()
            .map(|text| text.parse().ok())
            .collect()
    }

    pub fn duration(&self, key: &str) -> Option<f64> {
        self.text(key).and_then(number::duration)
    }

    pub fn prints_one_object_at_a_time(&self) -> bool {
        self.integer("complete_objects") == Some(1)
            || self.text("print_sequence") == Some("by object")
            || self.cura.prints_one_at_a_time
    }

    pub fn is_a_brim_written_as_a_skirt(&self) -> bool {
        let has_width = self.number("brim_width").is_some_and(|width| width > 0.0);
        let is_wanted = self.text("brim_type") != Some("no_brim");
        let has_a_name_of_its_own =
            self.text("skirt_loops").is_some() || self.text("brim_type") == Some("auto_brim");
        let skirt_touches_the_part = self.number("skirtOffset") == Some(0.0);

        (has_width && is_wanted && !has_a_name_of_its_own)
            || skirt_touches_the_part
            || self.cura.adhesion == Some(CuraAdhesion::Brim)
    }

    pub fn cura_adhesion_is_chosen(&self) -> bool {
        self.cura.adhesion.is_some()
    }
}

fn without_index(key: &str) -> Cow<'_, str> {
    let Some((before, after)) = key.split_once('#') else {
        return Cow::Borrowed(key.trim());
    };

    let after = after.trim_start_matches(|character: char| character.is_ascii_digit());

    Cow::Owned(format!("{}{after}", before.trim()).trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(comments: &[&str]) -> Notes {
        let mut notes = Notes::default();

        for comment in comments {
            notes.read(comment);
        }

        notes
    }

    #[test]
    fn keys_are_sorted_so_they_can_be_searched() {
        assert!(KEYS.is_sorted());
    }

    #[test]
    fn every_slicers_way_of_writing_a_value_is_read() {
        let notes = read(&[
            "first_layer_height = 0.25",
            "Layer height: 0.2",
            "layerHeight,0.3",
            "z_layer_height_mm :    0.4",
            "Material#1 Used: 100.5",
            "Material#2 Used: 200",
            "first_layer_height = 9",
            "unknown = 1",
        ]);

        assert_eq!(notes.number("first_layer_height"), Some(0.25));
        assert_eq!(notes.number("Layer height"), Some(0.2));
        assert_eq!(notes.number("layerHeight"), Some(0.3));
        assert_eq!(notes.number("z_layer_height_mm"), Some(0.4));
        assert_eq!(notes.all("Material Used"), ["100.5", "200"]);
    }

    #[test]
    fn a_cura_setting_broken_over_two_lines_is_found() {
        let notes = read(&[
            "SETTING_3 {\"global_quality\": \"[values]\\\\nadhesion_ty",
            "SETTING_3 pe = brim\\\\nprint_sequence = one_at_a",
            "SETTING_3 _time\"}",
        ]);

        assert!(notes.is_a_brim_written_as_a_skirt());
        assert!(notes.prints_one_object_at_a_time());
    }
}
