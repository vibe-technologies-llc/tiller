#![no_main]

use libfuzzer_sys::fuzz_target;
use serde_json::Value;
use tiller_protocol::{
    Incoming, Notification, Outcome, Request, Response, StatusTree,
    objects::{
        self, BedMesh, BedMeshSettings, DisplayStatus, ExcludeObject, Extruder, ExtruderSettings,
        Fan, GcodeMove, Heater, HeaterSettings, Heaters, MacroSettings, MotionReport, PauseResume,
        PrintStats, Toolhead, VirtualSdcard, Webhooks,
    },
};

const MOST_POINTS_WALKED: usize = 10_000;

fn assert_a_response_survives(response: &Response) {
    let written = serde_json::to_string(response).unwrap();

    assert_eq!(
        Incoming::parse(&written).unwrap(),
        Incoming::Response(response.clone())
    );
}

fn assert_a_notification_survives(notification: &Notification) {
    let read = Notification::read(notification.method(), notification.params()).unwrap();

    assert_eq!(read, *notification);
}

fn read_every_object(status: &StatusTree) {
    status
        .read::<BedMesh>(objects::BED_MESH)
        .map(|mesh| mesh.heights());
    status.read::<DisplayStatus>(objects::DISPLAY_STATUS);
    status.read::<ExcludeObject>(objects::EXCLUDE_OBJECT);
    status.read::<Extruder>(objects::EXTRUDER);
    status.read::<Fan>(objects::FAN);
    status.read::<GcodeMove>(objects::GCODE_MOVE);
    status.read::<Heater>(objects::HEATER_BED);
    status.read::<Heaters>(objects::HEATERS);
    status.read::<MotionReport>(objects::MOTION_REPORT);
    status.read::<PauseResume>(objects::PAUSE_RESUME);
    status.read::<PrintStats>(objects::PRINT_STATS);
    status.read::<Toolhead>(objects::TOOLHEAD);
    status.read::<VirtualSdcard>(objects::VIRTUAL_SDCARD);
    status.read::<Webhooks>(objects::WEBHOOKS);

    status.setting::<ExtruderSettings>(objects::EXTRUDER);
    status.setting::<HeaterSettings>(objects::HEATER_BED);

    for name in status.names() {
        status.setting::<MacroSettings>(name);
    }

    if let Some(settings) = status.setting::<BedMeshSettings>(objects::BED_MESH) {
        let points = settings
            .probe_count
            .iter()
            .chain(&settings.round_probe_count)
            .fold(1_usize, |points, count| {
                points.saturating_mul(*count as usize)
            });

        if points <= MOST_POINTS_WALKED {
            settings.area();
            settings.point_count();
        }
    }
}

fn assert_a_delta_is_the_same_twice(status: &StatusTree) {
    let mut once = StatusTree::default();

    once.merge(status.clone());

    let mut twice = once.clone();

    twice.merge(status.clone());

    assert_eq!(once, *status);
    assert_eq!(twice, once);
}

fuzz_target!(|text: &str| {
    match Incoming::parse(text) {
        Ok(Incoming::Response(response)) => assert_a_response_survives(&response),

        Ok(Incoming::Notification(notification)) => {
            assert_a_notification_survives(&notification);

            if let Notification::StatusUpdate { status, .. } = &notification {
                read_every_object(status);
                assert_a_delta_is_the_same_twice(status);
            }
        }

        Err(_) => {}
    }

    if let Ok(request) = serde_json::from_str::<Request>(text) {
        let written = serde_json::to_string(&request).unwrap();

        assert_eq!(serde_json::from_str::<Request>(&written).unwrap(), request);
    }

    if let Ok(status) = serde_json::from_str::<StatusTree>(text) {
        read_every_object(&status);
        assert_a_delta_is_the_same_twice(&status);
    }

    if let Ok(result) = serde_json::from_str::<Value>(text) {
        assert_a_response_survives(&Response {
            jsonrpc: tiller_protocol::JsonRpc::V2,
            outcome: Outcome::Result(result),
            id: None,
        });
    }
});
