use serde_json::json;
use tiller_firmware::{Firmware as _, FirmwareEvent};
use tiller_klippy::Klippy;
use tiller_protocol::KlippyState;
use tiller_sim::Arrival;

use crate::bench::{Bench, Place, reaches, run, until};

#[tokio::test(start_paused = true)]
async fn klipper_may_appear_long_after_we_did() {
    let place = Place::new();
    let klippy = Klippy::start(place.socket());

    until(&klippy, |snapshot| {
        snapshot
            .reason
            .starts_with("could not connect to klippy at")
            && snapshot.reason.contains("No such file")
    })
    .await;

    let _klipper = place.start_klipper(Arrival::Ready);

    reaches(&klippy, KlippyState::Ready).await;

    let snapshot = klippy.watch().borrow().clone();

    assert_eq!(snapshot.reason, "Printer is ready");
    assert_eq!(snapshot.info.unwrap().state, KlippyState::Ready);
    assert!(snapshot.objects.contains(&"extruder".to_owned()));
    assert!(
        snapshot
            .endpoints
            .contains(&"pause_resume/pause".to_owned())
    );
    assert_eq!(
        snapshot.status.raw("webhooks").unwrap()["state"],
        json!("ready")
    );
}

#[tokio::test(start_paused = true)]
async fn startup_is_followed_until_klipper_is_ready() {
    let bench = Bench::start(Arrival::Starting);

    reaches(&bench.klippy, KlippyState::Startup).await;

    let early = bench.klippy.read(Clone::clone);

    assert!(early.reason.contains("Printer is not ready"));
    assert!(!early.objects.contains(&"extruder".to_owned()));

    bench.simulator.finish_startup().unwrap();
    bench.advance(0.25);
    reaches(&bench.klippy, KlippyState::Ready).await;

    let ready = bench.klippy.read(Clone::clone);

    assert!(ready.objects.contains(&"extruder".to_owned()));
    assert!(ready.endpoints.len() > early.endpoints.len());
}

#[tokio::test(start_paused = true)]
async fn a_failed_start_is_explained_in_the_words_of_klipper() {
    let bench = Bench::start(Arrival::Failed("Unable to parse option".to_owned()));

    reaches(&bench.klippy, KlippyState::Error).await;

    let reason = bench.klippy.read(|snapshot| snapshot.reason.clone());

    assert!(reason.starts_with("Unable to parse option"));
}

#[tokio::test(start_paused = true)]
async fn a_shutdown_is_noticed_with_its_reason_and_survives_reconnecting() {
    let bench = Bench::ready().await;
    let mut events = bench.klippy.events();

    bench
        .simulator
        .shut_down("MCU 'mcu' shutdown: Timer too close")
        .unwrap();
    bench.advance(0.25);

    let announced = loop {
        if let FirmwareEvent::State { state, reason } = events.next().await.unwrap() {
            break (state, reason);
        }
    };

    assert_eq!(announced.0, KlippyState::Shutdown);
    assert!(
        announced
            .1
            .starts_with("MCU 'mcu' shutdown: Timer too close")
    );

    bench.simulator.drop_connections();
    reaches(&bench.klippy, KlippyState::Disconnected).await;
    reaches(&bench.klippy, KlippyState::Shutdown).await;
}

#[tokio::test(start_paused = true)]
async fn a_dropped_connection_is_made_again() {
    let bench = Bench::ready().await;
    let mut events = bench.klippy.events();

    for _ in 0..5 {
        bench.simulator.drop_connections();

        let mut states = Vec::new();

        while states.last() != Some(&KlippyState::Ready) {
            if let FirmwareEvent::State { state, .. } = events.next().await.unwrap() {
                states.push(state);
            }
        }

        assert_eq!(states, [KlippyState::Disconnected, KlippyState::Ready]);
    }

    run(&bench.klippy, "M104 S200").await.unwrap();

    assert_eq!(bench.simulator.connection_count(), 1);
}

#[tokio::test(start_paused = true)]
async fn the_connection_closes_with_the_last_handle() {
    let bench = Bench::ready().await;
    let Bench {
        simulator, klippy, ..
    } = bench;
    let other = klippy.clone();

    drop(klippy);
    run(&other, "M117 still here").await.unwrap();
    drop(other);

    simulator
        .until(|simulator| simulator.connection_count() == 0)
        .await;
}
