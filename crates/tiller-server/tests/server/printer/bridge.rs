use serde_json::json;
use tiller_protocol::KlippyState;
use tiller_server::Limits;
use tiller_sim::Arrival;
use tokio_tungstenite::tungstenite::{Message, protocol::frame::coding::CloseCode};

use crate::printer::bench::Bench;

#[tokio::test]
async fn the_bridge_carries_messages_untouched_and_closes_with_klipper() {
    let bench = Bench::ready().await;
    let mut bridge = bench.connect_to("/klippysocket").await.unwrap();

    bridge
        .send(&json!({
            "id": {"mine": 1},
            "method": "objects/subscribe",
            "params": {"objects": {"fan": ["speed"]}, "response_template": {"key": "k"}}
        }))
        .await;

    let subscribed = bridge.receive().await;

    assert_eq!(subscribed["id"], json!({"mine": 1}));
    assert_eq!(
        subscribed["result"]["status"],
        json!({"fan": {"speed": 0.0}})
    );

    bridge
        .send(&json!({"method": "gcode/script", "params": {"script": "M106 S255"}}))
        .await;
    bench
        .simulator_shows("the script", |simulator| !simulator.scripts().is_empty())
        .await;
    bench.advance(0.25);

    let update = bridge.receive().await;

    assert_eq!(update["key"], "k");
    assert_eq!(update["params"]["status"], json!({"fan": {"speed": 1.0}}));

    bench.simulator.vanish().unwrap();

    let Some(Message::Close(Some(farewell))) = bridge.next_frame().await else {
        panic!("a close frame was expected");
    };

    assert_eq!(farewell.code, CloseCode::Away);
    assert_eq!(farewell.reason, "Klippy Disconnected");
}

#[tokio::test]
async fn the_bridge_ends_with_its_client_and_needs_a_klipper() {
    let limits = Limits {
        connections: 1,
        ..Limits::default()
    };
    let bench = Bench::start(Arrival::Ready, limits).await;

    bench.reaches(KlippyState::Ready).await;

    let bridge = bench.connect_to("/klippysocket").await.unwrap();

    assert_eq!(bench.simulator.connection_count(), 2);
    assert_eq!(bench.connect_to("/klippysocket").await.err(), Some(503));

    bridge.leave().await;
    bench
        .simulator_shows("the bridge gone", |simulator| {
            simulator.connection_count() == 1
        })
        .await;
    bench.simulator.vanish().unwrap();
    bench.reaches(KlippyState::Disconnected).await;

    assert_eq!(bench.connect_to("/klippysocket").await.err(), Some(503));
}
