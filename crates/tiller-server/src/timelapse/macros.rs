use std::{collections::BTreeMap, convert::Infallible, time::Duration};

use serde_json::{Map, Value, json};
use tiller_macros::{
    Awaited, HEAD_IS_HELD, HYPERLAPSE_METHOD, NEW_FRAME_METHOD, OLDER_RENDER_IS_AWAITED,
    RENDER_METHOD, SAVE_FRAMES_METHOD, SETUP_OBJECT, time_lapse_setup,
};
use tiller_protocol::KlippyState;

use super::{Asked, outcome::ask_for_the_video, packing::pack, taking::tell};
use crate::{App, offered::OfferedToMacros};

const LONGEST_CYCLE: f64 = 3600.0;

pub async fn hear(app: &App) -> Infallible {
    let work = app.timelapse();

    let mut new_frame = OfferedToMacros::named(app, NEW_FRAME_METHOD);
    let mut render = OfferedToMacros::named(app, RENDER_METHOD);
    let mut save_frames = OfferedToMacros::named(app, SAVE_FRAMES_METHOD);
    let mut hyperlapse = OfferedToMacros::named(app, HYPERLAPSE_METHOD);

    loop {
        tokio::select! {
            arguments = new_frame.is_called_with() => {
                let by_the_clock = is_true(arguments.get("hyperlapse"));
                let asked = work.is_called_by_macro(by_the_clock, app.limits());

                tell(app, asked);

                if asked != Asked::Comes {
                    let_the_head_go(app);
                }
            }

            () = render.is_called() => {
                ask_for_the_video(app);
                let_go(app, OLDER_RENDER_IS_AWAITED);
            }

            () = save_frames.is_called() => {
                let app = app.clone();

                tokio::spawn(async move {
                    if let Err(error) = pack(&app).await {
                        tracing::warn!(%error, "the frames were not packed");
                    }
                });
            }

            arguments = hyperlapse.is_called_with() => {
                work.set_the_clock(cycle_in(&arguments));
            }
        }
    }
}

pub async fn keep_told(app: &App) -> Infallible {
    let work = app.timelapse();
    let _held = app
        .klippy()
        .hold(BTreeMap::from([HEAD_IS_HELD, OLDER_RENDER_IS_AWAITED].map(
            |awaited| {
                (
                    awaited.object.to_owned(),
                    Some(vec![awaited.variable.to_owned()]),
                )
            },
        )));

    let mut snapshots = app.klippy().watch();
    let mut settings = work.settings.subscribe();
    let mut told = None;

    loop {
        snapshots.mark_unchanged();

        let is_there = app.klippy().read(|snapshot| {
            snapshot.state == KlippyState::Ready
                && snapshot.objects.iter().any(|object| object == SETUP_OBJECT)
        });
        let script = is_there.then(|| time_lapse_setup(&settings.borrow_and_update()));

        if script != told {
            if let Some(script) = &script {
                send(app, script);
            }

            told = script;
        }

        tokio::select! {
            _ = snapshots.changed() => {}
            _ = settings.changed() => {}
        }
    }
}

pub fn let_the_head_go(app: &App) {
    let_go(app, HEAD_IS_HELD);
}

fn let_go(app: &App, awaited: Awaited) {
    let is_awaited = app.klippy().read(|snapshot| {
        snapshot
            .status
            .raw(awaited.object)
            .is_some_and(|variables| variables.get(awaited.variable).is_some())
    });

    if is_awaited {
        send(app, &awaited.let_go());
    }
}

fn send(app: &App, script: &str) {
    let params = Map::from_iter([("script".to_owned(), json!(script))]);
    let call = app.klippy().call("gcode/script", &params);

    tokio::spawn(async move {
        if let Err(error) = call.await {
            tracing::warn!(%error, "the time-lapse macros were not told");
        }
    });
}

fn cycle_in(arguments: &Map<String, Value>) -> Option<Duration> {
    let cycle = match arguments.get("cycle")? {
        Value::Number(number) => number.as_f64()?,
        Value::String(text) => text.trim().parse().ok()?,
        _ => return None,
    };

    (cycle > 0.0).then(|| Duration::from_secs_f64(cycle.clamp(1.0, LONGEST_CYCLE)))
}

fn is_true(argument: Option<&Value>) -> bool {
    match argument {
        Some(Value::Bool(is_true)) => *is_true,
        Some(Value::String(text)) => text.eq_ignore_ascii_case("true") || text == "1",
        Some(Value::Number(number)) => number.as_f64() == Some(1.0),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cycle(arguments: &Value) -> Option<Duration> {
        cycle_in(arguments.as_object().unwrap())
    }

    #[test]
    fn what_a_macro_says_is_read_however_it_writes_it() {
        assert!(is_true(Some(&json!(true))));
        assert!(is_true(Some(&json!("True"))));
        assert!(!is_true(Some(&json!("False"))));
        assert!(!is_true(None));

        assert_eq!(cycle(&json!({"cycle": 30})), Some(Duration::from_secs(30)));
        assert_eq!(
            cycle(&json!({"cycle": "2.5"})),
            Some(Duration::from_millis(2500))
        );
        assert_eq!(
            cycle(&json!({"cycle": 1e300})),
            Some(Duration::from_hours(1))
        );
        assert_eq!(cycle(&json!({"cycle": 0})), None);
        assert_eq!(cycle(&json!({"cycle": "nan"})), None);
        assert_eq!(cycle(&json!({})), None);
    }
}
