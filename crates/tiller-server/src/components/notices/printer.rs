use std::{collections::BTreeMap, convert::Infallible, pin::pin, time::Duration};

use tiller_files::RelativePath;
use tiller_klippy::{Hold, Snapshot};
use tiller_protocol::{
    KlippyState,
    calls::{files::GcodeDetails, notices::NoticeEvent, printer::ObjectSelection},
    objects::{
        DISPLAY_STATUS, DisplayStatus, FilamentSensor, GCODE_MOVE, GcodeMove, PRINT_STATS,
        VIRTUAL_SDCARD, VirtualSdcard,
    },
};
use tokio::time::Instant;

use crate::{
    ApiError, App,
    gcodes::record::Record,
    notices::{
        self, Interest, Kept, Outcome, Patience, Receiver, Seen, Shown, Watcher, WhyPaused,
        keep_what_was_told, what_was_told,
    },
    print::Sight,
    until::until,
};

const FILAMENT_SENSORS: [&str; 2] = ["filament_switch_sensor ", "filament_motion_sensor "];
const LONGEST_UNTIL_EVERYTHING_IS_SHOWN: Duration = Duration::from_secs(2);
const LOOK_FOR_THE_METADATA_EVERY: Duration = Duration::from_secs(10);
const LARGEST_SHARE: f64 = 99.0;

pub async fn watch(app: &App) -> Infallible {
    let mut receivers = app.notices().watch();
    let patience = Patience {
        keep_every: app.limits().keep_job_every,
        too_old: app.limits().notice_too_old_after,
        pause_lasts: app.limits().pause_worth_a_notice,
    };

    let kept = what_was_kept(app).await;
    let mut watcher = Watcher::after_a_start(kept, patience);

    loop {
        if !receivers.borrow_and_update().is_empty() {
            Box::pin(follow_the_printer(app, watcher)).await;
        }

        let _is_forgotten = save(app, None).await;

        while receivers.borrow_and_update().is_empty() {
            let _is_open = receivers.changed().await;
        }

        watcher = Watcher::for_a_first_receiver(patience);
    }
}

async fn follow_the_printer(app: &App, mut watcher: Watcher) {
    let mut receivers = app.notices().watch();
    let mut snapshots = app.klippy().watch();
    let mut let_go = app.print().watch_what_is_let_go();
    let mut held = Held::default();
    let mut facts = Facts::default();
    let mut save_again_at = None;

    loop {
        let all = receivers.borrow_and_update().clone();

        if all.is_empty() {
            return;
        }

        let interest = interest_of(&all);
        let selection = selection_for(&interest, &snapshots.borrow_and_update().objects);

        let_go.mark_unchanged();
        held.hold(app, selection);

        let wait_until = held.wait_for_everything(app);
        let mut look_again_at = None;

        if wait_until.is_none() {
            facts.learn(app, &interest).await;

            let (sight, shown) = app
                .print()
                .sight_beside(|snapshot| shown_in(snapshot, &facts));

            let seen = Seen { sight, shown };

            let Outcome {
                happenings,
                must_be_saved,
                look_again_in,
            } = watcher.look(&seen, &interest, app.host().now());

            if must_be_saved || save_again_at.is_some_and(|at| at <= Instant::now()) {
                save_again_at = save(app, watcher.kept())
                    .await
                    .is_err()
                    .then(|| Instant::now() + app.limits().save_again_after);
            }

            for happening in happenings {
                notices::tell(app, happening);
            }

            look_again_at = look_again_in.map(|rest| Instant::now() + rest);
        }

        let mut next_look = pin!(until(
            [wait_until, look_again_at, save_again_at]
                .into_iter()
                .flatten()
                .min()
        ));

        tokio::select! {
            () = &mut next_look => {}
            _ = snapshots.changed() => {}
            _ = let_go.changed() => {}
            _ = receivers.changed() => {}
        }
    }
}

async fn what_was_kept(app: &App) -> Option<Kept> {
    app.store()
        .read(|store| Ok(what_was_told(store)?))
        .await
        .inspect_err(|error| tracing::warn!(%error, "what notices told already was not read"))
        .ok()
        .flatten()
}

