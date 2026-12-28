use std::{
    io::{Cursor, Write as _},
    time::Duration,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use tiller_config::Config;
use tiller_protocol::objects::{JobState, PRINT_STATS};
use tiller_server::Limits;
use tokio::time::{sleep, timeout};
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

use crate::files::{
    metadata::IMAGE_64,
    printer::{Form, LONG_PRINT, PATIENCE, Printer, Reply, no_computer},
};

const STRANGER: (&str, &str) = ("x-forwarded-for", "203.0.113.7");
const FROM_CURA: &str = ";FLAVOR:Marlin\n;Generated with Cura_SteamEngine 5.10.0\n";
const FILES: &str = "/api/files/local";
const AT: &str = "http://printer.local:7125/api/";

async fn beside_klipper() -> Printer {
    Printer::start_beside_klipper(Limits::default()).await
}

pub fn package(model: &[u8], picture: &[u8]) -> Vec<u8> {
    let mut package = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);

    for (name, contents) in [
        ("/3D/model.gcode", model),
        ("/[Content_Types].xml", b"<Types/>"),
        ("/Metadata/thumbnail.png", picture),
        ("/_rels/.rels", b"<Relationships/>"),
    ] {
        package.start_file(name, options).unwrap();
        package.write_all(contents).unwrap();
    }

    package.finish().unwrap().into_inner()
}

pub fn cube_package() -> Vec<u8> {
    package(
        format!("{FROM_CURA}{LONG_PRINT}").as_bytes(),
        &STANDARD.decode(IMAGE_64).unwrap(),
    )
}

async fn send(printer: &Printer, to: &str, key: &str, form: &Form) -> Reply {
    let headers = [("content-type", Form::KIND), ("x-api-key", key), STRANGER];

    printer
        .http(&format!("POST {to}"), &headers, &form.whole())
        .await
}

async fn ask(printer: &Printer, path: &str) -> Value {
    let reply = printer.get(path).await;

    assert_eq!(reply.status, 200, "{path}");

    reply.json()
}

fn key_of(printer: &Printer) -> String {
    printer.app.access().api_key().reveal().to_owned()
}

fn job_on(printer: &Printer) -> Value {
    printer.klipper().status().raw(PRINT_STATS).unwrap().clone()
}

async fn prints(printer: &Printer) {
    printer.klipper().advance(Duration::from_secs(5)).unwrap();
    printer.sees_job(JobState::Printing).await;
}

#[tokio::test]
async fn prusaslicer_tests_the_printer_and_uploads_and_prints() {
    let printer = beside_klipper().await;
    let key = key_of(&printer);
    let sent = [("x-api-key", key.as_str()), ("accept", "*/*"), STRANGER];

    let form = Form::default()
        .field("print", "true")
        .field("path", "")
        .file("cube_0.2mm_PLA.gcode", LONG_PRINT);

    let tested = printer.http("GET /api/version", &sent, b"").await;
    let uploaded = send(&printer, FILES, &key, &form).await;

    prints(&printer).await;

    assert_eq!(tested.status, 200);
    assert_eq!(
        tested.json(),
        json!({
            "server": "1.5.0",
            "api": "0.1",
            "text": format!("OctoPrint (Moonraker tiller-{})", env!("CARGO_PKG_VERSION")),
        })
    );
    assert_eq!(uploaded.status, 201);
    assert_eq!(uploaded.json()["print_started"], true);
    assert_eq!(uploaded.json()["item"]["path"], "cube_0.2mm_PLA.gcode");
    assert_eq!(
        uploaded.header("location"),
        Some(format!("{AT}files/moonraker/gcodes/cube_0.2mm_PLA.gcode").as_str())
    );
    assert_eq!(job_on(&printer)["filename"], "cube_0.2mm_PLA.gcode");
}

