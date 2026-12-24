use std::{
    fs::{self, File},
    io::Cursor,
    path::Path,
};

use serde_json::{Value, json};
use tiller_gcode::{GcodeSummary, ImageFormat, ObjectLabels, PrintObject, read_metadata};

fn read(name: &str) -> GcodeSummary {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join(name);

    read_metadata(File::open(path).unwrap()).unwrap()
}

fn assert_metadata(summary: &GcodeSummary, expected: &Value) {
    let metadata = serde_json::to_value(&summary.metadata).unwrap();

    assert_eq!(&metadata, expected);
}

fn images(summary: &GcodeSummary) -> Vec<(ImageFormat, u32, u32)> {
    summary
        .thumbnails
        .iter()
        .map(|thumbnail| (thumbnail.format, thumbnail.width, thumbnail.height))
        .collect()
}

#[test]
fn prusa_slicer_with_two_filaments_and_a_percentage_first_layer() {
    let summary = read("prusa-slicer.gcode");

    assert_metadata(
        &summary,
        &json!({
            "file_processors": [],
            "slicer": "PrusaSlicer",
            "slicer_version": "2.7.1+linux-x64-GTK3",
            "gcode_start_byte": 973,
            "gcode_end_byte": 2358,
            "object_height": 0.45,
            "estimated_time": 5947.0,
            "nozzle_diameter": 0.4,
            "layer_height": 0.2,
            "first_layer_height": 0.25,
            "first_layer_extr_temp": 215.0,
            "first_layer_bed_temp": 60.0,
            "chamber_temp": 0.0,
            "filament_name": r#"["Generic PLA; matte","Generic PETG"]"#,
            "filament_type": r#"["PLA","PETG"]"#,
            "filament_colors": ["#FF8000", "#1A1A1A"],
            "extruder_colors": ["#FF8000", "#0080FF"],
            "filament_temps": [210, 240],
            "filament_total": 9400.0,
            "filament_weight_total": 28.04,
            "filament_weights": [27.32, 0.72],
            "filament_change_count": 3,
            "printer_model": "MK3SMMU2S",
            "printer_variant": "0.4",
            "mmu_print": 1,
            "first_layer_bounds": { "minimum": [100.5, 95.5], "maximum": [114.5, 104.5] },
            "parsing_errors": [],
        }),
    );

    assert_eq!(
        images(&summary),
        [(ImageFormat::Png, 16, 16), (ImageFormat::Png, 220, 124)]
    );
}

#[test]
fn super_slicer_whose_skirt_is_a_brim() {
    let summary = read("super-slicer.gcode");

    assert_metadata(
        &summary,
        &json!({
            "file_processors": ["klipper_estimator"],
            "slicer": "SuperSlicer",
            "slicer_version": "2.5.59",
            "gcode_start_byte": 1117,
            "gcode_end_byte": 1660,
            "object_height": 0.5,
            "estimated_time": 845.0,
            "nozzle_diameter": 0.4,
            "layer_height": 0.2,
            "first_layer_height": 0.3,
            "first_layer_extr_temp": 245.0,
            "first_layer_bed_temp": 105.0,
            "chamber_temp": 45.0,
            "filament_name": "Voron ABS",
            "filament_type": "ABS",
            "filament_colors": ["#2F4F4F"],
            "filament_temps": [240],
            "filament_total": 1520.25,
            "filament_weight_total": 3.8,
            "filament_weights": [3.8],
            "printer_vendor": "Voron",
            "printer_model": "V0",
            "printer_variant": "0.4",
            "profile_version": "1.0.2",
            "first_layer_bounds": { "minimum": [20.0, 20.0], "maximum": [70.0, 60.0] },
            "parsing_errors": [],
        }),
    );

    assert_eq!(images(&summary), [(ImageFormat::Jpeg, 32, 32)]);
}

