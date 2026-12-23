use serde::{Deserialize, Serialize};

use crate::Bounds;

const LONGEST_TEXT: usize = 10 * 1024;
const LONGEST_LIST: usize = 100;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct ParsingError {
    pub field: String,
    pub message: String,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct Metadata {
    pub file_processors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slicer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slicer_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gcode_start_byte: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gcode_end_byte: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub object_height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estimated_time: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nozzle_diameter: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer_height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_extr_temp: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_bed_temp: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chamber_temp: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_colors: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extruder_colors: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_temps: Option<Vec<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_type: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_total: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_change_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_weight_total: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filament_weights: Option<Vec<f64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub printer_vendor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub printer_model: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub printer_variant: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub profile_version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mmu_print: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub referenced_tools: Option<Vec<u32>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer_count: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_bounds: Option<Bounds>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub first_layer_bounds_without_tower: Option<Bounds>,
    pub parsing_errors: Vec<ParsingError>,
}

impl Metadata {
    pub(crate) fn drop_what_is_too_long(&mut self) {
        let texts = [
            ("slicer", &mut self.slicer),
            ("slicer_version", &mut self.slicer_version),
            ("filament_name", &mut self.filament_name),
            ("filament_type", &mut self.filament_type),
            ("printer_vendor", &mut self.printer_vendor),
            ("printer_model", &mut self.printer_model),
            ("printer_variant", &mut self.printer_variant),
            ("profile_version", &mut self.profile_version),
        ];

        for (field, text) in texts {
            if let Some(text) = text.take_if(|text| text.len() > LONGEST_TEXT) {
                self.parsing_errors.push(ParsingError {
                    field: field.into(),
                    message: format!("{} bytes of text, over {LONGEST_TEXT}", text.len()),
                });
            }
        }

        let errors = [
            drop_long_list("filament_colors", &mut self.filament_colors),
            drop_long_list("extruder_colors", &mut self.extruder_colors),
            drop_long_list("filament_temps", &mut self.filament_temps),
            drop_long_list("filament_weights", &mut self.filament_weights),
            drop_long_list("referenced_tools", &mut self.referenced_tools),
        ];

        self.parsing_errors.extend(errors.into_iter().flatten());
    }
}

fn drop_long_list<T>(field: &str, list: &mut Option<Vec<T>>) -> Option<ParsingError> {
    let list = list.take_if(|list| list.len() > LONGEST_LIST)?;

    Some(ParsingError {
        field: field.into(),
        message: format!("{} elements, over {LONGEST_LIST}", list.len()),
    })
}