#[tokio::test]
async fn a_slicer_without_the_key_is_not_let_in() {
    let printer = beside_klipper().await;
    let form = Form::default()
        .field("print", "true")
        .file("a.gcode", LONG_PRINT);

    let without = printer.http("GET /api/version", &[STRANGER], b"").await;
    let wrong = printer
        .http("GET /api/version", &[("x-api-key", "wrong")], b"")
        .await;
    let uploaded = send(&printer, FILES, "", &form).await;
    let commanded = printer
        .http(
            "POST /api/printer/command",
            &[("content-type", "application/json"), STRANGER],
            br#"{"commands": ["G28"]}"#,
        )
        .await;
    let selected = printer
        .http(
            "POST /api/files/moonraker/gcodes/a.gcode",
            &[("content-type", "application/json"), STRANGER],
            br#"{"command": "select", "print": true}"#,
        )
        .await;

    for reply in [without, wrong, uploaded, commanded, selected] {
        assert_eq!(reply.status, 401);
    }

    assert_eq!(printer.names("gcodes"), Vec::<String>::new());
    assert_eq!(printer.klipper().scripts(), Vec::<String>::new());
}

#[tokio::test]
async fn cura_sends_a_package_and_asks_for_it_to_be_printed() {
    let printer = beside_klipper().await;
    let mut client = printer.connect().await;
    let key = key_of(&printer);
    let form = Form::default()
        .field("path", "from cura")
        .file("cube.ufp", cube_package());

    let settings = ask(&printer, "/api/settings").await;
    let uploaded = send(&printer, FILES, &key, &form).await;

    let location = uploaded.header("location").unwrap().to_owned();
    let folder = client.changed().await;
    let announced = client.changed().await;
    let known = client
        .ask(
            "server.files.metadata",
            json!({"filename": "from cura/cube.gcode"}),
        )
        .await["result"]
        .take();

    assert_eq!(
        settings["plugins"]["UltimakerFormatPackage"]["installed_version"],
        "0.2.2"
    );
    assert_eq!(uploaded.status, 201);
    assert_eq!(
        location,
        format!("{AT}files/moonraker/gcodes/from%20cura/cube.gcode")
    );
    assert_eq!(folder["action"], "create_dir");
    assert_eq!(announced["item"]["path"], "from cura/cube.gcode");
    assert_eq!(printer.names("gcodes/from cura"), [".thumbs", "cube.gcode"]);
    assert_eq!(known["slicer"], "Cura");
    assert_eq!(
        known["thumbnails"]
            .as_array()
            .unwrap()
            .iter()
            .map(|thumbnail| thumbnail["relative_path"].as_str().unwrap())
            .collect::<Vec<_>>(),
        [".thumbs/cube-32x32.png", ".thumbs/cube-64x64.png"]
    );
    assert_eq!(job_on(&printer)["state"], "standby");

    let end_point = location.strip_prefix("http://printer.local:7125").unwrap();
    let selected = printer
        .json(
            &format!("POST {end_point}"),
            json!({"command": "select", "print": true}),
        )
        .await;

    prints(&printer).await;

    assert_eq!((selected.status, selected.body), (204, Vec::new()));
    assert_eq!(job_on(&printer)["filename"], "from cura/cube.gcode");
}

#[tokio::test]
async fn a_package_sent_the_moonraker_way_is_a_gcode_file_and_is_printed() {
    let printer = beside_klipper().await;
    let form = Form::default()
        .file("cube.ufp", cube_package())
        .field("root", "gcodes")
        .field("path", "parts")
        .field("print", "true");

    let uploaded = printer.upload(&form).await;

    prints(&printer).await;

    let listed = ask(&printer, "/server/files/list").await;

    assert_eq!(uploaded.status, 201);
    assert_eq!(uploaded.json()["item"]["path"], "parts/cube.gcode");
    assert_eq!(uploaded.json()["print_started"], true);
    assert_eq!(listed["result"][0]["path"], "parts/cube.gcode");
    assert_eq!(listed["result"].as_array().unwrap().len(), 1);
    assert_eq!(job_on(&printer)["filename"], "parts/cube.gcode");
}

#[tokio::test]
async fn a_hostile_package_is_refused_and_leaves_nothing() {
    let printer = beside_klipper().await;
    let bomb = package(&vec![b'\n'; 20 * 1024 * 1024], b"");

    for (bytes, status) in [(b"PK not really".to_vec(), 400), (bomb, 413)] {
        let form = Form::default()
            .field("path", "")
            .field("print", "true")
            .file("cube.ufp", bytes);

        let reply = printer.upload(&form).await;

        assert_eq!(reply.status, status, "{}", reply.message());
    }

    assert_eq!(printer.names("gcodes"), Vec::<String>::new());
    assert_eq!(printer.klipper().scripts(), Vec::<String>::new());
}