#[test]
fn orca_slicer_with_labelled_objects() {
    let summary = read("orca-slicer.gcode");

    assert_metadata(
        &summary,
        &json!({
            "file_processors": [],
            "slicer": "OrcaSlicer",
            "slicer_version": "2.5.2",
            "gcode_start_byte": 732,
            "gcode_end_byte": 1316,
            "object_height": 2.0,
            "estimated_time": 151.0,
            "nozzle_diameter": 0.4,
            "layer_height": 0.2,
            "first_layer_height": 0.2,
            "first_layer_extr_temp": 220.0,
            "first_layer_bed_temp": 35.0,
            "chamber_temp": 0.0,
            "filament_name": "Generic PLA @System",
            "filament_type": "PLA",
            "filament_colors": ["#F2754E"],
            "extruder_colors": ["#F2754E"],
            "filament_temps": [220],
            "filament_total": 163.09,
            "filament_weight_total": 0.49,
            "filament_weights": [0.49],
            "printer_model": "Voron 2.4 250",
            "printer_variant": "0.4",
            "mmu_print": 1,
            "layer_count": 10,
            "first_layer_bounds": { "minimum": [115.0, 120.0], "maximum": [146.0, 130.0] },
            "parsing_errors": [],
        }),
    );

    assert_eq!(images(&summary), [(ImageFormat::Png, 48, 48)]);
    assert_eq!(
        summary.objects,
        [
            PrintObject {
                name: "cube.stl_id_0_copy_0".into(),
                center: Some([125.0, 125.0]),
                polygon: vec![
                    [115.0, 120.0],
                    [135.0, 120.0],
                    [135.0, 130.0],
                    [115.0, 130.0],
                    [115.0, 120.0],
                ],
            },
            PrintObject {
                name: "pin.stl_id_1_copy_0".into(),
                center: Some([145.5, 125.0]),
                polygon: vec![
                    [145.0, 124.5],
                    [146.0, 124.5],
                    [146.0, 125.5],
                    [145.0, 125.5],
                    [145.0, 124.5],
                ],
            },
        ]
    );
}

#[test]
fn bambu_studio_with_its_settings_first() {
    assert_metadata(
        &read("bambu-studio.gcode"),
        &json!({
            "file_processors": [],
            "slicer": "BambuStudio",
            "slicer_version": "01.09.05.51",
            "gcode_start_byte": 1066,
            "gcode_end_byte": 1766,
            "object_height": 10.0,
            "estimated_time": 1880.0,
            "nozzle_diameter": 0.4,
            "layer_height": 0.2,
            "first_layer_height": 0.2,
            "first_layer_extr_temp": 225.0,
            "first_layer_bed_temp": 65.0,
            "chamber_temp": 0.0,
            "filament_name": r#"["Bambu PLA Basic @BBL X1C","Bambu PLA Matte @BBL X1C"]"#,
            "filament_type": r#"["PLA","PLA"]"#,
            "filament_colors": ["#00AE42", "#FFFFFF"],
            "filament_temps": [220, 220],
            "filament_total": 3308.0,
            "filament_weight_total": 10.0,
            "filament_weights": [9.72, 0.28],
            "printer_model": "Bambu Lab X1 Carbon",
            "printer_variant": "0.4",
            "mmu_print": 1,
            "layer_count": 50,
            "first_layer_bounds": { "minimum": [120.5, 120.5], "maximum": [135.5, 135.5] },
            "parsing_errors": [],
        }),
    );
}

#[test]
fn cura_without_its_skirt_and_its_purge_lines() {
    let summary = read("cura.gcode");

    assert_metadata(
        &summary,
        &json!({
            "file_processors": [],
            "slicer": "Cura",
            "slicer_version": "5.6.0",
            "gcode_start_byte": 425,
            "gcode_end_byte": 1305,
            "object_height": 18.6,
            "estimated_time": 3661.0,
            "nozzle_diameter": 0.4,
            "layer_height": 0.2,
            "first_layer_height": 0.2,
            "first_layer_extr_temp": 205.0,
            "first_layer_bed_temp": 60.0,
            "filament_name": "Generic PLA",
            "filament_type": "PLA",
            "filament_total": 1770.34,
            "filament_weight_total": 5.28,
            "filament_weights": [4.53, 0.75],
            "layer_count": 93,
            "first_layer_bounds": { "minimum": [100.2, 101.1], "maximum": [120.2, 118.9] },
            "parsing_errors": [],
        }),
    );

    assert_eq!(images(&summary), [(ImageFormat::Png, 32, 32)]);
}

#[test]
fn simplify3d_4_with_two_setpoints_on_one_heater() {
    assert_metadata(
        &read("simplify3d-4.gcode"),
        &json!({
            "file_processors": [],
            "slicer": "Simplify3D",
            "slicer_version": "4.1.2",
            "gcode_start_byte": 570,
            "gcode_end_byte": 1210,
            "object_height": 0.58,
            "estimated_time": 4800.0,
            "nozzle_diameter": 0.4,
            "layer_height": 0.2,
            "first_layer_height": 0.18,
            "first_layer_extr_temp": 212.0,
            "first_layer_bed_temp": 62.0,
            "filament_name": "PLA",
            "filament_type": "PLA",
            "filament_total": 3245.5,
            "filament_weight_total": 9.76,
            "layer_count": 3,
            "first_layer_bounds": { "minimum": [90.0, 92.0], "maximum": [110.0, 108.0] },
            "parsing_errors": [],
        }),
    );
}

