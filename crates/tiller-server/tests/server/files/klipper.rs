use std::{fs, path::Path};

use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_server::Limits;
use tiller_sim::{Arrival, Installation};
use tokio::time::{sleep, timeout};

use crate::files::printer::{Client, PATIENCE, Printer, no_computer};

const OUR_OWN: [&str; 5] = ["gcodes", "config", "logs", "timelapse", "timelapse_frames"];
const WITH_KLIPPERS: [&str; 7] = [
    "gcodes",
    "config",
    "logs",
    "timelapse",
    "timelapse_frames",
    "config_examples",
    "docs",
];

fn install(folder: &Path, name: &str) {
    for (path, text) in [
        ("klippy/klippy.py", "import sys"),
        ("docs/Features.md", name),
        ("config/example.cfg", name),
    ] {
        let path = folder.join(path);

        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}

pub fn installed_at(home: &TempDir, folder: &str, log: &str) -> Installation {
    let klipper_path = home.path().join(folder);
    let log_file = home.path().join(log);

    install(&klipper_path, folder);
    fs::create_dir_all(log_file.parent().unwrap()).unwrap();
    fs::write(&log_file, log).unwrap();

    Installation {
        klipper_path,
        log_file,
    }
}

async fn unconfigured_in(home: TempDir) -> Printer {
    unconfigured_within(home, Limits::default()).await
}

pub async fn unconfigured_within(home: TempDir, limits: Limits) -> Printer {
    fs::create_dir_all(home.path().join("data/logs")).unwrap();

    Printer::start_on(no_computer(), home, None, limits).await
}

async fn unconfigured() -> Printer {
    unconfigured_in(tempfile::tempdir().unwrap()).await
}

async fn next_root(client: &mut Client) -> Value {
    loop {
        let message = client.receive().await;

        if message["method"] == "notify_filelist_changed" {
            return message["params"][0].clone();
        }
    }
}

async fn text(printer: &Printer, path: &str) -> (u16, String) {
    let reply = printer.get(&format!("/server/files/{path}")).await;

    (reply.status, String::from_utf8(reply.body).unwrap())
}

async fn root_names(client: &mut Client) -> Value {
    client.ask("server.info", json!({})).await["result"]["registered_directories"].take()
}

pub async fn until_served(printer: &Printer, path: &str, wanted: &str) {
    let served = async {
        while text(printer, path).await != (200, wanted.to_owned()) {
            sleep(std::time::Duration::from_millis(5)).await;
        }
    };

    timeout(PATIENCE, served).await.unwrap();
}

pub async fn until_remembered(printer: &Printer) {
    let kept = async {
        while printer
            .get("/server/database/item?namespace=tiller&key=klipper")
            .await
            .status
            != 200
        {
            sleep(std::time::Duration::from_millis(5)).await;
        }
    };

    timeout(PATIENCE, kept).await.unwrap();
}

#[tokio::test]
async fn an_installation_elsewhere_is_served_with_nothing_configured() {
    let mut printer = unconfigured().await;

    let mut client = printer.connect().await;

    let before = root_names(&mut client).await;
    let installation = installed_at(&printer.home, "data/config/firmware", "elsewhere/voron.log");

    printer.klipper_arrives(installation);

    let announced = [next_root(&mut client).await, next_root(&mut client).await];

    assert_eq!(before, json!(OUR_OWN));
    assert_eq!(root_names(&mut client).await, json!(WITH_KLIPPERS));

    for (change, name) in announced.iter().zip(["config_examples", "docs"]) {
        assert_eq!(change["action"], "root_update");
        assert_eq!(change["item"]["root"], name);
        assert_eq!(change["item"]["permissions"], "r");
    }

    for path in ["docs/Features.md", "config_examples/example.cfg"] {
        assert_eq!(
            text(&printer, path).await,
            (200, "data/config/firmware".to_owned())
        );
    }

    let source = "config/firmware/klippy/klippy.py";
    let deleted = printer
        .http(&format!("DELETE /server/files/{source}"), &[], b"")
        .await;

    assert_eq!(text(&printer, source).await.0, 403);
    assert_eq!(deleted.status, 403);
    assert_eq!(printer.text(source), "import sys");

    until_served(&printer, "klippy.log", "elsewhere/voron.log").await;
}

#[tokio::test]
async fn another_folder_named_after_a_restart_takes_the_place_of_the_first() {
    let mut printer = unconfigured().await;

    let first = installed_at(&printer.home, "one", "one.log");
    let second = installed_at(&printer.home, "two", "two.log");

    printer.klipper_arrives(first);
    until_served(&printer, "docs/Features.md", "one").await;

    printer.klipper().vanish().unwrap();
    printer.klipper().install(second).unwrap();

    assert_eq!(text(&printer, "docs/Features.md").await.1, "one");

    printer.klipper().come_back(Arrival::Ready).unwrap();
    until_served(&printer, "docs/Features.md", "two").await;
    until_served(&printer, "klippy.log", "two.log").await;
}

#[tokio::test]
async fn a_change_in_the_folder_klipper_moved_out_of_is_announced() {
    let mut printer = unconfigured().await;

    let first = installed_at(&printer.home, "data/config/firmware", "one.log");
    let second = installed_at(&printer.home, "two", "two.log");

    printer.klipper_arrives(first);
    until_served(&printer, "docs/Features.md", "data/config/firmware").await;

    printer.klipper().vanish().unwrap();
    printer.klipper().install(second).unwrap();
    printer.klipper().come_back(Arrival::Ready).unwrap();
    until_served(&printer, "docs/Features.md", "two").await;

    let mut client = printer.connect().await;

    printer.put("config/firmware/klippy/klippy.py", "edited");

    let change = loop {
        let change = next_root(&mut client).await;

        if change["action"] != "root_update" {
            break change;
        }
    };

    assert_eq!(change["action"], "modify_file");
    assert_eq!(change["item"]["path"], "firmware/klippy/klippy.py");
}

#[tokio::test]
async fn what_klipper_named_is_remembered_while_it_is_away() {
    let mut printer = unconfigured().await;

    let installation = installed_at(&printer.home, "data/config/firmware", "voron.log");

    printer.klipper_arrives(installation);
    until_served(&printer, "klippy.log", "voron.log").await;

    until_remembered(&printer).await;

    let again = unconfigured_in(printer.stopped().await).await;

    assert_eq!(
        text(&again, "docs/Features.md").await,
        (200, "data/config/firmware".to_owned())
    );
    assert_eq!(
        text(&again, "klippy.log").await,
        (200, "voron.log".to_owned())
    );
    assert_eq!(
        text(&again, "config/firmware/klippy/klippy.py").await.0,
        403
    );
}

#[tokio::test]
async fn the_folder_the_owner_configured_wins_over_the_one_klipper_names() {
    let home = tempfile::tempdir().unwrap();
    let configured = home.path().join("mine");

    install(&configured, "mine");
    fs::create_dir_all(home.path().join("data/logs")).unwrap();

    let limits = Limits::default();
    let mut printer = Printer::start_on(no_computer(), home, Some(configured), limits).await;

    let installation = installed_at(&printer.home, "theirs", "theirs.log");

    printer.klipper_arrives(installation);
    until_served(&printer, "klippy.log", "theirs.log").await;

    assert_eq!(text(&printer, "docs/Features.md").await.1, "mine");
}

#[tokio::test]
async fn until_klipper_says_otherwise_it_is_taken_to_be_at_home() {
    let home = tempfile::tempdir().unwrap();
    let host = no_computer().with_home(home.path().to_owned());

    install(&home.path().join("klipper"), "at home");
    fs::create_dir_all(home.path().join("data/logs")).unwrap();

    let mut printer = Printer::start_on(host, home, None, Limits::default()).await;

    let before = text(&printer, "docs/Features.md").await.1;
    let mut installation = installed_at(&printer.home, "opt/klipper", "klippy.log");

    installation.klipper_path = printer.home.path().to_owned();
    install(printer.home.path(), "the whole home");

    printer.klipper_arrives(installation);
    until_served(&printer, "klippy.log", "klippy.log").await;

    assert_eq!(before, "at home");
    assert_eq!(text(&printer, "docs/Features.md").await.1, "at home");
}
