use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use tiller_client::{
    Action, ByHand, ByHandDeed, CartographerCalibration, CartographerDeed, CartographerStepKind,
    CartographerStepState, Measuring, MeshDeed, MeshPoint, Phase, ProbeWay, Session,
    SessionOptions,
};
use tiller_protocol::{
    KlippyState,
    calls::server::ClientKind,
    objects::{BED_MESH, BedMeshSettings, MOTION_REPORT, Place},
};
use tiller_sim::Arrival;
use tokio::time::timeout;

use crate::printer::bench::{Bench, Client, PATIENCE, SCRIPT};

const ENOUGH_TO_TELL_OF_IT: f64 = 0.4;

struct App {
    session: Box<Session>,
    client: Client,
}

impl App {
    async fn opened(bench: &Bench) -> Self {
        let mut app = Self {
            session: Box::new(Session::new(SessionOptions::new(
                "test",
                "1",
                ClientKind::Other,
            ))),
            client: bench.connect().await,
        };

        app.session.opened(now());
        app.shows("the printer", |session| session.phase() == Phase::Live)
            .await;
        app
    }

    async fn shows(&mut self, what: &str, holds: impl Fn(&Session) -> bool) {
        let shown = timeout(PATIENCE, async {
            loop {
                while let Some(frame) = self.session.next_frame() {
                    self.client
                        .send(&serde_json::from_str(&frame).unwrap())
                        .await;
                }

                if holds(&self.session) {
                    return;
                }

                let message = self.client.receive().await;

                self.session.received(now(), &message.to_string()).unwrap();
            }
        })
        .await;

        assert!(
            shown.is_ok(),
            "the app never showed {what}, but {:?}",
            Measuring::of(&self.session)
        );
    }

    async fn tells(&mut self, words: &str) {
        self.shows(words, |session| {
            Measuring::of(session).is_some_and(|measuring| measuring.words == words)
        })
        .await;
    }

    async fn has_a_mesh(&mut self, is_loaded: bool) {
        self.shows("whether there is a mesh", |session| {
            session.printer().bed_mesh().is_loaded() == is_loaded
                && (!is_loaded || Measuring::of(session).is_none())
        })
        .await;
    }

    fn measures(&mut self) {
        let measure = Action::Mesh(MeshDeed::Measure {
            profile: "default".to_owned(),
            way: ProbeWay::Usual,
        });
        let question = self.session.offer(&measure).question().cloned();

        self.session
            .press(now(), &measure, question.as_ref())
            .unwrap();
    }

    fn press_by_hand(&mut self, deed: ByHandDeed) {
        self.session
            .press(now(), &Action::ByHand(deed), None)
            .unwrap();
    }

    async fn send_action(&mut self, bench: &Bench, action: Action, advance_seconds: f64) {
        let before = bench.simulator.scripts().len();
        let question = self.session.offer(&action).question().cloned();

        self.session
            .press(now(), &action, question.as_ref())
            .unwrap();
        self.shows("action sent", |session| !session.has_unsent())
            .await;
        bench
            .simulator_shows("action received", |simulator| {
                simulator.scripts().len() > before
            })
            .await;
        bench.advance(advance_seconds);
    }
}

fn now() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap()
}

fn probe(bench: &Bench, [x, y]: Place) {
    bench.advance_until(|status| {
        let position = status
            .raw(MOTION_REPORT)
            .and_then(|motion| motion["live_position"].as_array())
            .map(|position| {
                position
                    .iter()
                    .filter_map(Value::as_f64)
                    .collect::<Vec<_>>()
            });

        position
            .is_some_and(|at| (at[0] - x).abs() < 0.01 && (at[1] - y).abs() < 0.01 && at[2] < 1.0)
    });

    bench.advance(ENOUGH_TO_TELL_OF_IT);
}

