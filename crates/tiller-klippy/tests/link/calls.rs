use std::{future::poll_fn, pin::Pin, task::Poll};

use serde_json::json;
use tiller_firmware::{Firmware as _, FirmwareError};
use tiller_klippy::Call;
use tiller_protocol::KlippyState;
use tiller_sim::Arrival;

use crate::bench::{Bench, call, reaches, refusal, run};

async fn is_answered(call: &mut Call) -> bool {
    poll_fn(|context| Poll::Ready(Pin::new(&mut *call).poll(context).is_ready())).await
}

#[tokio::test(start_paused = true)]
async fn replies_find_their_callers_in_whatever_order_they_come() {
    let bench = Bench::ready().await;

    let mut heating = run(&bench.klippy, "M109 S60");
    let listed = call(&bench.klippy, "objects/list", &json!({}))
        .await
        .unwrap();
    let refused = call(&bench.klippy, "no/such/endpoint", &json!({})).await;

    assert!(listed["objects"].as_array().unwrap().len() > 3);
    assert!(refusal(refused).contains("no/such/endpoint"));
    assert!(!is_answered(&mut heating).await);

    bench.advance(120.0);

    assert_eq!(heating.await.unwrap(), json!({}));
}

#[tokio::test(start_paused = true)]
async fn a_refusal_is_in_the_words_of_klipper() {
    let bench = Bench::ready().await;

    let refused = run(&bench.klippy, "G1 X10").await.unwrap_err();

    assert!(refused.to_string().starts_with("Must home axis first"));
}

#[tokio::test(start_paused = true)]
async fn the_emergency_stop_overtakes_a_queue_of_scripts() {
    let bench = Bench::ready().await;

    let scripts: Vec<Call> = (0..200)
        .map(|target| run(&bench.klippy, &format!("M104 S{target}")))
        .collect();

    bench.klippy.emergency_stop().await.unwrap();

    for script in scripts {
        assert!(refusal(script.await).starts_with("Shutdown due to webhooks request"));
    }

    assert_eq!(
        bench.simulator.status().raw("extruder").unwrap()["target"],
        0.0
    );
}

#[tokio::test(start_paused = true)]
async fn the_emergency_stop_does_not_wait_for_a_running_script() {
    let bench = Bench::ready().await;

    let mut heating = run(&bench.klippy, "M109 S215\nM117 warm");

    bench.settle().await;
    bench.advance(5.0);

    assert!(!is_answered(&mut heating).await);

    bench.klippy.emergency_stop().await.unwrap();

    assert!(refusal(heating.await).starts_with("Shutdown due to webhooks request"));

    bench.advance(0.25);
    reaches(&bench.klippy, KlippyState::Shutdown).await;
}

#[tokio::test(start_paused = true)]
async fn the_emergency_stop_works_while_klipper_starts() {
    let bench = Bench::start(Arrival::Starting);

    reaches(&bench.klippy, KlippyState::Startup).await;
    bench.klippy.emergency_stop().await.unwrap();
    bench.advance(0.25);
    reaches(&bench.klippy, KlippyState::Shutdown).await;

    let reason = bench.klippy.read(|snapshot| snapshot.reason.clone());

    assert!(reason.starts_with("Shutdown due to webhooks request"));
}

#[tokio::test(start_paused = true)]
async fn a_dropped_stop_is_still_sent() {
    let bench = Bench::ready().await;

    drop(bench.klippy.emergency_stop());
    bench.settle().await;
    bench.advance(0.25);

    reaches(&bench.klippy, KlippyState::Shutdown).await;
}

#[tokio::test(start_paused = true)]
async fn a_caller_that_gives_up_disturbs_nobody() {
    let bench = Bench::ready().await;

    let never_written = run(&bench.klippy, "M117 never");

    drop(never_written);

    let written = run(&bench.klippy, "M109 S60");
    let mut other = run(&bench.klippy, "M109 S60");

    bench
        .simulator
        .until(|simulator| simulator.scripts().len() == 2)
        .await;
    drop(written);
    bench.settle().await;

    assert!(!is_answered(&mut other).await);

    bench.advance(120.0);

    assert_eq!(other.await.unwrap(), json!({}));
    assert_eq!(bench.simulator.scripts(), ["M109 S60", "M109 S60"]);
}

#[tokio::test(start_paused = true)]
async fn a_call_in_flight_is_told_that_klipper_went_away_and_is_not_repeated() {
    let bench = Bench::ready().await;

    let heating = run(&bench.klippy, "M109 S215");

    bench
        .simulator
        .until(|simulator| simulator.scripts().len() == 1)
        .await;
    bench.simulator.drop_connections();

    assert!(matches!(heating.await, Err(FirmwareError::HungUp)));

    bench.settle_after_reconnecting().await;

    assert_eq!(bench.simulator.scripts(), ["M109 S215"]);
}

#[tokio::test(start_paused = true)]
async fn nothing_waits_for_a_klipper_that_is_away() {
    let bench = Bench::ready().await;

    bench.simulator.vanish().unwrap();
    reaches(&bench.klippy, KlippyState::Disconnected).await;

    let script = run(&bench.klippy, "M104 S200").await;
    let stop = bench.klippy.emergency_stop().await;

    assert!(matches!(script, Err(FirmwareError::Disconnected)));
    assert!(matches!(stop, Err(FirmwareError::Disconnected)));

    bench.simulator.come_back(Arrival::Ready).unwrap();
    bench.settle_after_reconnecting().await;

    assert_eq!(bench.simulator.scripts(), Vec::<String>::new());
}
