use std::fmt::Write;

use serde_json::json;
use tiller_protocol::{
    StatusTree,
    objects::{
        DISPLAY_STATUS, DisplayStatus, JobState, PRINT_STATS, PrintStats, VIRTUAL_SDCARD,
        VirtualSdcard,
    },
};

use crate::client::{Bench, Client};

fn job(status: &StatusTree) -> PrintStats {
    status.read(PRINT_STATS).unwrap()
}

fn is(state: JobState) -> impl Fn(&StatusTree) -> bool {
    move |status| job(status).state == state
}

fn cube(layers: u32) -> String {
    let mut gcode = format!(
        "; a cube\n\
         SET_PRINT_STATS_INFO TOTAL_LAYER={layers}\n\
         START_PRINT BED_TEMP=60 EXTRUDER_TEMP=200\n\
         EXCLUDE_OBJECT_DEFINE NAME=cube_a CENTER=50,50 POLYGON=[[40,40],[60,40],[60,60],[40,60]]\n\
         EXCLUDE_OBJECT_DEFINE NAME=cube_b CENTER=150,50\n\
         G90\n\
         M83\n"
    );

    for layer in 1..=layers {
        let z = f64::from(layer) * 0.2;

        write!(
            gcode,
            "SET_PRINT_STATS_INFO CURRENT_LAYER={layer}\nG1 Z{z:.1} F900\n"
        )
        .unwrap();

        for (name, x) in [("cube_a", 40), ("cube_b", 140)] {
            write!(
                gcode,
                "EXCLUDE_OBJECT_START NAME={name}\n\
                 G0 X{x} Y40 F9000\n\
                 G1 X{} E1 F1800\n\
                 G1 Y60 E1\n\
                 G1 X{x} E1\n\
                 G1 Y40 E1\n\
                 EXCLUDE_OBJECT_END NAME={name}\n",
                x + 20
            )
            .unwrap();
        }
    }

    gcode.push_str("END_PRINT\n");
    gcode
}

async fn start(bench: &Bench, layers: u32) -> Client {
    let mut client = bench.connect().await;

    bench.write_gcode("parts/Cube.gcode", &cube(layers));
    client
        .script("SDCARD_PRINT_FILE FILENAME=\"parts/cube.gcode\"")
        .await
        .unwrap();
    client
}

#[tokio::test]
async fn a_file_is_printed_to_the_end() {
    let bench = Bench::ready();
    let mut client = start(&bench, 10).await;

    client
        .call("gcode/subscribe_output", json!({}))
        .await
        .unwrap();

    let heating = job(&bench.simulator.status());

    assert_eq!(heating.state, JobState::Printing);
    assert_eq!(heating.filename, "parts/cube.gcode");
    assert_eq!(heating.info.total_layer, Some(10));

    bench.advance_until(300, |status| job(status).info.current_layer == Some(5));

    let status = bench.simulator.status();
    let halfway = job(&status);
    let card: VirtualSdcard = status.read(VIRTUAL_SDCARD).unwrap();
    let display: DisplayStatus = status.read(DISPLAY_STATUS).unwrap();

    assert!(card.is_active);
    assert!(card.file_path.unwrap().ends_with("gcodes/parts/Cube.gcode"));
    assert!((0.3..0.7).contains(&card.progress));
    assert_eq!(display.progress, card.progress);
    assert!(halfway.print_duration > 0.0);
    assert!(halfway.print_duration < halfway.total_duration);

    bench.advance_until(300, is(JobState::Complete));

    let status = bench.simulator.status();
    let finished = job(&status);
    let card: VirtualSdcard = status.read(VIRTUAL_SDCARD).unwrap();
    let output = client.output().await;

    assert_eq!(finished.filament_used, 80.0);
    assert_eq!(finished.info.current_layer, Some(10));
    assert_eq!(card.progress, 1.0);
    assert_eq!(card.file_path, None);
    assert!(!card.is_active);
    assert_eq!(status.raw("extruder").unwrap()["target"], 0.0);
    assert!(output.contains(&"Done printing file".to_owned()));

    bench.advance(60.0);

    assert_eq!(
        job(&bench.simulator.status()).total_duration,
        finished.total_duration
    );
}

#[tokio::test]
async fn a_pause_holds_the_print_and_a_resume_takes_it_up_again() {
    let bench = Bench::ready();
    let mut client = start(&bench, 10).await;

    bench.advance_until(300, |status| job(status).info.current_layer == Some(3));

    let pause = client.send("pause_resume/pause", json!({})).await;

    bench.advance(5.0);
    client.reply(pause).await.unwrap();

    let paused = bench.simulator.status();

    assert_eq!(job(&paused).state, JobState::Paused);
    assert_eq!(
        paused.raw("pause_resume").unwrap(),
        &json!({"is_paused": true})
    );

    client.run("G1 X10 Y200 F9000").await;
    bench.advance(60.0);

    let later = bench.simulator.status();

    assert_eq!(later.raw(VIRTUAL_SDCARD), paused.raw(VIRTUAL_SDCARD));
    assert_eq!(job(&later).print_duration, job(&paused).print_duration);
    assert!(job(&later).total_duration > job(&paused).total_duration + 59.0);

    let resume = client.send("pause_resume/resume", json!({})).await;

    bench.advance_until(300, is(JobState::Complete));
    client.reply(resume).await.unwrap();

    assert_eq!(job(&bench.simulator.status()).filament_used, 80.0);
}

