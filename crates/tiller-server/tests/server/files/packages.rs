use std::{fs, time::Duration};

use serde_json::{Value, json};
use tiller_files::LEFT_FREE;
use tiller_protocol::objects::JobState;
use tiller_server::Limits;

use crate::files::{
    octoprint::cube_package,
    printer::{Client, LONG_PRINT, Printer},
};

const AN_HOUR: Duration = Duration::from_hours(1);
const NOT_A_PACKAGE: &str = "PK not really";

type Told = (String, String, Option<String>);

fn change_in(message: &Value) -> Option<Told> {
    let change = &message["params"][0];

    if message["method"] != "notify_filelist_changed" || change["action"] == "root_update" {
        return None;
    }

    let at = |item: &Value| {
        Some(format!(
            "{}/{}",
            item["root"].as_str()?,
            item["path"].as_str()?
        ))
    };

    Some((
        change["action"].as_str().unwrap().to_owned(),
        at(&change["item"]).unwrap(),
        at(&change["source_item"]),
    ))
}

async fn next_change(client: &mut Client) -> Told {
    loop {
        if let Some(change) = change_in(&client.receive().await) {
            return change;
        }
    }
}

async fn changes_until(client: &mut Client, last: &Told) -> Vec<Told> {
    let mut changes = Vec::new();

    while changes.last() != Some(last) {
        changes.push(next_change(client).await);
    }

    changes
}

async fn changes_of_a_call_until(
    client: &mut Client,
    method: &str,
    params: Value,
    last: &Told,
) -> Vec<Told> {
    let id = client.send(&format!("server.files.{method}"), params).await;

    let mut is_answered = false;
    let mut changes = Vec::new();

    while !is_answered || !changes.contains(last) {
        let message = client.receive().await;

        if message["id"] == id {
            assert!(message["error"].is_null(), "{message}");

            is_answered = true;
        }

        changes.extend(change_in(&message));
    }

    changes
}

fn told(action: &str, path: &str, source: Option<&str>) -> Told {
    (
        action.to_owned(),
        path.to_owned(),
        source.map(str::to_owned),
    )
}

async fn until_the_packages_there_were_tried(printer: &Printer, client: &mut Client) {
    printer.put("elsewhere/later/later.gcode", LONG_PRINT);
    fs::rename(printer.at("elsewhere/later"), printer.at("gcodes/later")).unwrap();

    while client.receive().await["params"][0]["action"] != "root_update" {}
}

async fn slicer_of(client: &mut Client, name: &str) -> Value {
    client
        .ask("server.files.metadata", json!({"filename": name}))
        .await["result"]["slicer"]
        .take()
}

