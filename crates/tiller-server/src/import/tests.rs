use std::{net::SocketAddr, sync::Arc};

use axum::{
    Json, Router,
    extract::{Request, State},
    response::IntoResponse,
};
use hyper::StatusCode;
use parking_lot::Mutex;
use serde_json::json;
use tempfile::TempDir;
use tiller_store::{JobOrder, JobQuery, Measured};
use tokio::net::TcpListener;

use super::*;

const KEY: &str = "a-key-of-moonrakers";

#[derive(Default)]
struct Recorded {
    jobs: Vec<Value>,
    totals: Value,
    namespaces: Map<String, Value>,
    webcams: Vec<Value>,
    asks_for_a_key: bool,
    asked: Vec<String>,
}

struct House {
    folder: TempDir,
    recorded: Arc<Mutex<Recorded>>,
    address: SocketAddr,
}

impl House {
    async fn with(recorded: Recorded) -> Self {
        let recorded = Arc::new(Mutex::new(recorded));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let answering = Router::new()
            .fallback(answer)
            .with_state(Arc::clone(&recorded));

        tokio::spawn(async move { axum::serve(listener, answering).await });

        let folder = tempfile::tempdir().unwrap();

        fs::create_dir_all(folder.path().join("data/config")).unwrap();

        Self {
            folder,
            recorded,
            address,
        }
    }

    fn data(&self) -> PathBuf {
        self.folder.path().join("data")
    }

    fn ours(&self) -> ConfigFile {
        let mut config = Config::default();

        config.files.data = Some(self.data());
        config.into()
    }

    fn order(&self) -> Order {
        Order {
            from: Some(self.address.to_string()),
            api_key: Some(Secret::new(KEY)),
            ..Order::default()
        }
    }

    async fn import(&self) -> Result<Report, ImportError> {
        import(self.order(), &self.ours()).await
    }

    fn write_conf(&self, text: &str) -> PathBuf {
        let path = self.data().join("config/moonraker.conf");

        fs::write(&path, text).unwrap();
        path
    }

    fn store(&self) -> Store {
        Store::open(&self.data(), Limits::default().store).unwrap()
    }

    fn everything(&self) -> Value {
        let store = self.store();
        let all_jobs = JobQuery {
            ended_before: None,
            started_after: None,
            order: JobOrder::OldestFirst,
            skipped: 0,
            at_most: 1000,
        };
        let items = store
            .namespaces()
            .unwrap()
            .into_iter()
            .map(|name| {
                let items = store.whole(&Namespace::parse(&name).unwrap()).unwrap();

                (name, Value::Object(items))
            })
            .collect::<Map<_, _>>();

        json!({
            "items": items,
            "jobs": format!("{:?}", store.jobs(&all_jobs).unwrap()),
            "totals": format!("{:?}", store.job_totals().unwrap()),
        })
    }
}

async fn answer(
    State(recorded): State<Arc<Mutex<Recorded>>>,
    request: Request,
) -> impl IntoResponse {
    let mut recorded = recorded.lock();
    let uri = request.uri();
    let asked = |name: &str| {
        form_urlencoded::parse(uri.query().unwrap_or_default().as_bytes())
            .find(|(option, _)| option == name)
            .map_or_default(|(_, value)| value.into_owned())
    };

    recorded.asked.push(format!("{} {uri}", request.method()));

    let knows_the_key = request
        .headers()
        .get("x-api-key")
        .is_some_and(|key| key == KEY);

    if recorded.asks_for_a_key && !knows_the_key {
        return (
            StatusCode::UNAUTHORIZED,
            Json(json!({"error": {"code": 401, "message": "Unauthorized"}})),
        );
    }

    let result = match uri.path() {
        "/server/info" => {
            json!({"moonraker_version": "v0.9.3-0", "components": ["history", "spoolman"]})
        }

        "/server/history/list" => {
            let start = asked("start").parse().unwrap();
            let limit = asked("limit").parse().unwrap();

            let jobs = recorded
                .jobs
                .iter()
                .skip(start)
                .take(limit)
                .collect::<Vec<_>>();

            json!({"count": recorded.jobs.len(), "jobs": jobs})
        }

        "/server/history/totals" => {
            json!({"job_totals": recorded.totals, "auxiliary_totals": [
                {"provider": "sensor meter", "field": "power", "maximum": 4.1, "total": 28.7}
            ]})
        }

        "/server/database/list" => {
            json!({"namespaces": recorded.namespaces.keys().collect::<Vec<_>>(), "backups": []})
        }

        "/server/database/item" => {
            let namespace = asked("namespace");

            json!({"namespace": namespace, "key": null, "value": recorded.namespaces[&namespace]})
        }

        "/server/webcams/list" => json!({"webcams": recorded.webcams}),

        "/access/users/list" => json!({"users": [
            {"username": "ada", "source": "moonraker", "created_on": 1_600_000_000.5}
        ]}),

        _ => {
            return (
                StatusCode::NOT_FOUND,
                Json(json!({"error": {"code": 404, "message": "Not Found"}})),
            );
        }
    };

    (StatusCode::OK, Json(json!({"result": result})))
}

