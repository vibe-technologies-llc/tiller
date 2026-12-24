#![no_main]

#[path = "camera_places/hls.rs"]
mod hls;
#[path = "camera_places/signalling.rs"]
mod signalling;

use std::{sync::LazyLock, time::Duration};

use axum::http::Uri;
use libfuzzer_sys::fuzz_target;
use serde_json::{Value, json};
use tiller_client::{CameraFeed, CameraPlace, Onlooker, Session, SessionOptions, ShownCamera};
use tiller_config::StreamerPath;
use tiller_fuzz::recorded_reply;
use tiller_protocol::calls::{
    cameras::{CameraPassword, NetworkCamera},
    server::ClientKind,
};

const LONGEST_ADDRESS: usize = 2048;
const LONGEST_NAME: usize = 64;

static ONLOOKERS: LazyLock<[&str; 3]> =
    LazyLock::new(|| ["printer.local", "192.0.2.7:7125", "[2001:db8::1]"]);

fn read_address(written: &str, user: &str, password: &str) -> Option<NetworkCamera> {
    let given = |text: &str| (!text.is_empty()).then(|| text.to_owned());

    NetworkCamera::written(
        written.to_owned(),
        given(user),
        given(password).map(CameraPassword::new),
    )
    .ok()
}

fn authority_of(address: &str) -> &str {
    let (_, rest) = address.split_once("://").unwrap();

    rest.split(['/', '?', '#']).next().unwrap()
}

fn assert_a_login_stays_at_its_host(camera: &NetworkCamera) {
    let shown = camera.address.to_string();
    let whole = camera.with_credentials();

    assert_eq!(authority_of(&shown), camera.address.host_and_port());

    let after_the_login = authority_of(&whole).rsplit('@').next().unwrap();

    assert_eq!(after_the_login, camera.address.host_and_port());

    if whole.len() <= LONGEST_ADDRESS {
        let again = read_address(&whole, "", "").unwrap();

        assert_eq!(again.address, camera.address);
        assert_eq!(again.user, camera.user);
        assert_eq!(again.password, camera.password);
    }

    if let Ok(uri) = whole.parse::<Uri>()
        && let Some(host) = uri.host()
    {
        assert_eq!(host, camera.address.host(), "{whole}");
    }
}

fn assert_a_password_is_kept_only_for_its_host(camera: &NetworkCamera, before: &NetworkCamera) {
    let shown = NetworkCamera {
        has_password: true,
        ..camera.without_password()
    };
    let kept = shown.with_password_kept_from(before);

    if kept.password.is_some() {
        assert_eq!(kept.password, before.password);
        assert_eq!(kept.user, before.user);
        assert_eq!(kept.address.scheme(), before.address.scheme());
        assert!(
            kept.address
                .host_and_port()
                .eq_ignore_ascii_case(before.address.host_and_port())
        );
    }
}

fn answered(method: &str, webcam: &Value, paths: &[String], serves_its_own: bool) -> Value {
    match method {
        "server.info" => {
            let mut info = recorded_reply(method);

            if !serves_its_own {
                info["components"] = json!(["webcam"]);
            }

            info
        }

        "tiller.cameras.list" => {
            let mut list = recorded_reply(method);

            list["cameras"] = json!([]);
            list
        }

        "server.webcams.list" => json!({"webcams": [webcam]}),

        "server.config" => {
            let named = paths
                .iter()
                .map(|path| (path.clone(), json!({"port": 8080})))
                .collect::<serde_json::Map<_, _>>();

            json!({"config": {"cameras": {"paths": named}}, "orig": {}, "files": []})
        }

        other => recorded_reply(other),
    }
}

fn session_that_read(webcam: &Value, paths: &[String], serves_its_own: bool) -> Session {
    let mut session = Session::new(SessionOptions::new("fuzz", "0", ClientKind::Other));

    session.opened(Duration::ZERO);
    session.read_cameras();

    for _ in 0..64 {
        let Some(frame) = session.next_frame() else {
            break;
        };
        let frame = serde_json::from_str::<Value>(&frame).unwrap();
        let result = answered(
            frame["method"].as_str().unwrap(),
            webcam,
            paths,
            serves_its_own,
        );

        let reply = json!({"jsonrpc": "2.0", "id": frame["id"], "result": result});

        session
            .received(Duration::ZERO, &reply.to_string())
            .unwrap();
    }

    session
}

