mod painted;
mod script;

use std::{collections::BTreeMap, convert::Infallible};

use tiller_firmware::{FirmwareError, Request};
use tiller_protocol::{
    KlippyState,
    lights::Rgbw,
    objects::{LightStrip, PRINT_STATS, PrintStats},
};
use tokio::time::{Instant, timeout};

use self::{
    painted::{Painted, Seen},
    script::{Change, script_of},
};
use super::following::name_of;
use crate::{App, until::until};

pub async fn light(app: &App) -> Infallible {
    let mut painter = Painter::default();
    let mut snapshots = app.firmware().watch();
    let mut woken = app.lights().woken();

    loop {
        snapshots.mark_unchanged();
        woken.mark_unchanged();

        let next = painter.paint_once(app).await;

        tokio::select! {
            _ = snapshots.changed() => {}
            _ = woken.changed() => {}
            () = until(next) => {}
        }
    }
}

#[derive(Default)]
struct Painter {
    strips: BTreeMap<String, Painted>,
    sent_at: Option<Instant>,
    settled_at: Option<Instant>,
    refused_until: Option<Instant>,
    is_cut_short: bool,
    is_printing: bool,
    lines_in_this_print: usize,
}

struct Planned {
    strip: String,
    changes: Vec<Change>,
    is_pressed: bool,
    is_another_stage: bool,
}

impl Painter {
    async fn paint_once(&mut self, app: &App) -> Option<Instant> {
        if !self.look_at_klipper(app) {
            return None;
        }

        let settled_at = self.settled_at.filter(|at| Instant::now() < *at);

        if settled_at.is_none() {
            self.look_for_changes_from_outside(app).await;
        }

        let sends_at = self.send_what_may_be_sent(app).await;

        [settled_at, sends_at].into_iter().flatten().min()
    }

    fn look_at_klipper(&mut self, app: &App) -> bool {
        let (is_ready, says_it_prints) = app.firmware().read(|snapshot| {
            let says_it_prints = snapshot
                .status
                .read::<PrintStats>(PRINT_STATS)
                .is_some_and(|print| print.state.is_active());

            (snapshot.state == KlippyState::Ready, says_it_prints)
        });

        let is_printing = says_it_prints || app.print().current().is_some();

        if is_printing && !self.is_printing {
            self.lines_in_this_print = 0;
        }

        self.is_printing = is_printing;

        if !is_ready {
            self.strips.clear();
            self.refused_until = None;
            self.is_cut_short = false;
        }

        is_ready
    }

    async fn look_for_changes_from_outside(&mut self, app: &App) {
        let suspects = self.painted_over(&shown_now(app, &self.strips));

        if suspects.is_empty() {
            return;
        }

        let asked = app.firmware().query(
            suspects
                .iter()
                .map(|strip| (strip.clone(), Some(vec!["color_data".to_owned()])))
                .collect(),
        );

        let Ok(Ok(answer)) = timeout(app.limits().klipper_says_whether_it_prints, asked).await
        else {
            return;
        };

        let told = suspects
            .into_iter()
            .filter_map(|strip| {
                let pixels = pixels_of(&answer.status.read::<LightStrip>(&strip)?);

                Some((strip, pixels))
            })
            .collect();

        for strip in self.painted_over(&told) {
            self.strips.remove(&strip);
            app.lights()
                .change(|state| state.was_changed_outside(&strip));
        }
    }

    fn painted_over(&self, shown: &BTreeMap<String, Vec<Rgbw>>) -> Vec<String> {
        shown
            .iter()
            .filter(|(strip, pixels)| {
                self.strips
                    .get(*strip)
                    .is_some_and(|painted| painted.was_painted_over_by(pixels))
            })
            .map(|(strip, _)| strip.clone())
            .collect()
    }

    fn plan(&mut self, app: &App) -> Vec<Planned> {
        let now = Instant::now();
        let is_settled = self.settled_at.is_none_or(|at| at <= now);

        let strips = app.lights().read(|state| {
            state
                .klippers_there()
                .map(|(id, strip)| {
                    let seen = Seen {
                        pixels: strip.pixels.clone(),
                        has_white: strip.has_white,
                        wanted: state.wanted(id, now),
                        stage: state.shows().map(|shows| shows.stage),
                        is_settled,
                    };

                    (id.clone(), seen, state.is_pressed(id))
                })
                .collect::<Vec<_>>()
        });

        let mut planned = Vec::new();

        for (strip, seen, is_pressed) in strips {
            let painted = self.strips.entry(strip.clone()).or_default();
            let changes = painted.changes_to(&seen);

            if !changes.is_empty() {
                planned.push(Planned {
                    strip,
                    changes,
                    is_pressed,
                    is_another_stage: painted.stage != seen.stage,
                });
                continue;
            }

            painted.is_as_wanted(&seen);

            if is_pressed {
                app.lights().quietly(|state| state.press_is_shown(&strip));
            }
        }

        planned
    }