fn job(id: u32, start: f64, status: &str) -> Value {
    json!({
        "job_id": format!("{id:06X}"),
        "exists": true,
        "start_time": start,
        "end_time": if status == "in_progress" { json!(null) } else { json!(start + 60.25) },
        "filament_used": 7.83,
        "filename": format!("test/part {id}.gcode"),
        "metadata": {"slicer": "PrusaSlicer", "size": 1200, "modified": 1_615_077_020.2, "job_id": "000001"},
        "print_duration": 50.5,
        "status": status,
        "total_duration": 60.25,
        "user": "ada",
        "auxiliary_data": [
            {"provider": "spoolman", "name": "spool_ids", "value": [3], "description": "Spool IDs used", "units": null},
            {"provider": "sensor meter", "name": "power", "value": 4.1, "description": "Use", "units": "kWh"}
        ]
    })
}

fn webcam(name: &str, uid: &str, source: &str) -> Value {
    json!({
        "name": name,
        "location": "printer",
        "service": "mjpegstreamer",
        "enabled": true,
        "icon": "mdiWebcam",
        "target_fps": 15,
        "target_fps_idle": 5,
        "stream_url": "/webcam/?action=stream",
        "snapshot_url": "/webcam/?action=snapshot",
        "flip_horizontal": false,
        "flip_vertical": true,
        "rotation": 90,
        "aspect_ratio": "4:3",
        "extra_data": {"of": "mainsail"},
        "source": source,
        "uid": uid
    })
}

fn a_moonraker() -> Recorded {
    let namespaces = json!({
        "mainsail": {"general": {"printername": "Voron"}, "view": {"rows.per page": 1.1}},
        "fluidd": {"uiSettings": {"theme": {"color": "#2196F3"}}},
        "gcode_metadata": {"a.gcode": {}},
        "tiller_identity": {"seed": "from elsewhere"},
        "moonraker": {"database": {"unsafe_shutdowns": 3}},
        "update_manager": {"klipper": {}},
        "webcams": {"55d3801e": {}},
        "timelapse": {"config": {"output_framerate": 25, "pixelformat": "yuv420p"}},
        "my own/things": {"note": [1, 2]}
    });

    Recorded {
        jobs: vec![
            job(1, 1000.5, "completed"),
            job(2, 2000.5, "server_exit"),
            job(3, 3000.5, "cancelled"),
            json!({"job_id": "000004", "status": "completed"}),
            job(5, 5000.5, "in_progress"),
        ],
        totals: json!({
            "total_jobs": 7,
            "total_time": 700.5,
            "total_print_time": 600.5,
            "total_filament_used": 90.25,
            "longest_job": 200.0,
            "longest_print": 180.0
        }),
        namespaces: serde_json::from_value(namespaces).unwrap(),
        webcams: vec![
            webcam("door", "65e51c8a", "database"),
            webcam("top", "55d3801e", "config"),
        ],
        asks_for_a_key: true,
        asked: Vec::new(),
    }
}

