mod words;

use std::{convert::Infallible, iter, time::Duration};

use hyper::{
    Request,
    header::{ACCEPT, CONTENT_TYPE},
};
use parking_lot::Mutex;
use serde_json::{Value, json};
use tiller_config::WledSection;
use tiller_protocol::{
    calls::{
        lights::StripFollows,
        wled::{WledStatus, WledStrip},
    },
    lights::Rgbw,
};
use tokio::{sync::Mutex as TurnMutex, time::Instant};

use self::words::{Answer, WledState, dark, light_by_light, one_segment, picture};
use super::{LightTrouble, StripError, id_of_wled, state::Wanted};
use crate::{
    App, Limits, WayOut, api_error::in_full, power::origin_of, until::until, way_out::Origin,
};

const STATE_AND_INFO: &str = "/json/si";
const JSON: &str = "application/json";
const LARGEST_ANSWER: usize = 64 * 1024;
const BRIGHTEST: i64 = 255;
const UNKNOWN: i64 = -1;
const STAYS_FRESH: Duration = Duration::from_secs(1);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    On { preset: i64 },
    Off,
}

pub struct Controller {
    pub name: String,
    pub id: String,
    section: WledSection,
    origin: Origin,
    way_out: WayOut,
    within: Duration,
    turn: TurnMutex<()>,
    last: Mutex<Last>,
}

#[derive(Default)]
struct Last {
    answer: Option<Answer>,
    trouble: Option<String>,
    colours: Vec<Rgbw>,
}

impl Controller {
    pub fn new(name: &str, section: WledSection, way_out: WayOut, limits: &Limits) -> Self {
        Self {
            name: name.to_owned(),
            id: id_of_wled(name),
            origin: origin_of(&section.address, false),
            section,
            way_out,
            within: limits.lights.wled_answer,
            turn: TurnMutex::new(()),
            last: Mutex::new(Last::default()),
        }
    }

    pub fn told(&self) -> WledStrip {
        let last = self.last.lock();
        let state = last.answer.as_ref().map(|answer| &answer.state);
        let preset = state.map_or(UNKNOWN, |state| state.ps.max(UNKNOWN));

        let of_a_preset = |setting| {
            state
                .filter(|_| preset > 0)
                .and_then(|state| state.of_the_first_segment(setting))
                .unwrap_or(UNKNOWN)
        };

        WledStrip {
            strip: self.name.clone(),
            status: if state.is_some_and(|state| state.on) {
                WledStatus::On
            } else {
                WledStatus::Off
            },
            chain_count: last.leds(),
            preset,
            brightness: state.map_or(BRIGHTEST, |state| state.bri),
            intensity: of_a_preset("ix"),
            speed: of_a_preset("sx"),
            error: last
                .trouble
                .as_ref()
                .map(|trouble| format!("WLED: Error {trouble}")),
        }
    }

    pub fn is_on(&self) -> bool {
        self.last
            .lock()
            .answer
            .as_ref()
            .is_some_and(|answer| answer.state.on)
    }

    pub async fn switch(
        &self,
        app: &App,
        asked: Asked,
        by: StripFollows,
    ) -> Result<(), StripError> {
        let _turn = self.turn.lock().await;

        self.know_it(app).await?;

        let preset = match asked {
            Asked::Off => {
                self.command(app, dark(), by).await?;
                return Ok(());
            }

            Asked::On { preset } if preset >= 0 => Some(preset),
            Asked::On { .. } => self
                .section
                .initial_preset
                .map(tiller_config::WledPreset::get),
        };

        let request = match preset {
            Some(preset) => json!({"on": true, "ps": preset}),
            None => one_segment(self.leds(), self.initial_colour(), &self.state()),
        };

        self.command(app, request, by).await
    }

    pub async fn control(
        &self,
        app: &App,
        [brightness, intensity, speed]: [i64; 3],
        by: StripFollows,
    ) -> Result<(), StripError> {
        let _turn = self.turn.lock().await;

        self.know_it(app).await?;

        let state = self.state();

        if !state.on {
            return Ok(());
        }

        let mut request = json!({"tt": 0});
        let mut segment = json!({});

        if (1..=BRIGHTEST).contains(&brightness) {
            request["bri"] = json!(brightness);
            segment["bri"] = json!(brightness);
        }

        for (setting, value) in [("ix", intensity), ("sx", speed)] {
            if (0..=BRIGHTEST).contains(&value) {
                segment[setting] = json!(value);
            }
        }

        if state.ps > 0 && segment != json!({}) {
            request["seg"] = segment;
        }

        if request == json!({"tt": 0}) {
            return Ok(());
        }

        self.command(app, request, by).await
    }