async fn listed(printer: &Printer) -> Vec<String> {
    printer.get("/server/files/list").await.json()["result"]
        .as_array()
        .unwrap()
        .iter()
        .map(|file| file["path"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn a_package_copied_moved_or_written_into_the_gcodes_is_listed_as_gcode() {
    let printer = Printer::start().await;
    let mut client = printer.connect().await;

    printer.put("elsewhere/cube.ufp", cube_package());
    fs::rename(printer.at("elsewhere/cube.ufp"), printer.at("config/a.ufp")).unwrap();

    assert_eq!(
        next_change(&mut client).await,
        told("create_file", "config/a.ufp", None)
    );

    let copied = told(
        "move_file",
        "gcodes/copied.gcode",
        Some("gcodes/copied.ufp"),
    );
    let moved = told("move_file", "gcodes/moved.gcode", Some("gcodes/moved.ufp"));

    let by_the_copy = changes_of_a_call_until(
        &mut client,
        "copy",
        json!({"source": "config/a.ufp", "dest": "gcodes/copied.ufp"}),
        &copied,
    )
    .await;
    let by_the_move = changes_of_a_call_until(
        &mut client,
        "move",
        json!({"source": "config/a.ufp", "dest": "gcodes/moved.ufp"}),
        &moved,
    )
    .await;

    printer.put("gcodes/written.ufp", cube_package());

    let written = [
        next_change(&mut client).await,
        next_change(&mut client).await,
    ];

    assert_eq!(
        by_the_copy,
        [told("create_file", "gcodes/copied.ufp", None), copied]
    );
    assert_eq!(
        by_the_move,
        [
            told("move_file", "gcodes/moved.ufp", Some("config/a.ufp")),
            moved
        ]
    );
    assert_eq!(
        written,
        [
            told("create_file", "gcodes/written.ufp", None),
            told(
                "move_file",
                "gcodes/written.gcode",
                Some("gcodes/written.ufp")
            ),
        ]
    );
    assert_eq!(
        listed(&printer).await,
        ["copied.gcode", "moved.gcode", "written.gcode"]
    );

    for name in ["copied.gcode", "moved.gcode", "written.gcode"] {
        assert_eq!(slicer_of(&mut client, name).await, "Cura", "{name}");
    }
}

#[tokio::test]
async fn packages_in_a_folder_that_arrives_and_those_there_at_the_start_are_unpacked() {
    let home = tempfile::tempdir().unwrap();

    fs::create_dir_all(home.path().join("data/gcodes")).unwrap();
    fs::write(home.path().join("data/gcodes/early.ufp"), cube_package()).unwrap();

    let printer = Printer::start_in(home, Limits::default()).await;
    let mut client = printer.connect().await;

    let at_the_start = listed(&printer).await;

    printer.put("elsewhere/parts/cube.ufp", cube_package());
    fs::rename(printer.at("elsewhere/parts"), printer.at("gcodes/parts")).unwrap();

    let changes = [
        next_change(&mut client).await,
        next_change(&mut client).await,
    ];

    assert_eq!(at_the_start, ["early.gcode"]);
    assert_eq!(
        changes,
        [
            told("create_dir", "gcodes/parts", None),
            told(
                "move_file",
                "gcodes/parts/cube.gcode",
                Some("gcodes/parts/cube.ufp")
            ),
        ]
    );
    assert_eq!(slicer_of(&mut client, "early.gcode").await, "Cura");
}

#[tokio::test]
async fn a_package_that_is_refused_stays_listed_and_a_whole_one_in_its_place_is_unpacked() {
    let printer = Printer::start().await;
    let mut client = printer.connect().await;

    printer.put("gcodes/cube.ufp", NOT_A_PACKAGE);

    let arrived = next_change(&mut client).await;

    printer.put("gcodes/other.ufp", cube_package());

    let others = [
        next_change(&mut client).await,
        next_change(&mut client).await,
    ];

    assert_eq!(arrived, told("create_file", "gcodes/cube.ufp", None));
    assert_eq!(others[0], told("create_file", "gcodes/other.ufp", None));
    assert_eq!(others[1].1, "gcodes/other.gcode");
    assert_eq!(listed(&printer).await, ["cube.ufp", "other.gcode"]);
    assert_eq!(printer.text("gcodes/cube.ufp"), NOT_A_PACKAGE);

    printer.put("gcodes/cube.ufp", cube_package());

    let changes = [
        next_change(&mut client).await,
        next_change(&mut client).await,
    ];

    assert_eq!(
        changes,
        [
            told("modify_file", "gcodes/cube.ufp", None),
            told("move_file", "gcodes/cube.gcode", Some("gcodes/cube.ufp")),
        ]
    );
}

#[tokio::test]
async fn a_package_that_arrives_does_not_replace_the_file_being_printed() {
    let printer = Printer::start_beside_klipper(Limits::default()).await;

    printer.put("gcodes/now.gcode", LONG_PRINT);
    printer.starts_to_print("now.gcode").await;

    let mut client = printer.connect().await;

    printer.put("config/now.ufp", cube_package());
    changes_of_a_call_until(
        &mut client,
        "copy",
        json!({"source": "config/now.ufp", "dest": "gcodes/now.ufp"}),
        &told("create_file", "gcodes/now.ufp", None),
    )
    .await;
    changes_of_a_call_until(
        &mut client,
        "copy",
        json!({"source": "config/now.ufp", "dest": "gcodes/other.ufp"}),
        &told("move_file", "gcodes/other.gcode", Some("gcodes/other.ufp")),
    )
    .await;

    assert_eq!(printer.text("gcodes/now.gcode"), LONG_PRINT);
    assert!(listed(&printer).await.iter().any(|name| name == "now.ufp"));
}

#[tokio::test]
async fn a_package_for_the_file_being_printed_is_unpacked_once_the_print_is_over() {
    let printer = Printer::start_beside_klipper(Limits {
        look_for_a_print_every: Duration::from_millis(5),
        ..Limits::default()
    })
    .await;

    printer.put("gcodes/now.gcode", LONG_PRINT);
    printer.starts_to_print("now.gcode").await;

    let mut client = printer.connect().await;

    printer.put("config/now.ufp", cube_package());

    for name in ["now.ufp", "other.ufp"] {
        changes_of_a_call_until(
            &mut client,
            "copy",
            json!({"source": "config/now.ufp", "dest": format!("gcodes/{name}")}),
            &told("create_file", &format!("gcodes/{name}"), None),
        )
        .await;
    }

    let during = loop {
        let names = listed(&printer).await;

        if names.iter().any(|name| name == "other.gcode") {
            break names;
        }
    };

    printer.klipper().advance(AN_HOUR).unwrap();
    printer.sees_job(JobState::Complete).await;

    let unpacked = told("move_file", "gcodes/now.gcode", Some("gcodes/now.ufp"));

    changes_until(&mut client, &unpacked).await;

    assert!(during.iter().any(|name| name == "now.ufp"));
    assert_eq!(listed(&printer).await, ["now.gcode", "other.gcode"]);
    assert_eq!(slicer_of(&mut client, "now.gcode").await, "Cura");
}

#[tokio::test]
async fn a_package_a_full_disk_kept_packed_is_unpacked_once_there_is_room_though_nobody_asks() {
    let printer = Printer::start_with(Limits {
        left_free_on_disk: u64::MAX,
        save_again_after: Duration::from_millis(10),
        ..Limits::default()
    })
    .await;
    let mut client = printer.connect().await;

    for (name, bytes) in [
        ("cube.ufp", cube_package()),
        ("damaged.ufp", NOT_A_PACKAGE.into()),
    ] {
        printer.put(&format!("gcodes/{name}"), bytes);
        changes_until(
            &mut client,
            &told("create_file", &format!("gcodes/{name}"), None),
        )
        .await;
    }

    until_the_packages_there_were_tried(&printer, &mut client).await;

    let while_full = listed(&printer).await;

    printer.app.files().all().leave_free(LEFT_FREE);

    let with_room = next_change(&mut client).await;

    assert_eq!(while_full, ["cube.ufp", "damaged.ufp", "later/later.gcode"]);
    assert_eq!(
        with_room,
        told("move_file", "gcodes/cube.gcode", Some("gcodes/cube.ufp"))
    );
    assert_eq!(
        listed(&printer).await,
        ["cube.gcode", "damaged.ufp", "later/later.gcode"]
    );
    assert_eq!(printer.text("gcodes/damaged.ufp"), NOT_A_PACKAGE);
    assert_eq!(slicer_of(&mut client, "cube.gcode").await, "Cura");
}
