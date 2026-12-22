use std::f64::consts::PI;

use crate::{Metadata, moves::Moves, notes::Notes, number};

const CUBIC_MILLIMETRES_BY_DENSITY_IN_A_GRAM: f64 = 1e6;

pub fn read(notes: &Notes, moves: &Moves) -> Metadata {
    let lengths = every_number(notes, "Material Used");

    Metadata {
        object_height: number_at(notes, "Bounding Box", 6),
        estimated_time: notes.number("Print Time"),
        nozzle_diameter: number_at(notes, "Dimension", 4),
        layer_height: moves.marked_layer_height(1),
        first_layer_height: moves.marked_layer_height(0),
        filament_name: notes
            .owned("Filament Name")
            .or(notes.owned("Filament name")),
        filament_type: notes
            .owned("Filament Type")
            .or(notes.owned("Filament type")),
        filament_total: (!lengths.is_empty()).then(|| lengths.iter().sum()),
        filament_weight_total: weight(notes, &lengths),
        layer_count: notes
            .integer("LAYER_COUNT")
            .or_else(|| moves.layers_counted_from_marks()),
        ..Metadata::default()
    }
}

fn every_number(notes: &Notes, key: &str) -> Vec<f64> {
    notes
        .all(key)
        .iter()
        .filter_map(|value| number::leading(value))
        .collect()
}

fn number_at(notes: &Notes, key: &str, position: usize) -> Option<f64> {
    let word = notes.text(key)?.split_whitespace().nth(position - 1)?;

    number::leading(word)
}

fn weight(notes: &Notes, lengths: &[f64]) -> Option<f64> {
    let diameters = every_number(notes, "Filament Diameter");
    let densities = every_number(notes, "Filament Density");

    let is_complete = diameters.len() == lengths.len() && densities.len() == lengths.len();

    (is_complete && !lengths.is_empty()).then(|| {
        lengths
            .iter()
            .zip(diameters.iter().zip(&densities))
            .map(|(length, (diameter, density))| PI / 4.0 * diameter * diameter * length * density)
            .sum::<f64>()
            / CUBIC_MILLIMETRES_BY_DENSITY_IN_A_GRAM
    })
}