    async fn send_what_may_be_sent(&mut self, app: &App) -> Option<Instant> {
        let mut planned = self.plan(app);

        if planned.is_empty() {
            self.is_cut_short = false;
            return None;
        }

        let is_pressed = planned.iter().any(|planned| planned.is_pressed);
        let settled_at = self.settled_at.filter(|_| !is_pressed);

        let sends_at = [
            self.refused_until,
            settled_at,
            self.may_send_at(app, is_pressed),
        ]
        .into_iter()
        .flatten()
        .max()
        .filter(|at| Instant::now() < *at);

        if sends_at.is_some() {
            return sends_at;
        }

        planned.retain(|planned| planned.is_pressed == is_pressed);
        planned.sort_by_key(|planned| !planned.is_another_stage);

        let room = self.room(app, is_pressed, planned[0].is_another_stage);

        if room == 0 {
            return None;
        }

        self.send(app, planned, room, is_pressed).await;

        Some(Instant::now())
    }

    fn may_send_at(&self, app: &App, is_pressed: bool) -> Option<Instant> {
        let limits = &app.limits().lights;

        let rest = match (self.is_printing, is_pressed || self.is_cut_short) {
            (false, _) => limits.rest_while_idle,
            (true, true) => limits.rest_after_a_press,
            (true, false) => limits.rest_in_a_print,
        };

        self.sent_at.map(|sent_at| sent_at + rest)
    }

    fn room(&self, app: &App, is_pressed: bool, is_another_stage: bool) -> usize {
        let limits = &app.limits().lights;

        if !self.is_printing || is_pressed {
            return limits.lines_in_a_script;
        }

        let kept_back = if is_another_stage {
            0
        } else {
            limits.lines_kept_for_stages
        };

        limits
            .lines_in_a_print
            .saturating_sub(kept_back)
            .saturating_sub(self.lines_in_this_print)
            .min(limits.lines_in_a_script)
    }

    async fn send(&mut self, app: &App, planned: Vec<Planned>, room: usize, is_pressed: bool) {
        let mut script = String::new();
        let mut left = room;
        let mut is_cut_short = false;
        let mut sent = Vec::new();

        for Planned {
            strip, mut changes, ..
        } in planned
        {
            is_cut_short |= changes.len() > left;
            changes.truncate(left);
            left -= changes.len();

            script.push_str(&script_of(name_of(&strip), &changes));
            sent.push((strip, changes));
        }

        self.sent_at = Some(Instant::now());
        self.is_cut_short = is_cut_short && !is_pressed;

        if self.is_printing && !is_pressed {
            self.lines_in_this_print += room - left;
        }

        let answered = app.firmware().ask(Request::RunScript(&script)).await;

        self.settled_at = Some(Instant::now() + app.limits().lights.klipper_shows_within);

        match answered {
            Ok(_) => self.is_lit(app, sent),
            Err(error) => self.is_refused(app, sent, &error),
        }
    }

    fn is_lit(&mut self, app: &App, sent: Vec<(String, Vec<Change>)>) {
        let had_trouble = app
            .lights()
            .read(|state| sent.iter().any(|(strip, _)| state.has_trouble(strip)));

        if had_trouble {
            app.lights().change(|state| {
                for (strip, _) in &sent {
                    state.set_trouble(strip, None);
                }
            });
        }

        for (strip, changes) in sent {
            if let Some(painted) = self.strips.get_mut(&strip) {
                painted.take(&changes);
            }
        }
    }

    fn is_refused(&mut self, app: &App, sent: Vec<(String, Vec<Change>)>, error: &FirmwareError) {
        tracing::debug!(%error, "klipper did not set the lights");

        self.refused_until = Some(Instant::now() + app.limits().lights.rest_after_a_refusal);

        if let FirmwareError::Refused { .. } = error {
            app.lights().change(|state| {
                for (strip, _) in sent {
                    state.set_trouble(&strip, Some(error.to_string()));
                }
            });
        }
    }
}

fn shown_now(app: &App, strips: &BTreeMap<String, Painted>) -> BTreeMap<String, Vec<Rgbw>> {
    app.firmware().read(|snapshot| {
        strips
            .keys()
            .filter_map(|strip| {
                let shown = snapshot.status.read::<LightStrip>(strip)?;

                Some((strip.clone(), pixels_of(&shown)))
            })
            .collect()
    })
}

fn pixels_of(shown: &LightStrip) -> Vec<Rgbw> {
    shown
        .color_data
        .iter()
        .copied()
        .map(Rgbw::of_levels)
        .collect()
}