async fn save(app: &App, kept: Option<Kept>) -> Result<(), ApiError> {
    app.store()
        .write(move |store| Ok(keep_what_was_told(store, kept.as_ref())?))
        .await
        .inspect_err(|error| tracing::warn!(%error, "what notices told was not saved"))
}

fn interest_of(receivers: &[Receiver]) -> Interest {
    let wants = |event| {
        receivers
            .iter()
            .filter(move |receiver| receiver.listens_to(event))
    };

    Interest {
        first_layer: wants(NoticeEvent::FirstLayer).next().is_some(),
        shares: wants(NoticeEvent::Share)
            .flat_map(|receiver| receiver.shares.iter().copied())
            .collect(),
    }
}

fn selection_for(interest: &Interest, objects: &[String]) -> ObjectSelection {
    let fields =
        |names: &[&str]| Some(names.iter().copied().map(str::to_owned).collect::<Vec<_>>());

    let mut selection = BTreeMap::from([
        (PRINT_STATS.to_owned(), fields(&["message", "info"])),
        (DISPLAY_STATUS.to_owned(), fields(&["message"])),
    ]);

    selection.extend(
        objects
            .iter()
            .filter(|object| sensor_named_in(object).is_some())
            .map(|object| (object.clone(), None)),
    );

    if interest.first_layer {
        selection.insert(GCODE_MOVE.to_owned(), fields(&["gcode_position"]));
    }

    if !interest.shares.is_empty() {
        selection.insert(
            VIRTUAL_SDCARD.to_owned(),
            fields(&["progress", "file_position", "file_size"]),
        );
    }

    selection
}

fn sensor_named_in(object: &str) -> Option<&str> {
    FILAMENT_SENSORS
        .iter()
        .find_map(|kind| object.strip_prefix(kind))
}

#[derive(Default)]
struct Held {
    selection: ObjectSelection,
    hold: Option<Hold>,
    incomplete_since: Option<Instant>,
}

impl Held {
    fn hold(&mut self, app: &App, selection: ObjectSelection) {
        if self.hold.is_none() || self.selection != selection {
            self.hold = Some(app.klippy().hold(selection.clone()));
            self.selection = selection;
        }
    }

    fn wait_for_everything(&mut self, app: &App) -> Option<Instant> {
        if app.klippy().read(|snapshot| self.is_shown_in(snapshot)) {
            self.incomplete_since = None;
            return None;
        }

        let now = Instant::now();
        let deadline =
            *self.incomplete_since.get_or_insert(now) + LONGEST_UNTIL_EVERYTHING_IS_SHOWN;

        (now < deadline).then_some(deadline)
    }

    fn is_shown_in(&self, snapshot: &Snapshot) -> bool {
        snapshot.state != KlippyState::Ready
            || self
                .selection
                .iter()
                .filter(|(object, _)| snapshot.objects.contains(object))
                .all(|(object, fields)| {
                    snapshot.status.raw(object).is_some_and(|status| {
                        fields
                            .iter()
                            .flatten()
                            .all(|field| status.get(field).is_some())
                    })
                })
    }
}

#[derive(Default)]
struct Facts {
    file: String,
    details: Option<GcodeDetails>,
    asked_at: Option<Instant>,
}

impl Facts {
    async fn learn(&mut self, app: &App, interest: &Interest) {
        let Sight::Printing(print) = app.print().sight() else {
            return;
        };

        if !interest.first_layer && interest.shares.is_empty() {
            return;
        }

        if self.file != print.file {
            *self = Self {
                file: print.file,
                ..Self::default()
            };
        }

        let is_asked_lately = self
            .asked_at
            .is_some_and(|asked_at| asked_at.elapsed() < LOOK_FOR_THE_METADATA_EVERY);

        if self.details.is_some() || is_asked_lately {
            return;
        }

        self.asked_at = Some(Instant::now());
        self.details = details_of(app, &self.file).await;
    }
}

