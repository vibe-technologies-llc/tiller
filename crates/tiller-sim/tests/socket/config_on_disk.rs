use std::{fs, path::Path};

use serde_json::{Value, json};
use tiller_protocol::KlippyState;
use tiller_sim::Arrival;

use crate::client::{Bench, Client};

async fn started_with(bench: &Bench, folder: &Path) -> Client {
    bench
        .simulator
        .read_config(folder.join("printer.cfg"))
        .unwrap();
    bench.simulator.vanish().unwrap();
    bench.simulator.come_back(Arrival::Ready).unwrap();

    bench.connect().await
}

async fn info(client: &mut Client) -> Value {
    client.call("info", json!({})).await.unwrap()
}

#[tokio::test]
async fn a_configuration_on_the_disk_brings_its_macros_and_no_section_it_lacks() {
    let bench = Bench::ready();
    let folder = tempfile::tempdir().unwrap();
    let main = folder.path().join("printer.cfg");

    fs::create_dir(folder.path().join("more")).unwrap();
    fs::write(&main, "[include more/*.cfg]\n[printer]\n[pause_resume]\n").unwrap();
    fs::write(
        folder.path().join("more/a.cfg"),
        "[gcode_macro PRIME] # mine\nvariable_length: 30\ngcode:\n  G28\n",
    )
    .unwrap();

    let mut client = started_with(&bench, folder.path()).await;

    let info = info(&mut client).await;
    let status = bench.simulator.status();
    let settings = &status.raw("configfile").unwrap()["settings"];

    assert_eq!(info["config_file"], json!(main));
    assert_eq!(status.raw("gcode_macro PRIME").unwrap()["length"], 30);
    assert!(settings.get("pause_resume").is_some());

    for absent in ["virtual_sdcard", "display_status", "exclude_object"] {
        assert_eq!(status.raw(absent), None);
        assert_eq!(settings.get(absent), None);
    }

    assert_eq!(status.raw("print_stats"), None);
}

#[tokio::test]
async fn a_configuration_klipper_would_refuse_keeps_it_from_starting() {
    let twice = "[gcode_macro A]\ngcode:\n  G28\n[gcode_macro a]\ngcode:\n  G28\n";

    for (config, words) in [
        ("[include gone.cfg]\n", "does not exist"),
        ("[include printer.cfg]\n", "Recursive include"),
        (twice, "gcode command A already registered"),
    ] {
        let bench = Bench::ready();
        let folder = tempfile::tempdir().unwrap();

        fs::write(folder.path().join("printer.cfg"), config).unwrap();

        let mut client = started_with(&bench, folder.path()).await;

        let info = info(&mut client).await;

        assert_eq!(info["state"], json!(KlippyState::Error));
        assert!(
            info["state_message"].as_str().unwrap().contains(words),
            "{info}"
        );
    }
}
