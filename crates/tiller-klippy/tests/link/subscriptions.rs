use serde_json::json;
use tiller_firmware::{Firmware as _, Subscription};
use tiller_protocol::{
    KlippyState, StatusTree,
    objects::{JobState, PRINT_STATS, PrintStats},
};
use tiller_sim::Arrival;

use crate::bench::{Bench, LONG_PRINT, objects, reaches, run, status};

async fn follow(
    subscription: &mut Subscription,
    seen: &mut StatusTree,
    holds: impl Fn(&StatusTree) -> bool,
) {
    while !holds(seen) {
        seen.merge(subscription.next().await.status);
    }
}

fn is_printing(status: &StatusTree) -> bool {
    status
        .read::<PrintStats>(PRINT_STATS)
        .is_some_and(|job| job.state == JobState::Printing)
}

#[tokio::test(start_paused = true)]
async fn a_subscriber_gets_what_it_asked_for_and_nothing_else() {
    let bench = Bench::ready().await;

    let mut fan = bench
        .klippy
        .subscribe(objects(json!({"fan": ["speed"], "nonsense": ["size"]})))
        .await;
    let mut heaters = bench
        .klippy
        .subscribe(objects(json!({"extruder": ["target"], "heater_bed": null})))
        .await;

    assert_eq!(
        fan.initial().status,
        status(json!({"fan": {"speed": 0.0}, "nonsense": {"size": null}}))
    );
    assert_eq!(
        heaters.initial().status.raw("extruder"),
        Some(&json!({"target": 0.0}))
    );
    assert!(heaters.initial().status.raw("heater_bed").unwrap()["temperature"].is_number());

    run(&bench.klippy, "M104 S200\nM106 S255").await.unwrap();
    bench.advance(0.25);

    let of_fan = fan.next().await;

    assert_eq!(of_fan.status, status(json!({"fan": {"speed": 1.0}})));
    assert!(of_fan.eventtime > 0.0);
    assert_eq!(
        heaters.next().await.status,
        status(json!({"extruder": {"target": 200.0}}))
    );
}

#[tokio::test(start_paused = true)]
async fn klipper_holds_one_subscription_for_everybody_and_it_shrinks() {
    let bench = Bench::ready().await;
    let holds = |wanted: serde_json::Value| {
        let wanted = vec![objects(wanted)];

        bench
            .simulator
            .until(move |simulator| simulator.subscriptions() == wanted)
    };

    holds(json!({"webhooks": null})).await;

    let speed = bench
        .klippy
        .subscribe(objects(json!({"fan": ["speed"]})))
        .await;
    let rpm = bench
        .klippy
        .subscribe(objects(json!({"fan": ["rpm"], "toolhead": null})))
        .await;

    holds(json!({"webhooks": null, "fan": ["rpm", "speed"], "toolhead": null})).await;
    drop(rpm);
    holds(json!({"webhooks": null, "fan": ["speed"]})).await;
    drop(speed);
    holds(json!({"webhooks": null})).await;
}

#[tokio::test(start_paused = true)]
async fn what_is_known_already_is_answered_without_klipper() {
    let bench = Bench::ready().await;

    let _first = bench
        .klippy
        .subscribe(objects(json!({"extruder": null})))
        .await;

    run(&bench.klippy, "M104 S200").await.unwrap();
    bench.advance(0.25);
    bench
        .sees(|status| status.raw("extruder").unwrap()["target"] == 200.0)
        .await;

    let second = bench
        .klippy
        .subscribe(objects(json!({"extruder": ["target"]})))
        .await;

    assert_eq!(
        second.initial().status,
        status(json!({"extruder": {"target": 200.0}}))
    );
}

#[tokio::test(start_paused = true)]
async fn what_changed_while_another_subscribed_is_not_lost() {
    let bench = Bench::ready().await;
    let mut fan = bench
        .klippy
        .subscribe(objects(json!({"fan": ["speed"]})))
        .await;

    run(&bench.klippy, "M106 S255").await.unwrap();

    let _bed = bench
        .klippy
        .subscribe(objects(json!({"heater_bed": null})))
        .await;

    assert_eq!(
        fan.next().await.status,
        status(json!({"fan": {"speed": 1.0}}))
    );
}

#[tokio::test(start_paused = true)]
async fn a_subscriber_that_does_not_read_finds_one_update_with_the_newest_values() {
    let bench = Bench::ready().await;
    let mut subscription = bench
        .klippy
        .subscribe(objects(json!({"extruder": ["target"], "fan": ["speed"]})))
        .await;

    run(&bench.klippy, "M106 S255").await.unwrap();

    for target in 1..=50 {
        run(&bench.klippy, &format!("M104 S{target}"))
            .await
            .unwrap();
        bench.advance(0.25);
    }

    bench
        .sees(|status| status.raw("extruder").unwrap()["target"] == 50.0)
        .await;

    assert_eq!(
        subscription.next().await.status,
        status(json!({"extruder": {"target": 50.0}, "fan": {"speed": 1.0}}))
    );
}

