use std::{fs, os::unix::fs::symlink};

use serde_json::{Value, json};
use tempfile::TempDir;

use crate::files::printer::{Form, Printer};

const MAINSAIL: &str = "[virtual_sdcard]\npath: ~/printer_data/gcodes\n";

fn with_mainsail_installed() -> TempDir {
    let home = tempfile::tempdir().unwrap();
    let beside = home.path().join("mainsail-config");
    let config = home.path().join("data/config");

    fs::create_dir_all(&beside).unwrap();
    fs::create_dir_all(&config).unwrap();
    fs::write(beside.join("client.cfg"), MAINSAIL).unwrap();
    symlink("client.cfg", beside.join("mainsail.cfg")).unwrap();
    symlink(beside.join("mainsail.cfg"), config.join("mainsail.cfg")).unwrap();

    home
}

async fn permissions_of_the_link(printer: &Printer) -> Value {
    let listing = printer.get("/server/files/directory?path=config").await;

    listing.json()["result"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|file| file["filename"] == "mainsail.cfg")
        .unwrap()["permissions"]
        .clone()
}

#[tokio::test]
async fn a_linked_mainsail_cfg_is_served_read_only_once_its_folder_is_listed() {
    let home = with_mainsail_installed();
    let printer = Printer::start_following_links_into(home, &["mainsail-config"]).await;

    let read = printer.get("/server/files/config/mainsail.cfg").await;
    let shown = permissions_of_the_link(&printer).await;
    let roots = printer.get("/server/files/roots").await.json();
    let info = printer.get("/server/info").await.json();
    let saved = printer
        .upload(
            &Form::default()
                .field("root", "config")
                .file("mainsail.cfg", "[mcu]"),
        )
        .await;

    let names = roots["result"]
        .as_array()
        .unwrap()
        .iter()
        .map(|root| root["name"].as_str().unwrap())
        .collect::<Vec<_>>();
    let target = fs::read_to_string(printer.home.path().join("mainsail-config/client.cfg"));

    assert_eq!((read.status, read.body), (200, MAINSAIL.into()));
    assert_eq!(shown, "r");
    assert_eq!(
        names,
        [
            "gcodes",
            "config",
            "logs",
            "timelapse",
            "timelapse_frames",
            "config_examples",
            "docs"
        ]
    );
    assert_eq!(info["result"]["warnings"], json!([]));
    assert_eq!(saved.status, 400);
    assert_eq!(saved.message(), "Destination path is read-only: config");
    assert_eq!(target.unwrap(), MAINSAIL);
}

#[tokio::test]
async fn a_linked_mainsail_cfg_is_refused_with_the_name_of_the_setting_until_it_is_listed() {
    let printer = Printer::start_following_links_into(with_mainsail_installed(), &[]).await;

    let refused = printer.get("/server/files/config/mainsail.cfg").await;
    let shown = permissions_of_the_link(&printer).await;

    assert_eq!(refused.status, 403);
    assert_eq!(
        refused.message(),
        "the link config/mainsail.cfg leads out of the folders served here, and into none that `[files] linked` in tiller.toml lists"
    );
    assert_eq!(shown, "");
}

#[tokio::test]
async fn a_listed_folder_that_is_not_there_is_a_warning() {
    let printer = Printer::start_following_links_into(with_mainsail_installed(), &["kamp"]).await;

    let info = printer.get("/server/info").await.json();
    let warnings = info["result"]["warnings"].as_array().unwrap();

    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].as_str().unwrap().contains("/kamp"));
}
