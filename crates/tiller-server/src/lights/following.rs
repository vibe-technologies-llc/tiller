use std::{collections::BTreeMap, convert::Infallible, time::Duration};

use tiller_firmware::{Hold, Snapshot};
use tiller_protocol::{
    KlippyState,
    calls::{files::GcodeDetails, lights::StripKind, printer::ObjectSelection},
    lights::{Ended, PrinterSeen, Rgbw, Stage, StageNow},
    objects::{
        CONFIGFILE, HEATERS, Heater, Heaters, JobState, LightSettings, LightStrip, PRINT_STATS,
        PrintStats, VIRTUAL_SDCARD, VirtualSdcard,
    },
};
use tokio::time::{Instant, timeout};

use super::state::{State, Strip};
use crate::{
    App,
    gcodes::printed::{details_of, progress_of},
    until::until,
};

const NEOPIXEL: &str = "neopixel";
const KINDS: [&str; 2] = [NEOPIXEL, "dotstar"];
const LOOK_FOR_THE_METADATA_EVERY: Duration = Duration::from_secs(10);
const STEPS_OF_PROGRESS: f64 = 1000.0;

pub async fn follow_the_printer(app: &App) -> Infallible {
    let mut following = Following::default();
    let mut snapshots = app.firmware().watch();
    let mut woken = app.lights().woken();

    loop {
        snapshots.mark_unchanged();
        woken.mark_unchanged();

        following.hold(app);

        let mut next = following.look(app, Instant::now());

        if following.learns_something(app).await {
            next = following.look(app, Instant::now());
        }

        tokio::select! {
            _ = snapshots.changed() => {}
            _ = woken.changed() => {}
            () = until(next) => {}
        }
    }
}

#[derive(Default)]
struct Following {
    selection: ObjectSelection,
    hold: Option<Hold>,
    file: String,
    details: Option<GcodeDetails>,
    details_asked_at: Option<Instant>,
    has_white: Option<BTreeMap<String, bool>>,
    job: Option<JobState>,
    end: Option<(Stage, Ended, Instant)>,
    has_looked: bool,
    is_print_followed: bool,
}

impl Following {
    fn hold(&mut self, app: &App) {
        self.is_print_followed = app.lights().read(State::is_any_used);

        let selection = app
            .firmware()
            .read(|snapshot| selection_for(snapshot, self.is_print_followed));

        if self.selection != selection {
            self.hold = (!selection.is_empty()).then(|| app.firmware().hold(selection.clone()));
            self.selection = selection;
        }
    }

    async fn learns_something(&mut self, app: &App) -> bool {
        let is_file_learned = self.learns_the_file(app).await;
        let are_channels_learned = self.learns_the_channels(app).await;

        is_file_learned || are_channels_learned
    }

    async fn learns_the_file(&mut self, app: &App) -> bool {
        let printed = app.firmware().read(|snapshot| {
            snapshot
                .status
                .read::<PrintStats>(PRINT_STATS)
                .filter(|print| print.state.is_active())
                .map(|print| print.filename)
        });

        let Some(file) = printed.filter(|_| self.is_print_followed) else {
            return false;
        };

        if self.file != file {
            self.file = file;
            self.details = None;
            self.details_asked_at = None;
        }

        let is_asked_lately = self
            .details_asked_at
            .is_some_and(|asked_at| asked_at.elapsed() < LOOK_FOR_THE_METADATA_EVERY);

        if self.details.is_some() || is_asked_lately {
            return false;
        }

        self.details_asked_at = Some(Instant::now());
        self.details = details_of(app, &self.file).await;

        self.details.is_some()
    }

    async fn learns_the_channels(&mut self, app: &App) -> bool {
        let (state, strips) = app
            .firmware()
            .read(|snapshot| (snapshot.state, strips_in(snapshot)));

        if state != KlippyState::Ready {
            self.has_white = None;

            return false;
        }

        if self.has_white.is_some() || strips.is_empty() {
            return false;
        }

        let settings = BTreeMap::from([(CONFIGFILE.to_owned(), Some(vec!["settings".to_owned()]))]);
        let asked = app.firmware().query(settings);

        if let Ok(Ok(answer)) = timeout(app.limits().klipper_tells_its_configuration, asked).await {
            let has_white = strips
                .into_iter()
                .map(|strip| {
                    let settings = answer.status.setting::<LightSettings>(&strip);
                    let has_white = has_white(&strip, settings);

                    (strip, has_white)
                })
                .collect();

            self.has_white = Some(has_white);
        }

        self.has_white.is_some()
    }