#[tokio::test]
async fn a_moonraker_is_brought_over_and_a_second_time_changes_nothing() {
    let house = House::with(a_moonraker()).await;

    let first = house.import().await.unwrap();
    let after_the_first = house.everything();
    let second = house.import().await.unwrap();
    let after_the_second = house.everything();

    let history = first.history.unwrap();
    let again = second.history.unwrap();

    assert_eq!((history.new, history.not_over_yet), (3, 1));
    assert_eq!((again.new, again.already_there), (0, 3));
    assert_eq!(second.settings.new, 0);
    assert_eq!(second.settings.already_there, first.settings.new);
    assert_eq!(after_the_second, after_the_first);

    let items = &after_the_first["items"];

    assert_eq!(items["mainsail"]["general"]["printername"], "Voron");
    assert_eq!(items["mainsail"]["view"], json!({"rows.per page": 1.1}));
    assert_eq!(items["my own/things"], json!({"note": [1, 2]}));
    assert_eq!(items["webcams"]["65e51c8a"]["flipY"], true);
    assert_eq!(items["webcams"]["55d3801e"]["name"], "top");
    assert_eq!(items["timelapse"]["config"]["output_framerate"], 25);
    assert_eq!(items.get("moonraker"), None);
    assert_eq!(items.get("gcode_metadata"), None);
    assert_eq!(items.get("tiller_identity"), None);
    assert!(house.store().printer_seed().unwrap().is_none());

    let store = house.store();
    let brought = store.job(1).unwrap().unwrap();

    assert_eq!(brought.file, "test/part 1.gcode");
    assert_eq!(brought.spools, Some(vec![3]));
    assert_eq!(
        brought.measured,
        [Measured {
            provider: "sensor meter".to_owned(),
            name: "power".to_owned(),
            description: "Use".to_owned(),
            units: Some("kWh".to_owned()),
            value: json!(4.1),
            tally: None,
        }]
    );
    assert_eq!(brought.metadata.get("job_id"), None);
    assert_eq!(store.job_totals().unwrap().jobs, 7);
    assert_eq!(store.users().unwrap(), []);
}

#[tokio::test]
async fn nothing_but_reading_is_asked_of_moonraker() {
    let house = House::with(a_moonraker()).await;

    house.import().await.unwrap();

    let asked = house.recorded.lock().asked.clone();

    assert!(
        asked.iter().all(|line| line.starts_with("GET ")),
        "{asked:?}"
    );
    assert!(!asked.iter().any(|line| line.contains(KEY)));
}

#[tokio::test]
async fn what_stays_behind_is_told() {
    let mut moonraker = a_moonraker();

    moonraker.jobs[0]["auxiliary_data"][1]["value"] = json!("a".repeat(70_000));

    let house = House::with(moonraker).await;

    let told = house.import().await.unwrap().to_string();

    for words in [
        "Moonraker v0.9.3-0",
        "1 not over yet",
        "prints (1): what Moonraker keeps of them cannot be read",
        "prints (1): they came without what sensors measured",
        "totals (1): what sensors measured is added up anew",
        "the API key",
        "the active spool",
        "Add your users again, with a password: ada",
        "Time-lapses are off",
    ] {
        assert!(told.contains(words), "{words} is not in:\n{told}");
    }
}

#[tokio::test]
async fn what_was_changed_here_stays_unless_moonrakers_is_asked_for() {
    let house = House::with(a_moonraker()).await;
    let general = KeyPath::dotted("general").unwrap();
    let mainsail = Namespace::parse("mainsail").unwrap();

    house.import().await.unwrap();
    house
        .store()
        .insert(&mainsail, &general, &json!("mine"))
        .unwrap();
    house.recorded.lock().namespaces["fluidd"]["uiSettings"] = json!("later");

    let kept = house.import().await.unwrap();
    let mine = house.store().get(&mainsail, &general).unwrap();
    let replaced = import(
        Order {
            takes_theirs: true,
            ..house.order()
        },
        &house.ours(),
    )
    .await
    .unwrap();
    let theirs = house.store().get(&mainsail, &general).unwrap();

    assert_eq!(kept.settings.kept, ["mainsail: general"]);
    assert_eq!(kept.settings.updated, ["fluidd: uiSettings"]);
    assert_eq!(mine, "mine");
    assert_eq!(replaced.settings.replaced, ["mainsail: general"]);
    assert_eq!(theirs, json!({"printername": "Voron"}));
}

