use crate::{Metadata, notes::Notes};

pub fn read(notes: &Notes) -> Metadata {
    Metadata {
        object_height: notes.number("print_height_mm"),
        estimated_time: notes.number("estimated_print_time_s"),
        nozzle_diameter: notes.number("nozzle_diameter_mm_0"),
        layer_height: notes.number("z_layer_height_mm"),
        first_layer_height: notes.number("z_layer_height_first_layer_mm"),
        first_layer_extr_temp: notes.number("extruder_temp_degree_c_0"),
        first_layer_bed_temp: notes.number("bed_temp_degree_c"),
        chamber_temp: notes.number("chamber_temp_degree_c"),
        filament_name: notes.owned("filament_name"),
        filament_type: notes.owned("filament_type"),
        filament_total: notes.number("filament_used_mm"),
        filament_weight_total: notes.number("filament_used_g"),
        layer_count: notes.integer("layer_count"),
        ..Metadata::default()
    }
}
