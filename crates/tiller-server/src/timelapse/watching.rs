use std::{collections::BTreeMap, convert::Infallible, time::Duration};

use tiller_firmware::Snapshot;
use tiller_protocol::{
    calls::timelapse::TimelapseMode,
    objects::{JobState, PRINT_STATS, PrintStats},
};
use tokio::time::Instant;

use super::{shutter::Moment, taking::tell};
use crate::{
    App,
    print::{
        Sight,
        recorder::{Recorder, Step},
    },
    until::until,
};

const NOT_KEPT_ANYWHERE: u64 = 0;

pub async fn follow_the_printer(app: &App) -> Infallible {
    let work = app.timelapse();
    let left_open = work.job_left_open().map(|job| (NOT_KEPT_ANYWHERE, job));

    let mut recorder = Recorder::new(left_open, Duration::MAX);
    let mut snapshots = app.firmware().watch();
    let mut let_go = app.print().watch_what_is_let_go();
    let mut settings = work.settings.subscribe();
    let mut layers = None;

    loop {
        snapshots.mark_unchanged();
        let_go.mark_unchanged();

        let needs_layers = {
            let settings = settings.borrow_and_update();

            settings.enabled && settings.mode == TimelapseMode::LayerMacro
        };

        if needs_layers != layers.is_some() {
            layers = needs_layers.then(|| {
                app.firmware().hold(BTreeMap::from([(
                    PRINT_STATS.to_owned(),
                    Some(vec!["info".to_owned()]),
                )]))
            });
        }

        let (sight, layer) = app.print().sight_beside(layer_in);
        let is_printing = matches!(
            &sight,
            Sight::Printing(reading) if reading.stats.state == JobState::Printing
        );

        while let Some(entry) = recorder.look(&sight, app.host().now().unix) {
            match (entry.step, entry.job.end) {
                (Step::Ends, Some(end)) => work.a_print_ended(end.how),
                (step, _) => work.a_print_is_on(entry.job, step == Step::Begins),
            }
        }

        let moment = Moment {
            layer,
            is_printing,
            now: Instant::now(),
        };

        tell(app, work.look(moment, app.limits()));

        tokio::select! {
            _ = snapshots.changed() => {}
            _ = let_go.changed() => {}
            _ = settings.changed() => {}
            () = work.clock_is_set.notified() => {}
            () = until(work.next_tick()) => {}
        }
    }
}

fn layer_in(snapshot: &Snapshot) -> Option<u32> {
    let has_layers = snapshot
        .status
        .raw(PRINT_STATS)
        .is_some_and(|stats| stats.get("info").is_some());

    if !has_layers {
        return None;
    }

    let layer = snapshot
        .status
        .read::<PrintStats>(PRINT_STATS)?
        .info
        .current_layer;

    Some(layer.unwrap_or(0))
}