#[tokio::test(start_paused = true)]
async fn subscribers_carry_on_through_a_restart_in_the_middle_of_a_print() {
    let bench = Bench::ready().await;
    let mut job = bench
        .klippy
        .subscribe(objects(json!({"print_stats": null})))
        .await;

    let mut seen = job.initial().status.clone();

    bench.place.write_gcode("long.gcode", LONG_PRINT);
    run(&bench.klippy, "SDCARD_PRINT_FILE FILENAME=long.gcode")
        .await
        .unwrap();
    bench.advance(10.0);
    follow(&mut job, &mut seen, is_printing).await;
    bench.restart().await;
    follow(&mut job, &mut seen, |seen| !is_printing(seen)).await;

    assert_eq!(
        seen.raw(PRINT_STATS),
        bench.simulator.status().raw(PRINT_STATS)
    );

    run(&bench.klippy, "SDCARD_PRINT_FILE FILENAME=long.gcode")
        .await
        .unwrap();
    bench.advance(10.0);
    follow(&mut job, &mut seen, is_printing).await;
}

#[tokio::test(start_paused = true)]
async fn a_subscription_made_while_klipper_is_away_fills_up_when_it_comes() {
    let bench = Bench::start(Arrival::Starting);

    reaches(&bench.klippy, KlippyState::Startup).await;
    bench.simulator.vanish().unwrap();
    reaches(&bench.klippy, KlippyState::Disconnected).await;

    let mut away = bench
        .klippy
        .subscribe(objects(json!({"extruder": ["target"]})))
        .await;

    assert!(away.initial().status.is_empty());

    bench.simulator.come_back(Arrival::Starting).unwrap();
    reaches(&bench.klippy, KlippyState::Startup).await;

    let mut starting = bench
        .klippy
        .subscribe(objects(
            json!({"webhooks": ["state"], "extruder": ["target"]}),
        ))
        .await;

    assert_eq!(
        starting.initial().status,
        status(json!({"webhooks": {"state": "startup"}}))
    );

    bench.simulator.finish_startup().unwrap();
    bench.advance(0.25);

    assert_eq!(
        away.next().await.status,
        status(json!({"extruder": {"target": 0.0}}))
    );
    assert_eq!(
        starting.next().await.status,
        status(json!({"webhooks": {"state": "ready"}, "extruder": {"target": 0.0}}))
    );
}

#[tokio::test(start_paused = true)]
async fn an_abandoned_subscribe_leaves_nothing_behind() {
    let bench = Bench::ready().await;

    let given_up = tokio::select! {
        biased;
        _ = bench.klippy.subscribe(objects(json!({"toolhead": null}))) => false,
        () = std::future::ready(()) => true,
    };

    assert!(given_up);

    bench.settle().await;
    bench
        .simulator
        .until(|simulator| simulator.subscriptions() == [objects(json!({"webhooks": null}))])
        .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn many_come_and_go_at_once_while_klipper_talks() {
    let bench = Bench::ready().await;
    let mut crowd = tokio::task::JoinSet::new();

    for number in 0..8 {
        let klippy = bench.klippy.clone();

        crowd.spawn(async move {
            for round in 0..40 {
                let object = ["fan", "extruder", "toolhead", "heater_bed"][(number + round) % 4];
                let subscription = klippy.subscribe(objects(json!({object: null}))).await;

                assert!(subscription.initial().status.raw(object).is_some());

                run(&klippy, &format!("M104 S{round}")).await.unwrap();
                klippy.read(|snapshot| assert_eq!(snapshot.state, KlippyState::Ready));
            }
        });
    }

    while !crowd.is_empty() {
        bench.advance(0.25);
        crowd.join_next().await.unwrap().unwrap();
    }

    bench
        .simulator
        .until(|simulator| simulator.subscriptions() == [objects(json!({"webhooks": null}))])
        .await;
}

#[tokio::test(start_paused = true)]
async fn what_is_held_is_in_the_snapshot_without_anybody_reading() {
    let bench = Bench::start(Arrival::Ready);
    let hold = bench.klippy.hold(objects(json!({"fan": ["speed"]})));

    reaches(&bench.klippy, KlippyState::Ready).await;

    let speed = bench.klippy.read(|snapshot| {
        snapshot
            .status
            .raw("fan")
            .map(|fan| fan["speed"] == json!(0.0))
    });

    assert_eq!(speed, Some(true));

    drop(hold);
    bench
        .simulator
        .until(|simulator| simulator.subscriptions() == [objects(json!({"webhooks": null}))])
        .await;
}

#[tokio::test(start_paused = true)]
async fn a_query_keeps_to_what_klipper_has_loaded() {
    let bench = Bench::start(Arrival::Starting);
    let wanted = objects(json!({"webhooks": ["state"], "extruder": ["target"]}));

    reaches(&bench.klippy, KlippyState::Startup).await;

    let early = bench.klippy.query(wanted.clone()).await.unwrap();

    bench.simulator.finish_startup().unwrap();
    bench.advance(0.25);
    reaches(&bench.klippy, KlippyState::Ready).await;

    let ready = bench.klippy.query(wanted).await.unwrap();

    assert_eq!(
        early.status,
        status(json!({"webhooks": {"state": "startup"}}))
    );
    assert_eq!(
        ready.status,
        status(json!({"webhooks": {"state": "ready"}, "extruder": {"target": 0.0}}))
    );
}
