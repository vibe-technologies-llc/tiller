use crate::{Metadata, moves::Moves, notes::Notes};

pub fn read(notes: &Notes, moves: &Moves) -> Metadata {
    Metadata {
        estimated_time: notes.number("--- print time"),
        layer_height: notes.number("sliceHeight"),
        first_layer_height: notes.number("firstSliceHeight"),
        first_layer_extr_temp: notes
            .number("firstLayerNozzleTemp")
            .filter(|degrees| *degrees > 0.0)
            .or_else(|| notes.number("outputTemp")),
        first_layer_bed_temp: notes
            .number("firstLayerBedTemp")
            .filter(|degrees| *degrees > 0.0)
            .or_else(|| notes.number("outputBedTemp")),
        filament_total: notes.number("--- filament used"),
        layer_count: moves.layers_counted_from_marks(),
        ..Metadata::default()
    }
}