#[tokio::test]
async fn a_store_in_use_is_refused_and_left_as_it_is() {
    let house = House::with(a_moonraker()).await;
    let of_a_running_tillerd = house.store();

    let refused = house.import().await.unwrap_err();

    assert!(matches!(refused, ImportError::StoreInUse(_)));
    assert_eq!(of_a_running_tillerd.namespaces().unwrap(), [""; 0]);
}

#[tokio::test]
async fn a_moonraker_that_fails_halfway_leaves_nothing_behind() {
    let mut recorded = a_moonraker();

    recorded.webcams = vec![json!("x".repeat(4096))];

    let house = House::with(recorded).await;
    let too_little = Bounds {
        answer_bytes: 4096,
        ..Bounds::default()
    };
    let one_print = Bounds {
        jobs: 1,
        jobs_at_once: 1,
        ..Bounds::default()
    };

    for bounds in [too_little, one_print] {
        let refused = import_within(house.order(), &house.ours(), bounds).await;

        assert!(refused.is_err());
        assert_eq!(house.store().namespaces().unwrap(), [""; 0]);
        assert_eq!(house.store().job_totals().unwrap().jobs, 0);
    }
}

#[tokio::test]
async fn a_moonraker_that_asks_for_a_sign_in_and_one_that_is_none_are_named() {
    let house = House::with(a_moonraker()).await;
    let without_a_key = Order {
        api_key: None,
        ..house.order()
    };
    let elsewhere = Order {
        from: Some(format!("http://{}/elsewhere", house.address)),
        ..house.order()
    };

    assert!(matches!(
        import(without_a_key, &house.ours()).await,
        Err(ImportError::SignInNeeded { .. })
    ));
    assert!(matches!(
        import(elsewhere, &house.ours()).await,
        Err(ImportError::Refused { status: 404, .. })
    ));
}

#[tokio::test]
async fn a_configuration_goes_beside_and_its_cameras_and_receivers_come_once() {
    let house = House::with(a_moonraker()).await;
    let conf = house.write_conf(
        "[webcam top]\nstream_url: /webcam/?action=stream\n\
         [notifier phone]\nurl: ntfy://voron\nevents: *\n\
         [timelapse]\noutput_framerate: 30\n[authorization]\ntrusted_clients: 10.0.0.0/8\n",
    );

    let order = || Order {
        conf: Some(conf.clone()),
        ..house.order()
    };

    let first = import(order(), &house.ours()).await.unwrap();
    let after_the_first = house.everything();
    let second = import(order(), &house.ours()).await.unwrap();

    let written = first.written.unwrap();
    let config = Config::load(&written.path).unwrap();
    let items = &after_the_first["items"];

    assert_eq!(written.path, house.data().join("tiller.toml"));
    assert_eq!(config.webcam.keys().collect::<Vec<_>>(), ["top"]);
    assert_eq!(config.files.data, Some(house.data()));
    assert_eq!(items["webcams"].as_object().unwrap().len(), 1);
    assert_eq!(items["timelapse"]["config"]["output_framerate"], 30);
    assert_eq!(items["notices"]["receivers"].as_object().unwrap().len(), 1);
    assert_eq!(notices::receivers(&house.store())[0].name, "phone");

    assert!(second.written.unwrap().was_there);
    assert_eq!(house.everything(), after_the_first);
}

#[tokio::test]
async fn a_configuration_alone_needs_no_store_and_that_of_another_printer_is_refused() {
    let house = House::with(Recorded::default()).await;
    let conf = house.write_conf("[server]\n");
    let alone = |conf: PathBuf| Order {
        conf: Some(conf),
        ..Order::default()
    };
    let _of_a_running_tillerd = house.store();
    let others = house.folder.path().join("other/config/moonraker.conf");

    fs::create_dir_all(others.parent().unwrap()).unwrap();
    fs::write(&others, "[server]\n").unwrap();

    let written = import(alone(conf), &house.ours()).await.unwrap();
    let refused = import(alone(others), &house.ours()).await.unwrap_err();

    assert!(written.written.is_some());
    assert!(matches!(refused, ImportError::ConfOfAnotherPrinter { .. }));
    assert!(matches!(
        import(Order::default(), &house.ours()).await,
        Err(ImportError::NothingToImport)
    ));
}
