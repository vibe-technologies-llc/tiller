use serde_json::Value;
use tiller_gcode::{Bounds, GcodeSummary, Metadata};

const MOST_THUMBNAILS: usize = 16;

pub fn assert_a_summary_is_sane(summary: &GcodeSummary, length: usize) {
    let GcodeSummary {
        metadata,
        objects,
        thumbnails,
    } = summary;

    let written = serde_json::to_value(metadata).unwrap();

    assert!(!has_a_null(&written), "{written}");
    assert_eq!(
        serde_json::from_value::<Metadata>(written).unwrap(),
        *metadata
    );

    let points = objects
        .iter()
        .flat_map(|object| object.polygon.iter().chain(&object.center));

    assert!(points.flatten().all(|value| value.is_finite()));

    let bounds = [
        metadata.first_layer_bounds,
        metadata.first_layer_bounds_without_tower,
    ];

    for Bounds { minimum, maximum } in bounds.into_iter().flatten() {
        assert!(minimum[0] <= maximum[0] && minimum[1] <= maximum[1]);
    }

    let places = [metadata.gcode_start_byte, metadata.gcode_end_byte];

    assert!(
        places
            .into_iter()
            .flatten()
            .all(|place| place <= length as u64)
    );
    assert!(places.is_sorted());

    assert!(thumbnails.len() <= MOST_THUMBNAILS);
}

fn has_a_null(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::Array(values) => values.iter().any(has_a_null),
        Value::Object(fields) => fields.values().any(has_a_null),
        _ => false,
    }
}
