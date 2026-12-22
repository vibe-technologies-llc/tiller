use super::one_or_json;
use crate::{Metadata, notes::Notes, number};

pub fn read(notes: &Notes) -> Metadata {
    let layer_height = notes.number("layer_height");
    let weights = notes
        .numbers("filament used [g]")
        .or_else(|| notes.numbers("total filament weight [g]"));
    let lengths = notes
        .numbers("filament used [mm]")
        .or_else(|| notes.numbers("total filament length [mm]"));

    Metadata {
        object_height: notes.number("max_z_height"),
        estimated_time: estimated_time(notes),
        nozzle_diameter: notes.number("nozzle_diameter"),
        layer_height,
        first_layer_height: first_layer_height(notes, layer_height),
        first_layer_extr_temp: notes
            .number("first_layer_temperature")
            .or_else(|| notes.number("nozzle_temperature_initial_layer")),
        first_layer_bed_temp: notes
            .number("first_layer_bed_temperature")
            .or_else(|| notes.number(bed_temperature_key(notes))),
        chamber_temp: notes
            .number("chamber_temperature")
            .or_else(|| notes.number("chamber_temperatures")),
        filament_name: notes.texts("filament_settings_id").and_then(one_or_json),
        filament_type: notes.texts("filament_type").and_then(one_or_json),
        filament_colors: notes.texts("filament_colour"),
        extruder_colors: notes.texts("extruder_colour"),
        filament_temps: notes
            .integers("temperature")
            .or_else(|| notes.integers("nozzle_temperature")),
        filament_total: lengths.map(|lengths| lengths.iter().sum()),
        filament_weight_total: notes
            .number("total filament used [g]")
            .or_else(|| Some(weights.as_ref()?.iter().sum())),
        filament_weights: weights,
        filament_change_count: notes
            .integer("total toolchanges")
            .or_else(|| notes.integer("total filament change")),
        printer_vendor: notes.owned("printer_vendor"),
        printer_model: notes.owned("printer_model"),
        printer_variant: notes.owned("printer_variant"),
        profile_version: notes.owned("profile_version"),
        mmu_print: notes.integer("single_extruder_multi_material"),
        referenced_tools: notes.integers("referenced_tools"),
        layer_count: notes
            .integer("total layers count")
            .or_else(|| notes.integer("total layer number")),
        ..Metadata::default()
    }
}

fn estimated_time(notes: &Notes) -> Option<f64> {
    let with_preparation = || {
        let both = notes.text("model printing time")?;
        let (_, total) = both.rsplit_once(':').unwrap_or(("", both));

        number::duration(total)
    };

    notes
        .duration("estimated printing time (normal mode)")
        .or_else(|| notes.duration("estimated printing time"))
        .or_else(with_preparation)
}

fn first_layer_height(notes: &Notes, layer_height: Option<f64>) -> Option<f64> {
    let Some(written) = notes.text("first_layer_height") else {
        return notes.number("initial_layer_print_height");
    };
    let height = number::leading(written)?;

    if !written.ends_with('%') {
        return Some(height);
    }

    Some((height / 100.0 * layer_height? * 1e6).round() / 1e6)
}

fn bed_temperature_key(notes: &Notes) -> &'static str {
    match notes.text("curr_bed_type") {
        Some("Cool Plate") => "cool_plate_temp_initial_layer",
        Some("Engineering Plate") => "eng_plate_temp_initial_layer",
        Some("Supertack Plate") => "supertack_plate_temp_initial_layer",
        Some("Textured Cool Plate") => "textured_cool_plate_temp_initial_layer",
        Some("Textured PEI Plate") => "textured_plate_temp_initial_layer",
        _ => "hot_plate_temp_initial_layer",
    }
}
