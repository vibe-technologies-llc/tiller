use serde_json::{Value, json};
use tiller_firmware::FirmwareError;
use tiller_klippy::{Bridge, KlippyError, glance_at};
use tiller_protocol::KlippyState;
use tiller_sim::Arrival;

use crate::bench::{Bench, Place, objects, reaches, run, status};

#[tokio::test(start_paused = true)]
async fn a_bridge_is_a_connection_of_its_own() {
    let bench = Bench::ready().await;
    let Bridge {
        mut reader,
        mut writer,
    } = bench.klippy.bridge().await.unwrap();

    writer
        .send(br#"{"id": "mine", "method": "objects/query", "params": {"objects": {"fan": null}}}"#)
        .await
        .unwrap();

    let reply: Value = serde_json::from_slice(&reader.next().await.unwrap()).unwrap();

    assert_eq!(reply["id"], "mine");
    assert_eq!(
        reply["result"]["status"],
        json!({"fan": {"speed": 0.0, "rpm": null}})
    );
    assert_eq!(bench.simulator.connection_count(), 2);

    drop((reader, writer));
    bench
        .simulator
        .until(|simulator| simulator.connection_count() == 1)
        .await;
    run(&bench.klippy, "M117 unharmed").await.unwrap();
}

#[tokio::test(start_paused = true)]
async fn a_bridge_ends_with_klipper_and_is_refused_without_it() {
    let bench = Bench::ready().await;
    let mut bridge = bench.klippy.bridge().await.unwrap();

    bench.simulator.connection_count();
    bench.simulator.vanish().unwrap();
    reaches(&bench.klippy, KlippyState::Disconnected).await;

    assert!(matches!(
        bridge.reader.next().await,
        Err(KlippyError::Firmware(FirmwareError::HungUp))
    ));
    assert!(matches!(
        bench.klippy.bridge().await,
        Err(KlippyError::Firmware(FirmwareError::Disconnected))
    ));
}

#[tokio::test(start_paused = true)]
async fn a_glance_tells_the_state_and_what_was_asked_for_and_leaves_nothing_behind() {
    let place = Place::new();
    let klipper = place.start_klipper(Arrival::Ready);
    let fan = objects(json!({"fan": ["speed"]}));

    let seen = glance_at(&place.socket(), fan).await.unwrap();

    assert_eq!(seen.state, KlippyState::Ready);
    assert_eq!(seen.status, status(json!({"fan": {"speed": 0.0}})));
    assert_eq!(seen.process(), Some(std::process::id()));

    klipper
        .until(|simulator| simulator.connection_count() == 0)
        .await;
}

#[tokio::test(start_paused = true)]
async fn a_glance_asks_a_klipper_that_is_not_ready_for_no_objects() {
    for (arrival, state) in [
        (Arrival::Starting, KlippyState::Startup),
        (Arrival::Failed("broken".to_owned()), KlippyState::Error),
    ] {
        let place = Place::new();
        let _klipper = place.start_klipper(arrival);

        let seen = glance_at(&place.socket(), objects(json!({"webhooks": null})))
            .await
            .unwrap();

        assert_eq!(seen.state, state);
        assert_eq!(seen.status, status(json!({})));
    }
}

#[tokio::test(start_paused = true)]
async fn a_glance_where_nobody_listens_says_so() {
    let place = Place::new();

    assert!(matches!(
        glance_at(&place.socket(), objects(json!({}))).await,
        Err(KlippyError::Connect { .. })
    ));
}