#[tokio::test]
async fn the_printer_is_described_as_moonraker_describes_it_to_octoprint_clients() {
    let printer = beside_klipper().await;

    printer.put("gcodes/now.gcode", LONG_PRINT);
    timeout(
        PATIENCE,
        printer.app.firmware().watch().wait_for(|snapshot| {
            ["extruder", "heater_bed"]
                .iter()
                .all(|heater| snapshot.status.raw(heater).is_some())
        }),
    )
    .await
    .unwrap()
    .unwrap();

    let described = ask(&printer, "/api/printer").await;
    let profiles = ask(&printer, "/api/printerprofiles").await;
    let server = ask(&printer, "/api/server").await;
    let login = printer
        .json("POST /api/login", json!({"passive": true}))
        .await;
    let job = ask(&printer, "/api/job").await;
    let info = ask(&printer, "/server/info").await;

    printer.starts_to_print("now.gcode").await;

    let printing = ask(&printer, "/api/printer").await;

    assert_eq!(described["state"]["text"], "Operational");
    assert_eq!(
        described["state"]["flags"],
        json!({
            "operational": true,
            "paused": false,
            "printing": false,
            "cancelling": false,
            "pausing": false,
            "error": false,
            "ready": true,
            "closedOrError": false,
        })
    );

    for tool in ["tool0", "bed"] {
        let reading = &described["temperature"][tool];

        assert!(reading["actual"].as_f64().unwrap() > 0.0, "{tool}");
        assert_eq!(
            (&reading["offset"], &reading["target"]),
            (&json!(0), &json!(0.0))
        );
    }

    assert_eq!(profiles["profiles"]["_default"]["heatedBed"], true);
    assert_eq!(profiles["profiles"]["_default"]["heatedChamber"], false);
    assert_eq!(server, json!({"server": "1.5.0", "safemode": null}));
    assert_eq!(login.json()["name"], "_api");
    assert_eq!(
        job,
        json!({
            "job": {
                "file": {"name": null},
                "estimatedPrintTime": null,
                "filament": {"length": null},
                "user": null,
            },
            "progress": {
                "completion": null,
                "filepos": null,
                "printTime": null,
                "printTimeLeft": null,
                "printTimeOrigin": null,
            },
            "state": "Operational",
        })
    );
    assert!(
        info["result"]["components"]
            .as_array()
            .unwrap()
            .contains(&json!("octoprint_compat"))
    );
    assert_eq!(printing["state"]["text"], "Printing");
    assert_eq!(printing["state"]["flags"]["printing"], true);
}

#[tokio::test]
async fn a_printer_without_klipper_is_offline() {
    let printer = Printer::start().await;

    let described = ask(&printer, "/api/printer").await;
    let server = ask(&printer, "/api/server").await;

    assert_eq!(described["temperature"], json!({}));
    assert_eq!(described["state"]["text"], "Offline");
    assert_eq!(described["state"]["flags"]["closedOrError"], true);
    assert_eq!(server["safemode"], "settings");
}

#[tokio::test]
async fn curas_jog_runs_every_command_even_after_a_refused_one() {
    let printer = beside_klipper().await;

    let reply = printer
        .json(
            "POST /api/printer/command",
            json!({"commands": ["G91", "G0 X10 F3000", "G90"]}),
        )
        .await;

    assert_eq!((reply.status, reply.json()), (200, json!({})));
    assert_eq!(printer.klipper().scripts(), ["G91", "G0 X10 F3000", "G90"]);
}

