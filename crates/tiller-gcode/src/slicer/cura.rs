use crate::{Metadata, notes::Notes, number};

const MILLIMETRES_IN_A_METRE: f64 = 1000.0;

pub fn read(notes: &Notes) -> Metadata {
    let weights = notes
        .text("Filament weight")
        .map(|weights| number::numbers(weights.trim_matches(['[', ']'])))
        .filter(|weights| !weights.is_empty());

    let times = notes.all("TIME").iter();

    Metadata {
        object_height: notes.number("MAXZ"),
        estimated_time: times
            .filter_map(|time| number::leading(time))
            .reduce(f64::max),
        nozzle_diameter: notes.number("Nozzle diameter"),
        layer_height: notes.number("Layer height"),
        first_layer_height: notes.number("MINZ"),
        filament_name: notes.owned("Filament name"),
        filament_type: notes.owned("Filament type"),
        filament_total: filament_total(notes),
        filament_weight_total: weights.as_ref().map(|weights| weights.iter().sum()),
        filament_weights: weights,
        layer_count: notes.integer("LAYER_COUNT"),
        ..Metadata::default()
    }
}

fn filament_total(notes: &Notes) -> Option<f64> {
    let used = notes.text("Filament used")?;
    let is_a_volume = used.contains("mm3");
    let metres = number::numbers(used);

    (!is_a_volume && !metres.is_empty()).then(|| {
        metres
            .iter()
            .map(|used| used * MILLIMETRES_IN_A_METRE)
            .sum()
    })
}