fn places_of(camera: &ShownCamera) -> Vec<&CameraPlace> {
    let feed = match &camera.feed {
        CameraFeed::Pictures { stream, still } => [Some(stream), still.as_ref()],
        CameraFeed::Stills { still, .. } => [Some(still), None],

        CameraFeed::Played { address } | CameraFeed::WebRtc { address, .. } => {
            [Some(address), None]
        }

        CameraFeed::Video { .. } | CameraFeed::Unseen { .. } => [None, None],
    };

    feed.into_iter()
        .chain([camera.snapshot.as_ref()])
        .flatten()
        .collect()
}

fn assert_is_where_it_says(place: &CameraPlace, paths: &[String], onlooker: &Onlooker) {
    let address = place.address();

    assert!(!address.chars().any(char::is_control), "{address:?}");

    let _ = place.asked_anew(1);

    match place {
        CameraPlace::AtTheServer(path) => {
            assert!(path.starts_with('/'), "{path:?}");
            assert!(!path.starts_with("//"), "{path:?}");
            assert!(!path.starts_with("/\\"), "{path:?}");
            assert!(paths.iter().any(|name| path.starts_with(name)), "{path:?}");
        }

        CameraPlace::Elsewhere(whole) => {
            let start = whole.to_ascii_lowercase();

            assert!(
                start.starts_with("http://") || start.starts_with("https://"),
                "{whole:?}"
            );
            assert!(!(onlooker.is_protected && start.starts_with("http://")));
        }
    }
}

fn is_drawable(text: &str) -> bool {
    !text.chars().any(|sign| {
        sign.is_control()
            || matches!(sign, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    })
}

fuzz_target!(|input: &str| {
    if let Some(playlist) = input.strip_prefix("hls\n") {
        return hls::check(playlist);
    }

    if let Some(said) = input.strip_prefix("signalling\n") {
        return signalling::check(said);
    }

    let mut lines = input.split('\n');
    let mut line = || lines.next().unwrap_or_default();

    let chosen = line();
    let [name, stream, snapshot, service] = [line(), line(), line(), line()];
    let [user, password, earlier, earlier_login] = [line(), line(), line(), line()];
    let paths = lines
        .filter_map(|path| StreamerPath::try_from(path.to_owned()).ok())
        .map(String::from)
        .collect::<Vec<_>>();

    if let Some(camera) = read_address(stream, user, password) {
        assert_a_login_stays_at_its_host(&camera);

        if let Some(before) = read_address(earlier, earlier_login, password) {
            assert_a_password_is_kept_only_for_its_host(&camera, &before);
        }
    }

    let webcam = json!({
        "name": name,
        "location": "printer",
        "service": service,
        "enabled": true,
        "icon": "mdiWebcam",
        "target_fps": 15,
        "target_fps_idle": 5,
        "stream_url": stream,
        "snapshot_url": snapshot,
        "flip_horizontal": false,
        "flip_vertical": false,
        "rotation": 0,
        "aspect_ratio": "4:3",
        "source": "database",
        "uid": "theirs",
    });
    let onlooker = Onlooker {
        host: ONLOOKERS[chosen.len() % ONLOOKERS.len()].to_owned(),
        is_protected: chosen.contains('s'),
        plays_playlists: chosen.contains('p'),
        plays_video: chosen.contains('v'),
        plays_webrtc: chosen.contains('w'),
        ..Onlooker::default()
    };

    let session = session_that_read(&webcam, &paths, !chosen.contains('m'));
    let shown = ShownCamera::all(&session, &onlooker);

    assert_eq!(shown.len(), 1);

    for camera in &shown {
        assert!(is_drawable(&camera.name), "{:?}", camera.name);
        assert!(camera.name.chars().count() <= LONGEST_NAME);

        for place in places_of(camera) {
            assert_is_where_it_says(place, &paths, &onlooker);
        }

        if let CameraFeed::Unseen {
            link: Some(link), ..
        } = &camera.feed
        {
            assert!(!link.chars().any(char::is_control));
            assert!(!link.starts_with("//"));
        }
    }
});