    pub async fn colour(
        &self,
        app: &App,
        colour: Rgbw,
        index: Option<i64>,
        is_sent: bool,
    ) -> Result<(), StripError> {
        let _turn = self.turn.lock().await;

        self.know_it(app).await?;

        let leds = self.leds();
        let colours = {
            let mut last = self.last.lock();

            last.colours.resize(leds as usize, Rgbw::DARK);

            match index {
                None => last.colours.fill(colour),

                Some(index) => {
                    let light = usize::try_from(index - 1)
                        .ok()
                        .and_then(|light| last.colours.get_mut(light))
                        .ok_or(StripError::NoSuchLight { index, leds })?;

                    *light = colour;
                }
            }

            last.colours.clone()
        };

        if !is_sent {
            return Ok(());
        }

        let first = colours.first().copied().unwrap_or_default();
        let is_even = colours.iter().all(|colour| *colour == first);
        let ground = one_segment(leds, first, &self.state());

        self.command(app, ground, StripFollows::Outside).await?;

        if !is_even {
            for request in light_by_light(&colours) {
                self.command(app, request, StripFollows::Outside).await?;
            }
        }

        Ok(())
    }

    async fn know_it(&self, app: &App) -> Result<(), StripError> {
        if self.last.lock().answer.is_none() {
            self.exchange(app, None).await?;
        }

        Ok(())
    }

    async fn command(&self, app: &App, request: Value, by: StripFollows) -> Result<(), StripError> {
        self.exchange(app, Some(request)).await?;
        app.lights()
            .change(|state| state.was_commanded(&self.id, by));

        Ok(())
    }

    async fn exchange(&self, app: &App, request: Option<Value>) -> Result<Answer, LightTrouble> {
        let answered = self.ask(request).await;

        let trouble = answered.as_ref().err().map(|trouble| in_full(trouble));

        {
            let mut last = self.last.lock();

            if let Some(trouble) = &trouble {
                if last.trouble.is_none() {
                    tracing::warn!(strip = self.name, trouble, "a WLED does not answer");
                }
            } else if last.trouble.is_some() {
                tracing::info!(strip = self.name, "a WLED answers again");
            }

            last.trouble.clone_from(&trouble);

            if let Ok(answer) = &answered {
                last.answer = Some(answer.clone());
            }
        }

        app.lights().change(|state| {
            if let Some(strip) = state.strip_mut(&self.id) {
                strip.is_there = trouble.is_none();
                strip.trouble = trouble;

                if let Ok(Answer { state, info }) = &answered {
                    let leds = info.leds.usable();

                    strip.leds = Some(leds);
                    strip.has_white = info.leds.has_white();
                    strip.pixels = state.pixels(leds);
                }
            }
        });

        answered
    }

    async fn ask(&self, request: Option<Value>) -> Result<Answer, LightTrouble> {
        let (builder, body) = match request {
            None => (Request::get(STATE_AND_INFO), Vec::new()),

            Some(mut request) => {
                request["v"] = json!(true);

                (
                    Request::post(STATE_AND_INFO).header(CONTENT_TYPE, JSON),
                    request.to_string().into_bytes(),
                )
            }
        };

        let answered = self
            .way_out
            .send(
                &self.origin,
                builder.header(ACCEPT, JSON),
                body,
                LARGEST_ANSWER,
                self.within,
            )
            .await?;

        if !answered.status.is_success() {
            return Err(LightTrouble::Answered(answered.status));
        }

        serde_json::from_slice(&answered.body?).map_err(|_| LightTrouble::Unreadable)
    }

    fn leds(&self) -> u32 {
        self.last.lock().leds()
    }

    fn state(&self) -> WledState {
        self.last
            .lock()
            .answer
            .as_ref()
            .map_or_default(|answer| answer.state.clone())
    }

    fn initial_colour(&self) -> Rgbw {
        let section = &self.section;

        Rgbw::of_levels(
            [
                section.initial_red,
                section.initial_green,
                section.initial_blue,
                section.initial_white,
            ]
            .map(tiller_config::LightLevel::get),
        )
    }
}

impl Last {
    fn leds(&self) -> u32 {
        self.answer
            .as_ref()
            .map_or(0, |answer| answer.info.leds.usable())
    }
}

pub async fn light(app: &App, controller: &Controller) -> Infallible {
    let mut woken = app.lights().woken();
    let mut painter = Painter::default();

    loop {
        woken.mark_unchanged();

        let next = painter.look(app, controller).await;

        tokio::select! {
            _ = woken.changed() => {}
            () = until(Some(next)) => {}
        }
    }
}

#[derive(Default)]
struct Painter {
    sent: Option<Value>,
    ours: Option<Value>,
    before_the_preview: Option<Value>,
    uptime: u64,
    failures: u32,
    asked_at: Option<Instant>,
}

enum Step {
    Look,
    Paint(Value),
    GiveBack(Value),
    Rest,
}

