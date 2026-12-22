use serde_json::{Value, json};
use tiller_klippy::{Bridge, KlippyError};
use tiller_protocol::KlippyState;

use crate::bench::{Bench, reaches, run};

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
        Err(KlippyError::HungUp)
    ));
    assert!(matches!(
        bench.klippy.bridge().await,
        Err(KlippyError::Disconnected)
    ));
}