async fn details_of(app: &App, file: &str) -> Option<GcodeDetails> {
    let path = RelativePath::parse(file).ok()?;
    let files = app.files().all().clone();

    app.store()
        .read(move |store| {
            let record = Record::find(store, &files, &path)?;

            Ok(record.map(|record| record.metadata()).transpose()?)
        })
        .await
        .ok()
        .flatten()
        .map(|metadata| metadata.details)
}

fn shown_in(snapshot: &Snapshot, facts: &Facts) -> Shown {
    let status = &snapshot.status;
    let details = facts.details.as_ref();

    Shown {
        shut_down_because: snapshot.reason.clone(),
        why_paused: why_paused(snapshot),
        height: status
            .read::<GcodeMove>(GCODE_MOVE)
            .map_or_default(|motion| motion.gcode_position[2]),
        first_layer_height: details.and_then(|details| details.first_layer_height),
        share: status
            .read::<VirtualSdcard>(VIRTUAL_SDCARD)
            .map_or_default(|card| share_of(&card, details)),
    }
}

fn why_paused(snapshot: &Snapshot) -> WhyPaused {
    let status = &snapshot.status;

    let empty = snapshot.objects.iter().find_map(|object| {
        let name = sensor_named_in(object)?;
        let sensor = status.read::<FilamentSensor>(object)?;

        (sensor.enabled && !sensor.filament_detected).then(|| name.to_owned())
    });

    if let Some(sensor) = empty {
        return WhyPaused::FilamentOut { sensor };
    }

    status
        .read::<DisplayStatus>(DISPLAY_STATUS)
        .and_then(|display| display.message)
        .map(|message| message.trim().to_owned())
        .filter(|message| !message.is_empty())
        .map_or(WhyPaused::NotTold, WhyPaused::DisplaySays)
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
fn share_of(card: &VirtualSdcard, details: Option<&GcodeDetails>) -> u8 {
    let printed_part =
        details.and_then(|details| details.gcode_start_byte.zip(details.gcode_end_byte));

    let done = match printed_part {
        Some((start, end)) if start < end => {
            let position = card.file_position.clamp(start, end);

            (position - start) as f64 / (end - start) as f64
        }

        _ => card.progress,
    };

    (done * 100.0).clamp(0.0, LARGEST_SHARE) as u8
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn paused_with(status: Value) -> WhyPaused {
        let snapshot = Snapshot {
            objects: vec![
                "extruder".to_owned(),
                "filament_switch_sensor door".to_owned(),
                "filament_motion_sensor spool".to_owned(),
            ],
            status: serde_json::from_value(status).unwrap(),
            ..Snapshot::default()
        };

        why_paused(&snapshot)
    }

    #[test]
    fn an_empty_spool_is_the_reason_before_what_the_display_says() {
        let empty = json!({"enabled": true, "filament_detected": false});
        let ignored = json!({"enabled": false, "filament_detected": false});
        let display = json!({"message": " Change to red "});

        assert_eq!(
            paused_with(json!({
                "filament_switch_sensor door": ignored,
                "filament_motion_sensor spool": empty,
                "display_status": display
            })),
            WhyPaused::FilamentOut {
                sensor: "spool".to_owned()
            }
        );
        assert_eq!(
            paused_with(json!({
                "filament_switch_sensor door": ignored,
                "display_status": display
            })),
            WhyPaused::DisplaySays("Change to red".to_owned())
        );
        assert_eq!(
            paused_with(json!({"display_status": {"message": null}})),
            WhyPaused::NotTold
        );
    }

    #[test]
    fn a_share_is_counted_over_what_is_printed_and_never_reaches_the_end() {
        let card = VirtualSdcard {
            progress: 0.5,
            file_position: 550,
            ..VirtualSdcard::default()
        };
        let details = GcodeDetails {
            gcode_start_byte: Some(500),
            gcode_end_byte: Some(1000),
            ..GcodeDetails::default()
        };
        let whole = VirtualSdcard {
            progress: 1.0,
            ..VirtualSdcard::default()
        };

        assert_eq!(share_of(&card, None), 50);
        assert_eq!(share_of(&card, Some(&details)), 10);
        assert_eq!(share_of(&whole, None), 99);
    }
}
