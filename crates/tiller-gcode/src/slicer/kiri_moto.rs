use crate::{Metadata, moves::Moves, notes::Notes};

pub fn read(notes: &Notes, moves: &Moves) -> Metadata {
    Metadata {
        estimated_time: notes.number("--- print time"),
        layer_height: notes.number("sliceHeight"),
        first_layer_height: notes.number("firstSliceHeight"),
        first_layer_extr_temp: notes.number("firstLayerNozzleTemp"),
        first_layer_bed_temp: notes.number("firstLayerBedTemp"),
        filament_total: notes.number("--- filament used"),
        layer_count: moves.layers_counted_from_marks(),
        ..Metadata::default()
    }
}