#[tokio::test]
async fn a_measurement_begun_anywhere_is_told_alike_by_every_app() {
    let bench = Bench::ready().await;
    let mut console = bench.connect().await;

    let (mut one, mut other) = (App::opened(&bench).await, App::opened(&bench).await);
    let path = one
        .session
        .printer()
        .status()
        .setting::<BedMeshSettings>(BED_MESH)
        .unwrap()
        .path();

    for is_pressed_in_an_app in [false, true] {
        if is_pressed_in_an_app {
            one.measures();
        } else {
            console
                .call(
                    SCRIPT,
                    serde_json::json!({"script": "G28\nBED_MESH_CALIBRATE"}),
                )
                .await;
        }

        one.shows("that all is sent", |session| !session.has_unsent())
            .await;
        bench
            .simulator_shows("the measuring", |simulator| {
                simulator.scripts().len() == 1 + usize::from(is_pressed_in_an_app)
            })
            .await;

        for (index, place) in path[..path.len() - 1].iter().enumerate() {
            probe(&bench, *place);

            if index == 0 {
                one.has_a_mesh(false).await;
                other.has_a_mesh(false).await;
                continue;
            }

            let words = format!("{} of {} points", index + 1, path.len());

            one.tells(&words).await;
            other.tells(&words).await;

            if index == path.len() / 2 {
                App::opened(&bench).await.tells(&words).await;
            }
        }

        bench.advance(30.0);
        one.has_a_mesh(true).await;
        other.has_a_mesh(true).await;
    }
}

#[tokio::test]
async fn a_printer_without_a_probe_is_measured_whole_by_hand_through_actions() {
    let bench = Bench::ready().await;

    bench.simulator.without_probe().unwrap();
    bench.simulator.vanish().unwrap();
    bench.reaches(KlippyState::Disconnected).await;
    bench.simulator.come_back(Arrival::Ready).unwrap();
    bench.reaches(KlippyState::Ready).await;

    let mut app = App::opened(&bench).await;

    app.measures();
    app.shows("measure sent", |session| !session.has_unsent())
        .await;
    bench
        .simulator_shows("measure received", |simulator| {
            !simulator.scripts().is_empty()
        })
        .await;
    bench.advance(20.0);

    let mut accepted = Vec::new();

    for index in 0..25u8 {
        let expected_point = MeshPoint {
            current: usize::from(index) + 1,
            total: 25,
        };

        app.shows("manual probe active at point", |session| {
            let shown = ByHand::of(session);

            shown.is_active && shown.point == Some(expected_point)
        })
        .await;

        let target_z = 0.5 - f64::from(index) * 0.01;
        let delta = target_z - 5.0;

        let before_step = bench.simulator.scripts().len();

        app.press_by_hand(ByHandDeed::Move { millimetres: delta });
        app.shows("step sent", |session| !session.has_unsent())
            .await;
        bench
            .simulator_shows("step received", |simulator| {
                simulator.scripts().len() > before_step
            })
            .await;
        bench.advance(1.0);

        let expected_height = format!("{target_z:.3} mm");

        app.shows("height updated", |session| {
            ByHand::of(session).height == expected_height
        })
        .await;

        let before_accept = bench.simulator.scripts().len();

        app.press_by_hand(ByHandDeed::Accept);
        app.shows("accept sent", |session| !session.has_unsent())
            .await;
        bench
            .simulator_shows("accept received", |simulator| {
                simulator.scripts().len() > before_accept
            })
            .await;
        bench.advance(1.0);
        accepted.push(target_z);
    }

    app.has_a_mesh(true).await;

    assert!(!ByHand::of(&app.session).is_active);

    let matrix = &app.session.printer().bed_mesh().probed_matrix;

    assert_eq!(matrix.len(), 5);

    for (row, line) in matrix.iter().enumerate() {
        assert_eq!(line.len(), 5);

        for (step, &value) in accepted[row * 5..(row + 1) * 5].iter().enumerate() {
            let column = if row.is_multiple_of(2) {
                step
            } else {
                4 - step
            };

            assert!((line[column] - value).abs() < 1e-6);
        }
    }
}

fn cartographer_step_state(
    session: &Session,
    kind: CartographerStepKind,
) -> Option<CartographerStepState> {
    CartographerCalibration::of(session)
        .and_then(|view| view.steps.into_iter().find(|step| step.kind == kind))
        .map(|step| step.state)
}