#[tokio::test]
async fn selecting_prints_only_a_gcode_file_that_can_start() {
    let printer = beside_klipper().await;
    let select = async |path: &str, body: Value| {
        let reply = printer
            .json(&format!("POST /api/files/moonraker/{path}"), body)
            .await;

        let message = (reply.status != 204).then(|| reply.message());

        (reply.status, message)
    };
    let print = json!({"command": "select", "print": true});

    printer.put("gcodes/now.gcode", LONG_PRINT);

    let only_selected = select("gcodes/now.gcode", json!({"command": "select"})).await;
    let unknown = select("gcodes/now.gcode", json!({"command": "slice"})).await;
    let elsewhere = select("config/now.gcode", print.clone()).await;

    assert_eq!(printer.klipper().scripts(), Vec::<String>::new());

    printer.starts_to_print("now.gcode").await;

    let during_a_print = select("gcodes/now.gcode", print).await;

    assert_eq!(only_selected, (204, None));
    assert_eq!(
        unknown,
        (400, Some("Unsupported Command: slice".to_owned()))
    );
    assert_eq!(
        elsewhere,
        (
            400,
            Some("File must be located in the 'gcodes' root".to_owned())
        )
    );
    assert_eq!(during_a_print, (409, Some("Conflict".to_owned())));
    assert_eq!(printer.klipper().scripts().len(), 1);
}

async fn posted_to_job(printer: &Printer, body: Value) -> (u16, Option<String>) {
    let reply = printer.json("POST /api/job", body).await;
    let message = (reply.status != 204).then(|| reply.message());

    (reply.status, message)
}

async fn posted_while_the_print_moves(printer: &Printer, body: Value) -> (u16, Option<String>) {
    let posted = posted_to_job(printer, body);
    let moving = async {
        loop {
            printer.klipper().advance(Duration::from_secs(1)).unwrap();
            sleep(Duration::from_millis(5)).await;
        }
    };

    let answer = tokio::select! {
        answer = posted => answer,
        () = moving => unreachable!(),
    };

    printer.klipper().advance(Duration::from_secs(1)).unwrap();

    answer
}

async fn prints_for_long(printer: &Printer) {
    let moves = "G1 X200 F300\nG1 X0\n".repeat(20);

    printer.put("gcodes/now.gcode", format!("G28\n{moves}"));
    printer.starts_to_print("now.gcode").await;
}

#[tokio::test]
async fn curas_monitor_pauses_resumes_and_cancels_a_print() {
    let printer = beside_klipper().await;
    let done = (204, None);
    let pause_button = json!({"command": "pause"});

    prints_for_long(&printer).await;

    let paused = posted_while_the_print_moves(&printer, pause_button.clone()).await;

    printer.sees_job(JobState::Paused).await;

    let resumed = posted_while_the_print_moves(&printer, pause_button).await;

    printer.sees_job(JobState::Printing).await;

    let cancelled = posted_while_the_print_moves(&printer, json!({"command": "cancel"})).await;

    printer.sees_job(JobState::Cancelled).await;

    assert_eq!(
        [paused, resumed, cancelled],
        [done.clone(), done.clone(), done]
    );
}

#[tokio::test]
async fn a_pause_with_an_action_does_that_action_and_toggle_goes_both_ways() {
    let printer = beside_klipper().await;
    let pause = |action: &str| json!({"command": "pause", "action": action});

    prints_for_long(&printer).await;

    for (action, state) in [
        ("toggle", JobState::Paused),
        ("toggle", JobState::Printing),
        ("pause", JobState::Paused),
        ("pause", JobState::Paused),
        ("resume", JobState::Printing),
    ] {
        let answer = posted_while_the_print_moves(&printer, pause(action)).await;

        assert_eq!(answer, (204, None), "{action}");

        printer.sees_job(state).await;
    }

    let unknown = posted_to_job(&printer, pause("sideways")).await;

    assert_eq!(
        unknown,
        (400, Some("Unsupported Command: sideways".to_owned()))
    );
}

#[tokio::test]
async fn with_nothing_printing_a_job_command_is_a_conflict_and_nothing_is_started() {
    let printer = beside_klipper().await;
    let idle = (
        409,
        Some("the printer is neither printing nor paused".to_owned()),
    );

    printer.put("gcodes/now.gcode", LONG_PRINT);

    for body in [
        json!({"command": "pause"}),
        json!({"command": "pause", "action": "pause"}),
        json!({"command": "pause", "action": "resume"}),
        json!({"command": "cancel"}),
    ] {
        assert_eq!(posted_to_job(&printer, body.clone()).await, idle, "{body}");
    }

    for command in ["start", "restart"] {
        let unsupported = (400, Some(format!("Unsupported Command: {command}")));

        assert_eq!(
            posted_to_job(&printer, json!({"command": command})).await,
            unsupported
        );
    }

    assert_eq!(printer.klipper().scripts(), Vec::<String>::new());
    assert_eq!(job_on(&printer)["state"], "standby");
}