#[test]
fn simplify3d_5_whose_skirt_touches_the_part() {
    assert_metadata(
        &read("simplify3d-5.gcode"),
        &json!({
            "file_processors": [],
            "slicer": "Simplify3D",
            "slicer_version": "5.1.2",
            "gcode_start_byte": 452,
            "gcode_end_byte": 721,
            "object_height": 0.6,
            "estimated_time": 2700.0,
            "nozzle_diameter": 0.6,
            "layer_height": 0.3,
            "first_layer_height": 0.3,
            "first_layer_extr_temp": 235.0,
            "first_layer_bed_temp": 80.0,
            "filament_name": "PETG",
            "filament_total": 1500.0,
            "filament_weight_total": 4.58,
            "layer_count": 2,
            "first_layer_bounds": { "minimum": [45.0, 45.0], "maximum": [75.0, 75.0] },
            "parsing_errors": [],
        }),
    );
}

#[test]
fn idea_maker_weighed_from_length_and_density() {
    let mut summary = read("idea-maker.gcode");

    let weight = summary.metadata.filament_weight_total.take().unwrap();

    assert!((weight - 5.965_099).abs() < 1e-6);

    assert_metadata(
        &summary,
        &json!({
            "file_processors": [],
            "slicer": "IdeaMaker",
            "slicer_version": "4.3.3.6560",
            "gcode_start_byte": 382,
            "gcode_end_byte": 884,
            "object_height": 20.15,
            "estimated_time": 4520.0,
            "nozzle_diameter": 0.4,
            "layer_height": 0.2,
            "first_layer_height": 0.25,
            "first_layer_extr_temp": 215.0,
            "first_layer_bed_temp": 60.0,
            "filament_name": "Raise3D Premium PLA",
            "filament_type": "PLA",
            "filament_total": 2000.0,
            "layer_count": 2,
            "first_layer_bounds": { "minimum": [132.7, 142.7], "maximum": [172.3, 162.3] },
            "parsing_errors": [],
        }),
    );
}

#[test]
fn ice_sl_with_everything_in_its_header() {
    assert_metadata(
        &read("ice-sl.gcode"),
        &json!({
            "file_processors": [],
            "slicer": "IceSL",
            "slicer_version": "2.5.2",
            "gcode_start_byte": 429,
            "gcode_end_byte": 561,
            "object_height": 12.6,
            "estimated_time": 1234.5,
            "nozzle_diameter": 0.4,
            "layer_height": 0.2,
            "first_layer_height": 0.3,
            "first_layer_extr_temp": 205.0,
            "first_layer_bed_temp": 55.0,
            "chamber_temp": 30.0,
            "filament_name": "Prusament",
            "filament_type": "PLA",
            "filament_total": 812.4,
            "filament_weight_total": 2.42,
            "layer_count": 62,
            "first_layer_bounds": { "minimum": [40.0, 40.0], "maximum": [60.0, 70.0] },
            "parsing_errors": [],
        }),
    );
}

#[test]
fn kiri_moto_counted_from_its_layer_marks() {
    assert_metadata(
        &read("kiri-moto.gcode"),
        &json!({
            "file_processors": [],
            "slicer": "Kiri:Moto",
            "slicer_version": "3.9.1",
            "gcode_start_byte": 268,
            "gcode_end_byte": 554,
            "object_height": 0.65,
            "estimated_time": 987.0,
            "layer_height": 0.2,
            "first_layer_height": 0.25,
            "first_layer_extr_temp": 215.0,
            "first_layer_bed_temp": 65.0,
            "filament_total": 1234.56,
            "layer_count": 3,
            "first_layer_bounds": { "minimum": [60.0, 60.0], "maximum": [90.0, 80.0] },
            "parsing_errors": [],
        }),
    );
}

#[test]
fn a_file_nobody_signed_still_says_what_its_moves_say() {
    assert_metadata(
        &read("unknown.gcode"),
        &json!({
            "file_processors": [],
            "slicer": "Unknown",
            "slicer_version": "?",
            "gcode_start_byte": 13,
            "gcode_end_byte": 304,
            "object_height": 0.55,
            "first_layer_height": 0.35,
            "first_layer_extr_temp": 230.0,
            "first_layer_bed_temp": 70.0,
            "chamber_temp": 40.0,
            "first_layer_bounds": { "minimum": [50.0, 50.0], "maximum": [90.0, 80.0] },
            "parsing_errors": [],
        }),
    );
}