    fn look(&mut self, app: &App, now: Instant) -> Option<Instant> {
        let (seen, strips, is_ready) = app.firmware().read(|snapshot| {
            (
                self.seen_in(snapshot),
                shown_by_the_strips(snapshot),
                snapshot.state == KlippyState::Ready,
            )
        });
        let is_job_known = seen.klippy == KlippyState::Ready;

        let lights = app.lights();
        let goes_out_after = lights.read(|state| state.settings().goes_out_after());
        let is_a_new_print = is_job_known
            && seen.job.is_active()
            && self.job.is_some_and(|before| !before.is_active());

        if is_job_known {
            self.job = Some(seen.job);
        }

        if !self.is_print_followed {
            self.end = None;
            self.job = None;
            self.has_looked = false;
        }

        let shows = self
            .is_print_followed
            .then(|| self.shows(&seen, now, goes_out_after))
            .flatten();

        let mut next_end = None;

        if let (Some((stage, Ended::Ago(_), since)), Some(after)) = (self.end, goes_out_after)
            && shows.is_some_and(|shows| shows.stage == stage)
        {
            next_end = Some(since + after);
        }

        let (has_changed, ends) = {
            let mut state = lights.state.lock();
            let mut has_changed = false;

            if let Some(shows) = shows
                && (is_a_new_print || state.shows() != Some(shows))
            {
                state.moved_to(shows, is_a_new_print);
                has_changed = true;
            }

            if !self.is_print_followed && state.shows().is_some() {
                state.forget_the_printer();
                has_changed = true;
            }

            has_changed |= self.note_the_strips(&mut state, strips, is_ready);

            let before = state.previews();
            let ends = state.end_old_previews(now);

            has_changed |= before != state.previews();

            (has_changed, ends)
        };

        if has_changed {
            lights.change(|_| ());
        }

        [next_end, ends].into_iter().flatten().min()
    }

    fn shows(
        &mut self,
        seen: &PrinterSeen,
        now: Instant,
        goes_out_after: Option<Duration>,
    ) -> Option<StageNow> {
        let shows = seen.shows()?;

        match seen.end() {
            None => self.end = None,

            Some(end) if self.end.is_none_or(|(known, ..)| known != end) => {
                let ended = if self.has_looked {
                    Ended::Ago(Duration::ZERO)
                } else {
                    Ended::BeforeWeLooked
                };

                self.end = Some((end, ended, now));
            }

            Some(_) => {}
        }

        self.has_looked = true;

        let Some((_, ended, since)) = self.end else {
            return Some(shows);
        };

        let ended = match ended {
            Ended::BeforeWeLooked => Ended::BeforeWeLooked,
            Ended::Ago(_) => Ended::Ago(now.saturating_duration_since(since)),
        };

        Some(shows.once_an_end_is_old(ended, goes_out_after))
    }

    fn seen_in(&self, snapshot: &Snapshot) -> PrinterSeen {
        let status = &snapshot.status;

        let print = status.read::<PrintStats>(PRINT_STATS);
        let has_everything = self
            .selection
            .iter()
            .filter(|(object, _)| snapshot.objects.contains(object))
            .all(|(object, _)| status.raw(object).is_some());

        if snapshot.state == KlippyState::Ready && (print.is_none() || !has_everything) {
            return PrinterSeen::default();
        }

        let print = print.unwrap_or_default();
        let card = status
            .read::<VirtualSdcard>(VIRTUAL_SDCARD)
            .unwrap_or_default();
        let details = self
            .details
            .as_ref()
            .filter(|_| self.file == print.filename);

        let progress = progress_of(&card, details);

        PrinterSeen {
            klippy: snapshot.state,
            job: print.state,
            has_extruded: print.print_duration > 0.0,
            progress: (progress * STEPS_OF_PROGRESS).floor() / STEPS_OF_PROGRESS,
            heaters: heaters_in(snapshot)
                .iter()
                .filter_map(|heater| status.read::<Heater>(heater))
                .collect(),
        }
    }

    fn note_the_strips(
        &self,
        state: &mut State,
        shown: BTreeMap<String, Vec<Rgbw>>,
        is_ready: bool,
    ) -> bool {
        let mut has_changed = false;

        for (id, strip) in state.klippers() {
            let is_there = is_ready && shown.contains_key(id);

            has_changed |= strip.is_there != is_there;
            strip.is_there = is_there;
        }

        for (id, pixels) in shown {
            let has_white = self
                .has_white
                .as_ref()
                .and_then(|known| known.get(&id).copied());
            let leds = u32::try_from(pixels.len()).ok();

            let strip = state.strip_or_insert(&id, || {
                has_changed = true;

                Strip::new(name_of(&id), StripKind::Klipper)
            });
            let has_white = has_white.unwrap_or(strip.has_white);

            has_changed |=
                strip.pixels != pixels || strip.leds != leds || strip.has_white != has_white;

            strip.pixels = pixels;
            strip.leds = leds;
            strip.has_white = has_white;
        }

        has_changed
    }
}

