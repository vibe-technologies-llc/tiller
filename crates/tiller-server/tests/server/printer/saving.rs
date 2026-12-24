use std::time::Duration;

use serde_json::{Value, json};
use tiller_protocol::{KlippyState, objects::JobState};
use tiller_server::Limits;
use tiller_sim::Arrival;

use crate::printer::bench::{Bench, SCRIPT};

const SAVE: &str = "tiller.printer.save_config";
const BUSY: &str = "Klipper is busy, so nothing was saved. Try again once it is done";

fn endstop(bench: &Bench) -> Value {
    bench.simulator.status().raw("configfile").unwrap()["settings"]["stepper_z"]["position_endstop"]
        .clone()
}

fn offset(bench: &Bench) -> Value {
    bench.simulator.status().raw("gcode_move").unwrap()["homing_origin"][2].clone()
}

#[tokio::test]
async fn an_offset_tuned_in_one_print_is_part_of_the_endstop_after_the_restart_that_saves_it() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let save = json!({"z_offset": "endstop"});

    bench.write_long_print("long.gcode");
    client
        .ask("printer.print.start", json!({"filename": "long.gcode"}))
        .await
        .unwrap();
    bench.advance(5.0);
    bench.sees_job(JobState::Printing).await;

    let tuning = client
        .call(SCRIPT, json!({"script": "SET_GCODE_OFFSET Z=-0.05"}))
        .await;

    bench
        .simulator_shows("the tuning", |simulator| {
            simulator.scripts().last().unwrap() == "SET_GCODE_OFFSET Z=-0.05"
        })
        .await;
    bench.advance(60.0);

    assert_eq!(client.reply_to(tuning).await, Ok(json!("ok")));
    assert_eq!(client.ask(SAVE, save.clone()).await.unwrap_err().0, 400);

    bench.advance_until(|status| status.raw("print_stats").unwrap()["state"] == "complete");
    bench.sees_job(JobState::Complete).await;

    assert_eq!(offset(&bench), -0.05);
    assert_eq!(endstop(&bench), 0.0);

    let saving = client.call(SAVE, save).await;

    bench
        .simulator_shows("the save", |simulator| {
            simulator.scripts().last().unwrap() == "Z_OFFSET_APPLY_ENDSTOP\nSAVE_CONFIG"
        })
        .await;
    bench.come_back_from_restart().await;

    assert_eq!(client.reply_to(saving).await, Ok(json!("ok")));
    assert_eq!(endstop(&bench), 0.05);
    assert_eq!(offset(&bench), 0.0);
}

#[tokio::test]
async fn a_save_behind_other_work_is_refused_at_once_and_never_ends_the_print_that_work_starts() {
    let limits = Limits {
        klipper_gets_to_a_save: Duration::from_millis(100),
        ..Limits::default()
    };
    let bench = Bench::start(Arrival::Ready, limits).await;
    let mut client = bench.connect().await;

    bench.reaches(KlippyState::Ready).await;
    bench.write_long_print("long.gcode");

    let work = client
        .call(
            SCRIPT,
            json!({"script": "G28\nSDCARD_PRINT_FILE FILENAME=long.gcode"}),
        )
        .await;

    bench
        .simulator_shows("the work", |simulator| !simulator.scripts().is_empty())
        .await;

    assert_eq!(
        client.ask(SAVE, json!({})).await,
        Err((400, BUSY.to_owned()))
    );

    bench.advance(60.0);

    assert_eq!(client.reply_to(work).await, Ok(json!("ok")));

    bench.sees_job(JobState::Printing).await;

    assert!(
        !bench
            .simulator
            .scripts()
            .iter()
            .any(|script| script.contains("SAVE_CONFIG"))
    );
}

#[tokio::test]
async fn only_what_klipper_knows_can_be_saved() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;

    for unfit in [json!({"z_offset": "bed"}), json!({"z_offset": 1})] {
        assert_eq!(client.ask(SAVE, unfit).await.unwrap_err().0, 400);
    }

    assert_eq!(bench.simulator.scripts(), Vec::<String>::new());
}