async fn save_cartographer_and_restart(bench: &Bench, app: &mut App) {
    let save_action = CartographerCalibration::of(&app.session)
        .unwrap()
        .unsaved
        .unwrap()
        .save
        .action;

    assert_eq!(save_action, Action::SaveConfig);

    let question = app.session.offer(&save_action).question().cloned();

    app.session
        .press(now(), &save_action, question.as_ref())
        .unwrap();
    app.shows("save sent", |session| !session.has_unsent())
        .await;
    bench
        .simulator_shows("save_config received", |simulator| {
            simulator
                .scripts()
                .iter()
                .any(|script| script.contains("SAVE_CONFIG"))
        })
        .await;
    bench.advance(1.0);
    bench.reaches(KlippyState::Disconnected).await;
    bench.advance(10.0);
    bench.reaches(KlippyState::Ready).await;

    app.shows("saved models loaded after restart", |session| {
        session.phase() == Phase::Live
            && CartographerCalibration::of(session).is_some_and(|view| {
                view.unsaved.is_none()
                    && view.scan_models.loaded.as_deref() == Some("default")
                    && view.touch_models.loaded.as_deref() == Some("default")
            })
    })
    .await;
}

#[tokio::test]
async fn a_cartographer_probe_is_calibrated_through_scan_touch_and_scan_by_touch() {
    let bench = Bench::ready().await;

    bench.simulator.with_cartographer().unwrap();
    bench.simulator.vanish().unwrap();
    bench.reaches(KlippyState::Disconnected).await;
    bench.simulator.come_back(Arrival::Ready).unwrap();
    bench.reaches(KlippyState::Ready).await;

    let mut app = App::opened(&bench).await;

    assert_eq!(
        cartographer_step_state(&app.session, CartographerStepKind::ScanByHand),
        Some(CartographerStepState::NotDone)
    );
    assert!(
        CartographerCalibration::of(&app.session)
            .unwrap()
            .steps
            .iter()
            .find(|step| step.kind == CartographerStepKind::ScanByTouch)
            .unwrap()
            .button
            .refusal
            .is_some()
    );

    app.send_action(
        &bench,
        Action::Cartographer(CartographerDeed::CalibrateScanByHand {
            model: "default".to_owned(),
        }),
        20.0,
    )
    .await;
    app.shows("waiting for manual probe", |session| {
        ByHand::of(session).is_active
            && cartographer_step_state(session, CartographerStepKind::ScanByHand)
                == Some(CartographerStepState::WaitingForHand)
    })
    .await;

    app.send_action(
        &bench,
        Action::ByHand(ByHandDeed::Move { millimetres: -0.5 }),
        2.0,
    )
    .await;
    app.send_action(&bench, Action::ByHand(ByHandDeed::Accept), 20.0)
        .await;
    app.shows("scan by hand done", |session| {
        !ByHand::of(session).is_active
            && cartographer_step_state(session, CartographerStepKind::ScanByHand)
                == Some(CartographerStepState::Done)
            && CartographerCalibration::of(session)
                .is_some_and(|view| view.scan_models.loaded.as_deref() == Some("default"))
    })
    .await;

    app.send_action(
        &bench,
        Action::Cartographer(CartographerDeed::CalibrateTouch {
            model: "default".to_owned(),
            start: None,
            max: None,
        }),
        30.0,
    )
    .await;
    app.shows("touch done", |session| {
        cartographer_step_state(session, CartographerStepKind::Touch)
            == Some(CartographerStepState::Done)
            && CartographerCalibration::of(session)
                .is_some_and(|view| view.touch_models.loaded.as_deref() == Some("default"))
    })
    .await;

    app.send_action(
        &bench,
        Action::Cartographer(CartographerDeed::CalibrateScanByTouch {
            model: "default".to_owned(),
        }),
        30.0,
    )
    .await;
    app.shows("scan by touch done", |session| {
        cartographer_step_state(session, CartographerStepKind::ScanByTouch)
            == Some(CartographerStepState::Done)
            && CartographerCalibration::of(session).is_some_and(|view| view.unsaved.is_some())
    })
    .await;

    save_cartographer_and_restart(&bench, &mut app).await;
}