#[test]
fn a_real_prusaslicer_file_with_two_objects_is_read() {
    let summary = read("real-prusa-slicer.gcode");

    assert_metadata(
        &summary,
        &json!({
            "file_processors": [],
            "slicer": "PrusaSlicer",
            "slicer_version": "2.8.1+linux-x64-GTK3",
            "gcode_start_byte": 831,
            "gcode_end_byte": 21626,
            "object_height": 20.0,
            "estimated_time": 2407.0,
            "nozzle_diameter": 0.4,
            "layer_height": 0.2,
            "first_layer_height": 0.2,
            "first_layer_extr_temp": 215.0,
            "first_layer_bed_temp": 60.0,
            "chamber_temp": 0.0,
            "filament_type": "PLA",
            "filament_colors": ["#FF8000"],
            "filament_temps": [210],
            "filament_total": 2972.87,
            "filament_weight_total": 8.87,
            "filament_weights": [8.87],
            "mmu_print": 0,
            "first_layer_bounds": { "minimum": [70.0, 90.0], "maximum": [125.0, 110.0] },
            "parsing_errors": [],
        }),
    );

    assert_eq!(
        summary.objects,
        [
            PrintObject {
                name: "cube_a".into(),
                center: Some([80.0, 100.0]),
                polygon: vec![[90.0, 110.0], [70.0, 110.0], [70.0, 90.0], [90.0, 90.0]],
            },
            PrintObject {
                name: "cube_b".into(),
                center: Some([115.0, 100.0]),
                polygon: vec![[125.0, 110.0], [105.0, 110.0], [105.0, 90.0], [125.0, 90.0],],
            },
        ]
    );
}

#[test]
fn a_real_superslicer_file_with_two_objects_is_read() {
    let summary = read("real-super-slicer.gcode");

    assert_metadata(
        &summary,
        &json!({
            "file_processors": [],
            "slicer": "SuperSlicer",
            "slicer_version": "2.7.61.10",
            "gcode_start_byte": 1626,
            "gcode_end_byte": 18971,
            "object_height": 20.0,
            "estimated_time": 2095.0,
            "nozzle_diameter": 0.4,
            "layer_height": 0.2,
            "first_layer_height": 0.2,
            "first_layer_extr_temp": 215.0,
            "first_layer_bed_temp": 60.0,
            "chamber_temp": 0.0,
            "filament_type": "PLA",
            "filament_colors": ["#FF8000"],
            "filament_temps": [210],
            "filament_total": 2699.04,
            "filament_change_count": 0,
            "filament_weight_total": 8.05,
            "filament_weights": [8.05],
            "mmu_print": 0,
            "layer_count": 100,
            "first_layer_bounds": { "minimum": [70.0, 90.0], "maximum": [125.0, 110.0] },
            "parsing_errors": [],
        }),
    );

    assert_eq!(summary.objects.len(), 2);
}

#[test]
fn a_real_bambu_studio_file_with_two_objects_is_read() {
    let summary = read("real-bambu-studio.gcode");

    assert_metadata(
        &summary,
        &json!({
            "file_processors": [],
            "slicer": "BambuStudio",
            "slicer_version": "02.09.02.65",
            "gcode_start_byte": 21971,
            "gcode_end_byte": 40473,
            "object_height": 20.0,
            "estimated_time": 1156.0,
            "nozzle_diameter": 0.4,
            "layer_height": 0.2,
            "first_layer_height": 0.2,
            "first_layer_extr_temp": 220.0,
            "first_layer_bed_temp": 60.0,
            "chamber_temp": 0.0,
            "filament_name": "Generic PLA @Voron",
            "filament_type": "PLA",
            "filament_colors": ["#00AE42"],
            "extruder_colors": ["#FCE94F"],
            "filament_temps": [220],
            "filament_total": 2618.19,
            "filament_weight_total": 7.81,
            "filament_weights": [7.81],
            "printer_model": "Voron 2.4 250",
            "printer_variant": "0.4",
            "mmu_print": 1,
            "layer_count": 100,
            "first_layer_bounds": { "minimum": [0.0, 0.0], "maximum": [55.0, 20.0] },
            "parsing_errors": [],
        }),
    );

    assert_eq!(
        summary.objects,
        [
            PrintObject {
                name: "cube-a.stl_id_0_copy_0".into(),
                center: Some([10.0, 10.0]),
                polygon: vec![
                    [0.0, 0.0],
                    [20.0, 0.0],
                    [20.0, 20.0],
                    [0.0, 20.0],
                    [0.0, 0.0],
                ],
            },
            PrintObject {
                name: "cube-b.stl_id_1_copy_0".into(),
                center: Some([45.0, 10.0]),
                polygon: vec![
                    [35.0, 0.0],
                    [55.0, 0.0],
                    [55.0, 20.0],
                    [35.0, 20.0],
                    [35.0, 0.0],
                ],
            },
        ]
    );
}

