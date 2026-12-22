use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use tiller_protocol::{
    Notification,
    calls::files::{Directory, FileChange, FileRoot, ListedFile, Uploaded, Zipped},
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
