use serde_json::json;
use tiller_config::ReportedTotals;

use super::*;

const PLUG: &str = "sensor plug";
const EVERY_STRATEGY: [HistoryStrategy; 7] = [
    HistoryStrategy::Basic,
    HistoryStrategy::Accumulate,
    HistoryStrategy::Delta,
    HistoryStrategy::Average,
    HistoryStrategy::Maximum,
    HistoryStrategy::Minimum,
    HistoryStrategy::Collect,
];

fn field(strategy: HistoryStrategy) -> TrackedField {
    TrackedField {
        provider: PLUG.to_owned(),
        name: strategy.name().to_owned(),
        asked: HistoryField {
            parameter: "energy".to_owned(),
            description: "energy tracker".to_owned(),
            strategy,
            units: None,
            init_tracker: false,
            exclude_paused: false,
            reports: ReportedTotals::default(),
            precision: Some(2),
        },
    }
}

fn every_field(init_tracker: bool, exclude_paused: bool) -> Vec<TrackedField> {
    EVERY_STRATEGY
        .map(|strategy| {
            let field = field(strategy);

            TrackedField {
                asked: HistoryField {
                    init_tracker,
                    exclude_paused,
                    ..field.asked
                },
                ..field
            }
        })
        .to_vec()
}

fn energy(value: Option<f64>) -> Measurement {
    Measurement {
        provider: PLUG.to_owned(),
        parameter: "energy".to_owned(),
        value,
    }
}

fn values(job: &[Measured]) -> Vec<Value> {
    job.iter().map(|measured| measured.value.clone()).collect()
}

fn hear_all(tracking: &mut Tracking, job: &mut [Measured], heard: &[(f64, Stage)]) {
    for (value, stage) in heard {
        tracking.hear(&energy(Some(*value)), Some((job, *stage)));
    }
}

#[test]
fn every_strategy_gives_what_moonraker_gives() {
    let heard = [
        (12.5, Stage::Printing),
        (13.0, Stage::Printing),
        (20.0, Stage::Paused),
        (12.5, Stage::Paused),
        (21.126, Stage::Printing),
    ];

    for (init_tracker, exclude_paused, begun, ended) in [
        (
            false,
            false,
            json!([null, 0.0, 0.0, 0.0, 0.0, 0.0, []]),
            json!([
                21.13,
                79.13,
                8.63,
                15.83,
                21.13,
                12.5,
                [12.5, 13.0, 20.0, 21.126]
            ]),
        ),
        (
            false,
            true,
            json!([null, 0.0, 0.0, 0.0, 0.0, 0.0, []]),
            json!([21.13, 46.63, 9.13, 15.54, 21.13, 12.5, [12.5, 13.0, 21.126]]),
        ),
        (
            true,
            false,
            json!([10.0, 10.0, 0.0, 10.0, 10.0, 10.0, []]),
            json!([
                21.13,
                89.13,
                11.13,
                15.83,
                21.13,
                10.0,
                [12.5, 13.0, 20.0, 21.126]
            ]),
        ),
        (
            true,
            true,
            json!([10.0, 10.0, 0.0, 10.0, 10.0, 10.0, []]),
            json!([
                21.13,
                56.63,
                11.63,
                15.54,
                21.13,
                10.0,
                [12.5, 13.0, 21.126]
            ]),
        ),
    ] {
        let mut tracking = Tracking::of(every_field(init_tracker, exclude_paused));

        tracking.hear(&energy(Some(10.0)), None);

        let mut job = tracking.begin();

        assert_eq!(
            json!(values(&job)),
            begun,
            "{init_tracker} {exclude_paused}"
        );

        hear_all(&mut tracking, &mut job, &heard);

        assert_eq!(
            json!(values(&job)),
            ended,
            "{init_tracker} {exclude_paused}"
        );
    }
}

