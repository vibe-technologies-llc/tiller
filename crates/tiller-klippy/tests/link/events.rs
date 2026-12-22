use serde_json::json;
use tiller_klippy::{KlippyError, KlippyEvent};
use tiller_protocol::KlippyState;

use crate::bench::{Bench, run};

#[tokio::test(start_paused = true)]
async fn output_and_states_come_in_order() {
    let bench = Bench::ready().await;
    let mut events = bench.klippy.events();

    run(&bench.klippy, "FROBNICATE").await.unwrap();
    bench.restart().await;

    let mut heard = Vec::new();

    while heard.last() != Some(&"Ready: Printer is ready".to_owned()) {
        heard.push(match events.next().await.unwrap() {
            KlippyEvent::Output { line } => line,

            KlippyEvent::State { state, reason } => {
                format!("{state:?}: {}", reason.trim().lines().next().unwrap())
            }
        });
    }

    assert_eq!(heard.first().unwrap(), "// Unknown command:\"FROBNICATE\"");

    let states: Vec<_> = heard
        .iter()
        .filter(|line| !line.starts_with("//"))
        .collect();

    assert_eq!(
        states,
        [
            "Disconnected: Klippy Disconnected",
            "Startup: Printer is not ready",
            "Ready: Printer is ready"
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn a_listener_that_falls_behind_is_told_how_much_it_missed() {
    let bench = Bench::ready().await;
    let mut events = bench.klippy.events();

    run(&bench.klippy, &"FROBNICATE\n".repeat(1100))
        .await
        .unwrap();

    assert!(matches!(
        events.next().await,
        Err(KlippyError::Missed { count: 76 })
    ));
    assert!(matches!(
        events.next().await,
        Ok(KlippyEvent::Output { .. })
    ));
    assert_eq!(
        bench.klippy.read(|snapshot| snapshot.state),
        KlippyState::Ready
    );
}

#[tokio::test(start_paused = true)]
async fn a_remote_method_is_registered_again_after_a_restart() {
    let bench = Bench::ready().await;
    let params = json!({"frequency": 300});
    let params = params.as_object().unwrap();

    let mut beep = bench.klippy.register_remote_method("beep").unwrap();

    bench.settle().await;
    bench.simulator.call_remote_method("beep", params).unwrap();

    assert_eq!(&beep.next().await.unwrap(), params);
    assert!(matches!(
        bench.klippy.register_remote_method("beep"),
        Err(KlippyError::RemoteMethodTaken { name }) if name == "beep"
    ));

    bench.restart().await;
    bench.simulator.call_remote_method("beep", params).unwrap();

    assert_eq!(&beep.next().await.unwrap(), params);

    drop(beep);

    assert!(bench.klippy.register_remote_method("beep").is_ok());
}
