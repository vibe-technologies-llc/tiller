use crate::{Metadata, moves::Moves, notes::Notes, number};

pub fn read(notes: &Notes, moves: &Moves) -> Metadata {
    Metadata {
        estimated_time: notes
            .duration("Build time")
            .or_else(|| notes.duration("Build Time")),
        nozzle_diameter: notes
            .number("extruderDiameter")
            .or_else(|| notes.number("nozzleDiameter")),
        layer_height: notes.number("layerHeight"),
        first_layer_extr_temp: temperature_by_type(notes, "extruder")
            .or_else(|| temperature_by_name(notes, "Extruder 1")),
        first_layer_bed_temp: temperature_by_type(notes, "platform")
            .or_else(|| temperature_by_name(notes, "Heated Bed")),
        filament_name: notes.owned("printMaterial"),
        filament_type: notes.owned("makerBotModelMaterial"),
        filament_total: notes
            .number("Filament length")
            .or_else(|| notes.number("Material Length")),
        filament_weight_total: notes
            .number("Plastic weight")
            .or_else(|| notes.number("Material Weight")),
        layer_count: moves.layers_counted_from_marks(),
        ..Metadata::default()
    }
}

fn temperature_by_type(notes: &Notes, heater: &str) -> Option<f64> {
    let (_, setpoints) = notes
        .all("temperatureType")
        .iter()
        .zip(notes.all("temperatureSetpoints"))
        .find(|(kind, _)| *kind == heater)?;
    let (_, degrees) = setpoints.split_once('|')?;

    number::leading(degrees)
}

fn temperature_by_name(notes: &Notes, heater: &str) -> Option<f64> {
    let heaters = notes.text("temperatureName")?.split(',');
    let degrees = notes
        .text("temperatureSetpointTemperatures")?
        .split(',')
        .collect::<Vec<_>>();
    let mut counts = notes
        .text("temperatureSetpointCount")
        .unwrap_or_default()
        .split(',')
        .map(|count| number::leading_integer::<u16>(count).unwrap_or(1));

    let first_setpoint: usize = heaters
        .take_while(|name| name.trim() != heater)
        .map(|_| usize::from(counts.next().unwrap_or(1)))
        .sum();

    degrees
        .get(first_setpoint)
        .copied()
        .and_then(number::leading)
}