#[test]
fn a_real_cura_untouched_profile_includes_its_default_brim_and_excludes_a_skirt() {
    let default_brim = read("real-cura-default.gcode");
    let chosen_brim = read("real-cura-brim.gcode");
    let chosen_skirt = read("real-cura-skirt.gcode");
    let none = read("real-cura-none.gcode");

    assert_metadata(
        &default_brim,
        &json!({
            "file_processors": [],
            "slicer": "Cura",
            "slicer_version": "5.14.1",
            "gcode_start_byte": 203,
            "gcode_end_byte": 25350,
            "object_height": 20.0,
            "estimated_time": 1603.0,
            "layer_height": 0.2,
            "first_layer_height": 0.2,
            "first_layer_extr_temp": 205.0,
            "first_layer_bed_temp": 60.0,
            "filament_total": 1964.75,
            "layer_count": 100,
            "first_layer_bounds": { "minimum": [92.2, 92.2], "maximum": [127.8, 127.8] },
            "parsing_errors": [],
        }),
    );

    assert_eq!(
        chosen_brim.metadata.first_layer_bounds,
        Some(tiller_gcode::Bounds {
            minimum: [95.4, 95.4],
            maximum: [124.6, 124.6],
        })
    );
    assert_eq!(
        chosen_skirt.metadata.first_layer_bounds,
        Some(tiller_gcode::Bounds {
            minimum: [100.2, 100.2],
            maximum: [119.8, 119.8],
        })
    );
    assert_eq!(
        none.metadata.first_layer_bounds,
        chosen_skirt.metadata.first_layer_bounds
    );

    let skirt_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join("real-cura-skirt.gcode");
    let skirt_without_settings: String = fs::read_to_string(skirt_path)
        .unwrap()
        .split_inclusive('\n')
        .filter(|line| !line.starts_with(";SETTING_3"))
        .collect();
    let untouched_skirt = read_metadata(Cursor::new(skirt_without_settings)).unwrap();

    assert_eq!(
        untouched_skirt.metadata.first_layer_bounds,
        none.metadata.first_layer_bounds
    );
}

#[test]
fn a_real_cura_file_with_two_objects_is_read_and_labelled() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures")
        .join("real-cura-two.gcode");
    let summary = read("real-cura-two.gcode");
    let labels = ObjectLabels::missing_from(File::open(&path).unwrap())
        .unwrap()
        .unwrap();

    let mut labelled = labels.added_to(File::open(&path).unwrap()).unwrap();
    let mut bytes = Vec::new();

    std::io::Read::read_to_end(&mut labelled, &mut bytes).unwrap();

    let after = read_metadata(Cursor::new(bytes)).unwrap();
    let names: Vec<&str> = after
        .objects
        .iter()
        .map(|object| object.name.as_str())
        .collect();

    assert_metadata(
        &summary,
        &json!({
            "file_processors": [],
            "slicer": "Cura",
            "slicer_version": "5.14.1",
            "gcode_start_byte": 203,
            "gcode_end_byte": 50950,
            "object_height": 20.0,
            "estimated_time": 3371.0,
            "layer_height": 0.2,
            "first_layer_height": 0.2,
            "first_layer_extr_temp": 205.0,
            "first_layer_bed_temp": 60.0,
            "filament_total": 3929.51,
            "layer_count": 100,
            "first_layer_bounds": { "minimum": [74.7, 92.2], "maximum": [180.3, 127.8] },
            "parsing_errors": [],
        }),
    );

    assert_eq!(names, ["cube_a", "cube_b"]);
    assert_eq!(
        after.metadata.first_layer_bounds,
        summary.metadata.first_layer_bounds
    );
}

#[test]
fn a_real_kiri_moto_file_falls_back_from_zero_first_layer_temperatures() {
    assert_metadata(
        &read("real-kiri-moto.gcode"),
        &json!({
            "file_processors": [],
            "slicer": "Kiri:Moto",
            "slicer_version": "4.1.11",
            "gcode_start_byte": 2367,
            "gcode_end_byte": 11490,
            "object_height": 20.0,
            "estimated_time": 1368.0,
            "layer_height": 0.2,
            "first_layer_height": 0.2,
            "first_layer_extr_temp": 210.0,
            "first_layer_bed_temp": 60.0,
            "filament_total": 1132.15,
            "layer_count": 100,
            "first_layer_bounds": { "minimum": [87.4, 87.4], "maximum": [112.6, 112.6] },
            "parsing_errors": [],
        }),
    );
}
