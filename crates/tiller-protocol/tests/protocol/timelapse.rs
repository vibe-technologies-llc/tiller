use serde_json::{Value, json};
use tiller_protocol::{
    Notification,
    calls::timelapse::{LastFrame, SavedFrames, TimelapseEvent, TimelapseSettings},
};

fn settings_of_the_plugin() -> Value {
    json!({
        "enabled": true,
        "mode": "layermacro",
        "camera": "testcam3",
        "snapshoturl": "http://localhost:8080/?action=snapshot",
        "stream_delay_compensation": 0.05,
        "gcode_verbose": false,
        "parkhead": false,
        "parkpos": "back_left",
        "park_custom_pos_x": 10.0,
        "park_custom_pos_y": 10.0,
        "park_custom_pos_dz": 0.0,
        "park_travel_speed": 100,
        "park_retract_speed": 15,
        "park_extrude_speed": 15,
        "park_retract_distance": 1.0,
        "park_extrude_distance": 1.0,
        "park_time": 0.1,
        "fw_retract": false,
        "hyperlapse_cycle": 30,
        "autorender": true,
        "constant_rate_factor": 23,
        "output_framerate": 30,
        "pixelformat": "yuv420p",
        "time_format_code": "%Y%m%d_%H%M",
        "extraoutputparams": "",
        "variable_fps": false,
        "targetlength": 10,
        "variable_fps_min": 5,
        "variable_fps_max": 60,
        "rotation": 90,
        "flip_x": false,
        "flip_y": true,
        "duplicatelastframe": 5,
        "previewimage": true,
        "saveframes": false,
        "blockedsettings": ["camera"]
    })
}

#[test]
fn the_settings_and_replies_of_the_plugin_are_read_and_written_back() {
    let settings: TimelapseSettings = serde_json::from_value(settings_of_the_plugin()).unwrap();

    assert_eq!(
        serde_json::to_value(settings).unwrap(),
        settings_of_the_plugin()
    );

    let frame = json!({"framecount": 12, "lastframefile": "frame000012.jpg"});
    let read: LastFrame = serde_json::from_value(frame.clone()).unwrap();

    assert_eq!(serde_json::to_value(read).unwrap(), frame);

    for saved in [
        json!({"action": "saveframes"}),
        json!({"action": "saveframes", "status": "finished", "zipfile": "timelapse_a.zip"}),
    ] {
        let read: SavedFrames = serde_json::from_value(saved.clone()).unwrap();

        assert_eq!(serde_json::to_value(read).unwrap(), saved);
    }
}

#[test]
fn every_event_of_the_plugin_is_read_and_written_back() {
    let settings = json!({"framerate": 30, "crf": 23, "pixelformat": "yuv420p"});

    for event in [
        json!({"action": "newframe", "frame": "12", "framefile": "frame000012.jpg", "status": "success"}),
        json!({"action": "newframe", "status": "error"}),
        json!({"action": "render", "status": "started", "framecount": "17", "settings": settings}),
        json!({"action": "render", "status": "running", "progress": 42}),
        json!({"action": "render", "status": "running", "msg": "render is already running"}),
        json!({"action": "render", "status": "skipped", "msg": "no frames to render, skip"}),
        json!({"action": "render", "status": "error", "msg": "ffmpeg is missing"}),
        json!({
            "action": "render", "status": "success", "framecount": "17", "filename": "a.mp4",
            "printfile": "a.gcode", "previewimage": "a.jpg", "msg": "Rendering Video successful"
        }),
        json!({
            "action": "render", "status": "error", "framecount": "17", "settings": settings,
            "cmd": "ffmpeg", "cmdresponse": "no such thing", "msg": "Rendering failed"
        }),
    ] {
        let read: TimelapseEvent = serde_json::from_value(event.clone()).unwrap();

        assert_eq!(serde_json::to_value(&read).unwrap(), event);

        let heard = Notification::read("notify_timelapse_event", json!([event])).unwrap();

        assert_eq!(heard, Notification::Timelapse { event: read });
        assert_eq!(heard.method(), "notify_timelapse_event");
        assert_eq!(heard.params(), json!([event]));
    }
}
