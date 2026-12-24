use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;
use tiller_client::{Action, Measuring, MeshDeed, Phase, ProbeWay, Session, SessionOptions};
use tiller_protocol::{
    calls::server::ClientKind,
    objects::{BED_MESH, BedMeshSettings, MOTION_REPORT, Place},
};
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