#[tokio::test]
async fn klippers_refusal_of_a_job_command_reaches_the_caller() {
    let printer = beside_klipper().await;
    let pause_button = json!({"command": "pause"});

    prints_for_long(&printer).await;
    posted_while_the_print_moves(&printer, pause_button.clone()).await;
    printer.sees_job(JobState::Paused).await;

    let moved_and_let_go = printer
        .json(
            "POST /printer/gcode/script",
            json!({"script": "G1 X100 F6000\nM84"}),
        )
        .await;
    let refused = posted_while_the_print_moves(&printer, pause_button).await;

    assert_eq!(moved_and_let_go.status, 200);
    assert_eq!(refused.0, 400);
    assert!(
        refused.1.as_ref().unwrap().contains("Must home"),
        "{refused:?}"
    );
    assert_eq!(job_on(&printer)["state"], "paused");
}

#[tokio::test]
async fn a_stranger_cannot_steer_a_print_even_where_logins_are_forced() {
    let mut forced = Config::default();

    forced.access.force_logins = true;

    let printer =
        Printer::start_beside_klipper_configured(no_computer(), Limits::default(), forced).await;
    let kind = ("content-type", "application/json");

    let created = printer
        .json(
            "POST /access/user",
            json!({"username": "ada", "password": "correct horse"}),
        )
        .await;

    assert_eq!(created.status, 200, "{}", created.message());

    for headers in [[kind, STRANGER].as_slice(), [kind].as_slice()] {
        for body in [r#"{"command": "cancel"}"#, "not json"] {
            let reply = printer
                .http("POST /api/job", headers, body.as_bytes())
                .await;

            assert_eq!(reply.status, 401, "{body}");
        }
    }

    assert_eq!(printer.klipper().scripts(), Vec::<String>::new());
}

#[tokio::test]
async fn currentuser_answers_with_moonrakers_api_user_shape() {
    let printer = beside_klipper().await;
    let expected = json!({
        "_is_external_client": false,
        "_login_mechanism": "apikey",
        "name": "_api",
        "active": true,
        "user": true,
        "admin": true,
        "apikey": null,
        "permissions": [],
        "groups": ["admins", "users"],
    });

    let current = ask(&printer, "/api/currentuser").await;
    let login = printer
        .json("POST /api/login", json!({"passive": true}))
        .await;

    assert_eq!(current, expected);
    assert_eq!((login.status, login.json()), (200, expected));
}

#[tokio::test]
async fn currentuser_refuses_a_caller_who_is_not_let_in_just_as_login_does() {
    let printer = beside_klipper().await;
    let json_kind = ("content-type", "application/json");

    for headers in [[STRANGER].as_slice(), [("x-api-key", "wrong")].as_slice()] {
        let mut login_headers = headers.to_vec();

        login_headers.push(json_kind);

        let current = printer.http("GET /api/currentuser", headers, b"").await;
        let login = printer
            .http("POST /api/login", &login_headers, br#"{"passive": true}"#)
            .await;

        assert_eq!(current.status, 401);
        assert_eq!(
            (current.status, current.json()),
            (login.status, login.json())
        );
    }

    let mut forced = Config::default();

    forced.access.force_logins = true;

    let guarded =
        Printer::start_beside_klipper_configured(no_computer(), Limits::default(), forced).await;

    let created = guarded
        .json(
            "POST /access/user",
            json!({"username": "ada", "password": "correct horse"}),
        )
        .await;

    assert_eq!(created.status, 200, "{}", created.message());

    let current = guarded.http("GET /api/currentuser", &[], b"").await;
    let login = guarded
        .http("POST /api/login", &[json_kind], br#"{"passive": true}"#)
        .await;

    assert_eq!(current.status, 401);
    assert_eq!(
        (current.status, current.json()),
        (login.status, login.json())
    );
}