#[test]
fn a_meter_nobody_has_heard_yet_counts_from_its_first_value() {
    for fell_silent in [false, true] {
        let mut tracking = Tracking::of(every_field(true, false));

        if fell_silent {
            tracking.hear(&energy(Some(3.0)), None);
            tracking.hear(&energy(None), None);
        }

        let mut job = tracking.begin();

        hear_all(
            &mut tracking,
            &mut job,
            &[(5000.0, Stage::Printing), (5000.5, Stage::Printing)],
        );

        assert_eq!(
            json!(values(&job)),
            json!([
                5000.5,
                10000.5,
                0.5,
                5000.25,
                5000.5,
                5000.0,
                [5000.0, 5000.5]
            ])
        );
    }
}

#[test]
fn only_the_parameter_asked_for_counts_and_only_the_last_hundred_are_collected() {
    let mut tracking = Tracking::of(vec![field(HistoryStrategy::Collect)]);

    let mut job = tracking.begin();

    for other in [
        Measurement {
            parameter: "power".to_owned(),
            ..energy(Some(1.0))
        },
        Measurement {
            provider: "sensor other".to_owned(),
            ..energy(Some(1.0))
        },
    ] {
        tracking.hear(&other, Some((&mut job, Stage::Printing)));
    }

    assert_eq!(values(&job), [json!([])]);

    for value in (0_u16..=100).chain([100]) {
        hear_all(&mut tracking, &mut job, &[(value.into(), Stage::Printing)]);
    }

    let collected = job[0].value.as_array().unwrap();

    assert_eq!(collected.len(), MOST_COLLECTED);
    assert_eq!(
        (&collected[0], &collected[99]),
        (&json!(1.0), &json!(100.0))
    );
}

#[test]
fn a_job_goes_on_after_a_restart_with_what_the_configuration_asks_for_now() {
    let mut before = Tracking::of(every_field(false, false));

    let mut left = before.begin();

    hear_all(
        &mut before,
        &mut left,
        &[(10.0, Stage::Printing), (12.0, Stage::Printing)],
    );

    let named = |name: &str, strategy| TrackedField {
        name: name.to_owned(),
        ..field(strategy)
    };
    let mut delta_in_wh = field(HistoryStrategy::Delta);

    delta_in_wh.asked.units = Some("Wh".to_owned());

    let mut after = Tracking::of(vec![
        delta_in_wh,
        field(HistoryStrategy::Average),
        named("maximum", HistoryStrategy::Minimum),
        named("new", HistoryStrategy::Delta),
    ]);

    let mut job = after.go_on(&left);

    hear_all(&mut after, &mut job, &[(17.0, Stage::Printing)]);

    let told = job
        .iter()
        .map(|measured| (measured.name.as_str(), measured.value.clone()))
        .collect::<Vec<_>>();

    assert_eq!(
        told,
        [
            ("delta", json!(7.0)),
            ("average", json!(13.0)),
            ("maximum", json!(17.0)),
            ("new", json!(0.0)),
            ("basic", json!(12.0)),
            ("accumulate", json!(22.0)),
            ("minimum", json!(10.0)),
            ("collect", json!([10.0, 12.0])),
        ]
    );
    assert_eq!(job[0].units.as_deref(), Some("Wh"));
    assert!(job[4..].iter().all(|measured| measured.tally.is_none()));
}

#[test]
fn totals_are_told_of_what_reports_them_now() {
    let reporting = |strategy, total, maximum| {
        let field = field(strategy);

        TrackedField {
            asked: HistoryField {
                reports: ReportedTotals { total, maximum },
                ..field.asked
            },
            ..field
        }
    };
    let kept = [MeasuredTotal {
        provider: PLUG.to_owned(),
        field: "delta".to_owned(),
        maximum: Some(2.5),
        total: Some(9.0),
    }];
    let told = |field: &TrackedField| field.total(&kept).map(|total| (total.maximum, total.total));

    assert_eq!(
        told(&reporting(HistoryStrategy::Delta, true, false)),
        Some((None, Some(9.0)))
    );
    assert_eq!(
        told(&reporting(HistoryStrategy::Maximum, false, true)),
        Some((Some(0.0), None))
    );
    assert_eq!(told(&reporting(HistoryStrategy::Collect, true, true)), None);
    assert_eq!(told(&field(HistoryStrategy::Delta)), None);
}