#[tokio::test]
async fn a_cancelled_print_is_over_and_the_next_one_may_start() {
    let bench = Bench::ready();
    let mut client = start(&bench, 10).await;

    bench.advance_until(300, |status| job(status).info.current_layer == Some(2));

    let cancel = client.send("pause_resume/cancel", json!({})).await;

    bench.advance(5.0);
    client.reply(cancel).await.unwrap();

    let status = bench.simulator.status();

    assert_eq!(job(&status).state, JobState::Cancelled);
    assert_eq!(
        status.raw(VIRTUAL_SDCARD).unwrap(),
        &json!({
            "file_path": null,
            "progress": 0.0,
            "is_active": false,
            "file_position": 0,
            "file_size": 0
        })
    );

    client
        .script("SDCARD_PRINT_FILE FILENAME=parts/cube.gcode")
        .await
        .unwrap();

    assert_eq!(job(&bench.simulator.status()).state, JobState::Printing);
}

#[tokio::test]
async fn an_excluded_object_is_skipped_and_the_others_are_printed() {
    let bench = Bench::ready();
    let mut client = start(&bench, 4).await;

    bench.advance_until(300, |status| job(status).info.current_layer == Some(2));

    let exclude = client.run("EXCLUDE_OBJECT NAME=cube_b").await;

    bench.advance(2.0);
    client.reply(exclude).await.unwrap();

    let known = bench.simulator.status();
    let known = known.raw("exclude_object").unwrap();

    assert_eq!(known["excluded_objects"], json!(["CUBE_B"]));
    assert_eq!(
        known["objects"],
        json!([
            {
                "name": "CUBE_A",
                "center": [50, 50],
                "polygon": [[40, 40], [60, 40], [60, 60], [40, 60]]
            },
            {"name": "CUBE_B", "center": [150, 50]}
        ])
    );

    bench.advance_until(300, |status| job(status).info.current_layer == Some(3));

    let mut furthest = 0.0;

    while bench.simulator.status().raw("print_stats").unwrap()["info"]["current_layer"] == 3 {
        let status = bench.simulator.status();
        let x = status.raw("toolhead").unwrap()["position"][0]
            .as_f64()
            .unwrap();

        furthest = f64::max(furthest, x);
        bench.advance(0.25);
    }

    assert_eq!(furthest, 60.0);

    bench.advance_until(300, is(JobState::Complete));
}

#[tokio::test]
async fn a_refused_line_ends_the_print_with_klippers_words() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    bench.write_gcode("bad.gcode", "M104 S100\nG1 X10\nM117 never\n");
    client
        .script("SDCARD_PRINT_FILE FILENAME=bad.gcode")
        .await
        .unwrap();
    bench.advance(1.0);

    let status = bench.simulator.status();

    assert_eq!(job(&status).state, JobState::Error);
    assert_eq!(
        job(&status).message,
        "Must home axis first: 10.000 0.000 0.000 [0.000]"
    );
    assert_eq!(status.raw("extruder").unwrap()["target"], 0.0);
    assert_eq!(status.raw(DISPLAY_STATUS).unwrap()["message"], json!(null));
}

#[tokio::test]
async fn only_gcode_files_inside_the_folder_can_be_opened() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    bench.write_gcode("notes.txt", "M117 text\n");
    bench.write_gcode("../outside.gcode", "M117 outside\n");

    for name in ["missing.gcode", "notes.txt", "../outside.gcode"] {
        assert_eq!(
            client
                .script(&format!("SDCARD_PRINT_FILE FILENAME={name}"))
                .await,
            Err("Unable to open file".to_owned()),
            "{name}"
        );
    }
}

#[tokio::test]
async fn printing_a_file_without_a_name_takes_klipper_down() {
    let bench = Bench::ready();
    let mut client = bench.connect().await;

    let refused = client.script("SDCARD_PRINT_FILE FILENAME=\"\"").await;

    assert_eq!(
        refused,
        Err("Internal error on command:\"SDCARD_PRINT_FILE\"".to_owned())
    );
    assert_eq!(
        bench.simulator.status().raw("webhooks").unwrap()["state"],
        json!("shutdown")
    );
}

#[tokio::test]
async fn the_print_is_the_same_however_the_time_is_cut() {
    let whole = Bench::ready();
    let pieces = Bench::ready();

    start(&whole, 30).await;
    start(&pieces, 30).await;
    whole.advance(150.0);

    for _ in 0..5000 {
        pieces.advance(0.03);
    }

    let whole = whole.simulator.status();
    let pieces = pieces.simulator.status();

    assert_eq!(job(&whole).state, JobState::Printing);

    for object in ["toolhead", "motion_report", "print_stats", "extruder"] {
        assert_eq!(whole.raw(object), pieces.raw(object), "{object}");
    }
}
