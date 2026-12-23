use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tiller_protocol::{
    Notification,
    calls::files::{
        Directory, FileChange, FileRoot, GcodeMetadata, ListedFile, ThumbnailDetails, Uploaded,
        Zipped,
    },
};

fn survives<T: DeserializeOwned + Serialize>(documented: &Value) {
    let read: T = serde_json::from_value(documented.clone()).unwrap();

    assert_eq!(serde_json::to_value(read).unwrap(), *documented);
}

#[test]
fn the_documented_replies_survive_the_wire() {
    survives::<Vec<ListedFile>>(&json!([{
        "path": "3DBenchy_0.15mm_PLA_MK3S_2h6m.gcode",
        "modified": 1_615_077_020.202_520_1,
        "size": 4_926_481,
        "permissions": "rw"
    }]));
    survives::<Vec<FileRoot>>(&json!([
        {"name": "logs", "path": "/home/pi/printer_data/logs", "permissions": "r"}
    ]));
    survives::<Directory>(&json!({
        "dirs": [{
            "modified": 1_615_768_162.041_278_8,
            "size": 4096,
            "permissions": "rw",
            "dirname": "test"
        }],
        "files": [{
            "modified": 1_615_578_004.963_966_6,
            "size": 7_300_692,
            "permissions": "rw",
            "filename": "Funnel_0.2mm_PLA_Ender2_2h4m.gcode"
        }],
        "disk_usage": {
            "total": 7_522_213_888_u64,
            "used": 4_280_369_152_u64,
            "free": 2_903_625_728_u64
        },
        "root_info": {"name": "gcodes", "permissions": "rw"}
    }));
    survives::<Zipped>(&json!({
        "destination": {
            "root": "config",
            "path": "error_logs.zip",
            "modified": 1_676_984_423.889_241_5,
            "size": 420,
            "permissions": "rw"
        },
        "action": "zip_files"
    }));
    survives::<Uploaded>(&json!({
        "item": {
            "path": "Lock Body Shim 1mm_0.2mm_FLEX_MK3S_2h30m.gcode",
            "root": "gcodes",
            "modified": 1_676_984_527.636_818,
            "size": 71973,
            "permissions": "rw"
        },
        "print_started": false,
        "print_queued": false,
        "action": "create_file"
    }));
}

#[test]
fn the_documented_changes_are_read() {
    let moved = json!([{
        "item": {
            "root": "gcodes",
            "path": "subdir/my_file.gcode",
            "modified": 1_676_940_082.859_537_6,
            "size": 384_096,
            "permissions": "rw"
        },
        "source_item": {"path": "testdir/my_file.gcode", "root": "gcodes"},
        "action": "move_file"
    }]);

    let read = Notification::read("notify_filelist_changed", moved.clone()).unwrap();
    let deleted: FileChange = serde_json::from_value(json!({
        "item": {
            "path": "my_subdir",
            "root": "gcodes",
            "modified": 0,
            "size": 0,
            "permissions": ""
        },
        "action": "delete_dir"
    }))
    .unwrap();

    assert!(matches!(read, Notification::FileListChanged { .. }));
    assert_eq!(read.params(), moved);
    assert_eq!(deleted.source_item, None);
}

#[test]
fn metadata_survives_the_wire_alone_and_in_a_folder() {
    let metadata = json!({
        "size": 1_629_418,
        "modified": 1_706_359_465.494_722_8,
        "uuid": "473a41d2-15f4-434b-aeb4-ab96eb122bbf",
        "file_processors": [],
        "slicer": "PrusaSlicer",
        "slicer_version": "2.7.1+win64",
        "gcode_start_byte": 87410,
        "gcode_end_byte": 1_618_468,
        "object_height": 8.0,
        "estimated_time": 5947.0,
        "nozzle_diameter": 0.4,
        "layer_height": 0.2,
        "first_layer_height": 0.2,
        "first_layer_extr_temp": 215.0,
        "first_layer_bed_temp": 60.0,
        "chamber_temp": 50.0,
        "filament_name": "Generic PLA Brown",
        "filament_type": "PLA",
        "filament_total": 9159.55,
        "filament_weight_total": 27.32,
        "parsing_errors": [{"field": "layer_count", "message": "invalid literal"}],
        "thumbnails": [
            {
                "width": 32,
                "height": 32,
                "size": 1078,
                "relative_path": ".thumbs/hook_x4_0.2mm_PLA_MK3S_1h39m-32x32.png"
            }
        ],
        "print_start_time": 1_706_359_466.722_097,
        "job_id": "0000BF",
        "filename": "hook_x4_0.2mm_PLA_MK3S_1h39m.gcode"
    });
    let mut entry = metadata.clone();

    entry["permissions"] = json!("rw");

    survives::<GcodeMetadata>(&metadata);
    survives::<Directory>(&json!({
        "dirs": [],
        "files": [entry],
        "disk_usage": {"total": 2, "used": 1, "free": 1},
        "root_info": {"name": "gcodes", "permissions": "rw"}
    }));
    survives::<Vec<ThumbnailDetails>>(&json!([{
        "width": 32,
        "height": 32,
        "size": 1551,
        "thumbnail_path": "test/.thumbs/CE2_FanCover-120mm-Mesh-32x32.png"
    }]));
}

#[test]
fn metadata_moonraker_could_not_read_is_still_understood() {
    let failed = json!({
        "size": 5, "modified": 1.5, "print_start_time": null, "job_id": null, "filename": "a.gcode"
    });

    let read: GcodeMetadata = serde_json::from_value(failed).unwrap();

    assert_eq!((read.size, read.details.uuid), (5, None));
}