impl Painter {
    async fn look(&mut self, app: &App, controller: &Controller) -> Instant {
        let limits = &app.limits().lights;
        let _turn = controller.turn.lock().await;

        let now = Instant::now();
        let is_pressed = app.lights().read(|state| state.is_pressed(&controller.id));

        let rest = if self.failures > 0 {
            self.rest_after_failures(app)
        } else {
            limits.rest_while_idle
        };

        if let Some(next) = self.asked_at.map(|asked_at| asked_at + rest)
            && now < next
            && !(is_pressed && self.failures > 0)
        {
            return next;
        }

        let looks_at = self
            .asked_at
            .map_or(now, |asked_at| asked_at + limits.look_at_a_wled_every);

        let step = match self.step(app, controller, now) {
            Step::Rest if looks_at <= now => Step::Look,
            step => step,
        };

        if is_pressed {
            app.lights()
                .quietly(|state| state.press_is_shown(&controller.id));
        }

        match step {
            Step::Rest => return looks_at,
            Step::Look => self.compare(app, controller).await,

            Step::Paint(request) => {
                let answered = controller.exchange(app, Some(request.clone())).await;

                self.note(answered.as_ref().ok());

                if let Ok(answer) = answered {
                    self.ours = Some(answer.state.fingerprint());
                    self.sent = Some(request);
                }
            }

            Step::GiveBack(request) => {
                let answered = controller.exchange(app, Some(request)).await;

                self.note(answered.as_ref().ok());

                if answered.is_ok() {
                    self.ours = None;
                    self.before_the_preview = None;
                }
            }
        }

        Instant::now()
    }

    fn rest_after_failures(&self, app: &App) -> Duration {
        let limits = &app.limits().lights;

        iter::successors(Some(limits.wled_again_after), |rest| Some(*rest * 2))
            .take_while(|rest| *rest < limits.wled_again_after_at_most)
            .chain(iter::repeat(limits.wled_again_after_at_most))
            .nth(self.failures.saturating_sub(1).min(32) as usize)
            .unwrap_or(limits.wled_again_after_at_most)
    }

    fn step(&mut self, app: &App, controller: &Controller, now: Instant) -> Step {
        if self.failures > 0 || controller.last.lock().answer.is_none() {
            return Step::Look;
        }

        let (wanted, has_white) = app.lights().read(|state| {
            let has_white = state
                .strip(&controller.id)
                .is_some_and(|strip| strip.has_white);

            (state.wanted(&controller.id, now), has_white)
        });

        match wanted {
            Wanted::Shown { parts, is_preview } => {
                if !is_preview {
                    self.before_the_preview = None;
                } else if self.ours.is_none() && self.before_the_preview.is_none() {
                    if self
                        .asked_at
                        .is_none_or(|asked_at| asked_at + STAYS_FRESH < now)
                    {
                        return Step::Look;
                    }

                    self.before_the_preview = Some(controller.state().as_a_request());
                }

                let request = picture(&parts, has_white, &controller.state());

                if self
                    .sent
                    .as_ref()
                    .is_some_and(|sent| is_as_sent(sent, &request))
                {
                    Step::Rest
                } else {
                    Step::Paint(request)
                }
            }

            Wanted::NotOurs | Wanted::LeftAlone => {
                self.sent = None;

                if let Some(before) = &self.before_the_preview {
                    return Step::GiveBack(before.clone());
                }

                if self.ours.is_some() && wanted == Wanted::NotOurs {
                    return Step::GiveBack(dark());
                }

                self.ours = None;

                Step::Rest
            }
        }
    }

    async fn compare(&mut self, app: &App, controller: &Controller) {
        let had_failed = self.failures > 0;
        let uptime_before = self.uptime;

        let answered = controller.exchange(app, None).await;

        self.note(answered.as_ref().ok());

        let Ok(answer) = answered else {
            return;
        };

        if self
            .ours
            .as_ref()
            .is_none_or(|ours| *ours == answer.state.fingerprint())
        {
            return;
        }

        self.sent = None;

        if had_failed || answer.info.uptime < uptime_before {
            return;
        }

        self.ours = None;
        self.before_the_preview = None;
        app.lights()
            .change(|state| state.was_changed_outside(&controller.id));
    }

    fn note(&mut self, answer: Option<&Answer>) {
        self.asked_at = Some(Instant::now());

        if let Some(answer) = answer {
            self.failures = 0;
            self.uptime = answer.info.uptime;
        } else {
            self.failures = self.failures.saturating_add(1);
            self.sent = None;
        }
    }
}

fn is_as_sent(sent: &Value, request: &Value) -> bool {
    let without_what_went = |request: &Value| {
        let mut request = request.clone();

        if let Some(Value::Array(segments)) = request.get_mut("seg") {
            segments.retain(|segment| segment["stop"] != 0);
        }

        request
    };

    without_what_went(sent) == without_what_went(request)
}