fn selection_for(snapshot: &Snapshot, is_print_followed: bool) -> ObjectSelection {
    let fields =
        |names: &[&str]| Some(names.iter().copied().map(str::to_owned).collect::<Vec<_>>());

    let strips = strips_in(snapshot)
        .into_iter()
        .map(|strip| (strip, fields(&["color_data"])));

    if !is_print_followed {
        return strips.collect();
    }

    let mut selection = BTreeMap::from([
        (
            PRINT_STATS.to_owned(),
            fields(&["filename", "state", "print_duration"]),
        ),
        (
            VIRTUAL_SDCARD.to_owned(),
            fields(&["progress", "file_position"]),
        ),
        (HEATERS.to_owned(), fields(&["available_heaters"])),
    ]);

    selection.extend(
        heaters_in(snapshot)
            .into_iter()
            .map(|heater| (heater, fields(&["temperature", "target"]))),
    );
    selection.extend(strips);

    selection
}

fn heaters_in(snapshot: &Snapshot) -> Vec<String> {
    snapshot
        .status
        .read::<Heaters>(HEATERS)
        .map_or_default(|heaters| heaters.available_heaters)
}

fn strips_in(snapshot: &Snapshot) -> Vec<String> {
    snapshot
        .objects
        .iter()
        .filter(|object| {
            object
                .split_once(' ')
                .is_some_and(|(kind, name)| KINDS.contains(&kind) && can_be_sent(name))
        })
        .cloned()
        .collect()
}

fn can_be_sent(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|letter| letter.is_alphanumeric() || matches!(letter, ' ' | '_' | '-' | '.'))
}

pub(super) fn name_of(strip: &str) -> &str {
    strip.split_whitespace().next_back().unwrap_or(strip)
}

fn shown_by_the_strips(snapshot: &Snapshot) -> BTreeMap<String, Vec<Rgbw>> {
    strips_in(snapshot)
        .into_iter()
        .filter_map(|strip| {
            let shown = snapshot.status.read::<LightStrip>(&strip)?;
            let pixels = shown.color_data.into_iter().map(Rgbw::of_levels).collect();

            Some((strip, pixels))
        })
        .collect()
}

fn has_white(strip: &str, settings: Option<LightSettings>) -> bool {
    let orders = settings.map_or_default(|settings| settings.color_order);

    strip.starts_with(NEOPIXEL) && orders.iter().any(|order| order.contains('W'))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const AFTER: Duration = Duration::from_mins(10);

    fn seen(job: JobState) -> PrinterSeen {
        PrinterSeen {
            klippy: KlippyState::Ready,
            job,
            ..PrinterSeen::default()
        }
    }

    #[tokio::test]
    async fn an_end_that_was_seen_shows_for_a_while_and_one_from_before_never() {
        let start = Instant::now();
        let mut following = Following::default();

        let mut stage = |job, after: Duration| {
            following
                .shows(&seen(job), start + after, Some(AFTER))
                .unwrap()
                .stage
        };

        assert_eq!(stage(JobState::Complete, Duration::ZERO), Stage::Idle);
        assert_eq!(
            stage(JobState::Printing, Duration::from_mins(1)),
            Stage::Printing
        );
        assert_eq!(
            stage(JobState::Complete, Duration::from_mins(2)),
            Stage::Done
        );
        assert_eq!(
            stage(JobState::Complete, Duration::from_mins(11)),
            Stage::Done
        );
        assert_eq!(
            stage(JobState::Complete, Duration::from_mins(12)),
            Stage::Idle
        );
        assert_eq!(
            stage(JobState::Error, Duration::from_mins(13)),
            Stage::Failed
        );
    }

    #[tokio::test]
    async fn warming_up_after_a_print_does_not_begin_its_end_anew() {
        let start = Instant::now();
        let mut following = Following::default();
        let warming = PrinterSeen {
            heaters: vec![Heater {
                temperature: 30.0,
                target: 200.0,
                power: 1.0,
            }],
            ..seen(JobState::Complete)
        };

        following.shows(&seen(JobState::Printing), start, Some(AFTER));
        following.shows(&seen(JobState::Complete), start, Some(AFTER));

        let while_warming = following.shows(&warming, start + AFTER / 2, Some(AFTER));
        let afterwards = following.shows(&seen(JobState::Complete), start + AFTER, Some(AFTER));

        assert_eq!(while_warming.unwrap().stage, Stage::Heating);
        assert_eq!(afterwards.unwrap().stage, Stage::Idle);
    }

    #[test]
    fn a_strip_has_white_where_the_order_of_its_colours_says_so() {
        let settings = |order: &str| serde_json::from_value(json!({"color_order": order})).ok();

        assert!(has_white("neopixel case", settings("GRBW")));
        assert!(!has_white("neopixel case", settings("GRB")));
        assert!(!has_white("neopixel case", None));
        assert!(!has_white("dotstar case", settings("GRBW")));
    }

    #[test]
    fn strips_are_found_by_their_kind_and_only_with_a_name_that_can_be_sent() {
        let snapshot = Snapshot {
            objects: [
                "neopixel case",
                "dotstar Logo_1",
                "led lamp",
                "neopixel a\"b",
            ]
            .map(str::to_owned)
            .to_vec(),
            ..Snapshot::default()
        };

        assert_eq!(strips_in(&snapshot), ["neopixel case", "dotstar Logo_1"]);
        assert_eq!(name_of("neopixel my case"), "case");
    }
}
