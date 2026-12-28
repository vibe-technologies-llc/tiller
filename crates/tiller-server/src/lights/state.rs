use std::collections::{BTreeMap, BTreeSet};

use tiller_protocol::{
    calls::lights::{HeldLook, LightsStatus, StripFollows, StripKind, StripNow},
    lights::{
        LightsSettings, Look, Rgbw, ShownPart, StageLooks, StageNow, StripSettings, WHOLE_STRIP,
        picture_of,
    },
};
use tokio::time::Instant;

use super::StripError;

#[derive(Clone, Debug, PartialEq)]
pub enum Wanted {
    NotOurs,
    LeftAlone,
    Shown {
        parts: Vec<ShownPart>,
        is_preview: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Preview {
    pub settings: StripSettings,
    pub looks: Option<StageLooks>,
    pub now: StageNow,
    pub ends_at: Instant,
}

#[derive(Clone, Debug)]
pub struct Strip {
    pub name: String,
    pub kind: StripKind,
    pub is_there: bool,
    pub leds: Option<u32>,
    pub has_white: bool,
    pub pixels: Vec<Rgbw>,
    pub trouble: Option<String>,
    held: BTreeMap<String, Look>,
    left_alone_for: Option<StripFollows>,
    preview: Option<Preview>,
}

impl Strip {
    pub fn new(name: &str, kind: StripKind) -> Self {
        Self {
            name: name.to_owned(),
            kind,
            is_there: true,
            leds: None,
            has_white: false,
            pixels: Vec::new(),
            trouble: None,
            held: BTreeMap::new(),
            left_alone_for: None,
            preview: None,
        }
    }

    fn preview_at(&self, now: Instant) -> Option<&Preview> {
        self.preview
            .as_ref()
            .filter(|preview| now < preview.ends_at)
    }
}

#[derive(Debug, Default)]
pub struct State {
    settings: LightsSettings,
    shows: Option<StageNow>,
    strips: BTreeMap<String, Strip>,
    pressed: BTreeSet<String>,
    told_last: Option<LightsStatus>,
    answered_differently: bool,
}

impl State {
    pub fn new(settings: LightsSettings) -> Self {
        Self {
            settings,
            ..Self::default()
        }
    }

    pub fn settings(&self) -> &LightsSettings {
        &self.settings
    }

    pub fn replace_settings(&mut self, settings: LightsSettings) {
        let changed = self
            .strips
            .keys()
            .filter(|id| self.settings.strips.get(*id) != settings.strips.get(*id))
            .cloned()
            .collect::<Vec<_>>();

        for (id, strip) in &mut self.strips {
            if changed.contains(id) {
                let of_it = settings.strips.get(id).cloned().unwrap_or_default();

                strip.preview = None;
                strip.left_alone_for = None;
                strip
                    .held
                    .retain(|part, _| of_it.is_used && has_part(&of_it, part));
            }
        }

        self.pressed.extend(changed);
        self.settings = settings;
    }

    pub fn strip_mut(&mut self, id: &str) -> Option<&mut Strip> {
        self.strips.get_mut(id)
    }

    pub fn strip(&self, id: &str) -> Option<&Strip> {
        self.strips.get(id)
    }

    pub fn strip_or_insert(&mut self, id: &str, new: impl FnOnce() -> Strip) -> &mut Strip {
        self.strips.entry(id.to_owned()).or_insert_with(new)
    }

    pub fn klippers(&mut self) -> impl Iterator<Item = (&String, &mut Strip)> {
        self.strips
            .iter_mut()
            .filter(|(_, strip)| strip.kind == StripKind::Klipper)
    }

    pub fn klippers_there(&self) -> impl Iterator<Item = (&String, &Strip)> {
        self.strips
            .iter()
            .filter(|(_, strip)| strip.kind == StripKind::Klipper && strip.is_there)
    }

    pub fn has_trouble(&self, id: &str) -> bool {
        self.strips
            .get(id)
            .is_some_and(|strip| strip.trouble.is_some())
    }

    pub fn set_trouble(&mut self, id: &str, trouble: Option<String>) {
        if let Some(strip) = self.strips.get_mut(id) {
            strip.trouble = trouble;
        }
    }

    pub fn of_strip(&self, id: &str) -> StripSettings {
        self.settings.strips.get(id).cloned().unwrap_or_default()
    }

    pub fn shows(&self) -> Option<StageNow> {
        self.shows
    }

    pub fn is_any_used(&self) -> bool {
        self.strips.keys().any(|id| {
            self.settings
                .strips
                .get(id)
                .is_some_and(|strip| strip.is_used)
        })
    }

    pub fn forget_the_printer(&mut self) {
        self.shows = None;
    }

    pub fn previews(&self) -> usize {
        self.strips
            .values()
            .filter(|strip| strip.preview.is_some())
            .count()
    }

    pub fn is_known(&self, id: &str) -> bool {
        self.strips.contains_key(id) || self.settings.strips.contains_key(id)
    }

    pub fn moved_to(&mut self, now: StageNow, is_a_new_print: bool) {
        let is_another_stage = self.shows.is_some_and(|before| before.stage != now.stage);

        for strip in self.strips.values_mut() {
            if is_a_new_print {
                strip.held.clear();
                strip.left_alone_for = None;
            }

            if is_another_stage && strip.left_alone_for == Some(StripFollows::Outside) {
                strip.left_alone_for = None;
            }
        }

        self.shows = Some(now);
    }

    pub fn was_changed_outside(&mut self, id: &str) {
        let is_used = self.of_strip(id).is_used;

        if let Some(strip) = self.strips.get_mut(id) {
            strip.preview = None;

            if is_used && strip.left_alone_for.is_none() {
                strip.left_alone_for = Some(StripFollows::Outside);
            }
        }
    }

    pub fn was_commanded(&mut self, id: &str, by: StripFollows) {
        let is_used = self.of_strip(id).is_used;

        if let Some(strip) = self.strips.get_mut(id) {
            strip.preview = None;

            if is_used && strip.left_alone_for != Some(StripFollows::Person) {
                strip.left_alone_for = Some(by);
            }

            if by == StripFollows::Person {
                strip.held.clear();
            }
        }
    }

    pub fn press(&mut self, id: &str, part: Option<&str>, look: Look) -> Result<(), StripError> {
        let settings = self.used(id)?;
        let parts = named_parts(id, &settings, part)?;

        let Some(strip) = self.strips.get_mut(id) else {
            return Err(StripError::Unknown(id.to_owned()));
        };

        strip.preview = None;
        strip.left_alone_for = None;
        strip
            .held
            .extend(parts.into_iter().map(|part| (part, look)));
        self.pressed.insert(id.to_owned());

        Ok(())
    }

    pub fn release(&mut self, id: &str, part: Option<&str>) -> Result<(), StripError> {
        let settings = self.used(id)?;
        let parts = named_parts(id, &settings, part)?;

        let Some(strip) = self.strips.get_mut(id) else {
            return Err(StripError::Unknown(id.to_owned()));
        };

        strip.preview = None;
        strip.left_alone_for = None;
        strip.held.retain(|held, _| !parts.contains(held));
        self.pressed.insert(id.to_owned());

        Ok(())
    }

    pub fn apply(&mut self, name: &str) -> Result<(), StripError> {
        let scene = self
            .settings
            .scenes
            .iter()
            .find(|scene| scene.name == name)
            .cloned()
            .ok_or_else(|| StripError::SceneUnknown(name.to_owned()))?;

        for chosen in &scene.looks {
            if let Err(error) = self.press(&chosen.strip, chosen.part.as_deref(), chosen.look) {
                tracing::debug!(%error, "a look of the scene is skipped");
            }
        }

        Ok(())
    }

    pub fn preview(&mut self, id: &str, preview: Preview) -> Result<(), StripError> {
        let Some(strip) = self.strips.get_mut(id) else {
            return Err(StripError::Unknown(id.to_owned()));
        };

        strip.preview = Some(preview);
        self.pressed.insert(id.to_owned());

        Ok(())
    }

    pub fn end_preview(&mut self, id: &str) -> Result<(), StripError> {
        let Some(strip) = self.strips.get_mut(id) else {
            return Err(StripError::Unknown(id.to_owned()));
        };

        strip.preview = None;
        self.pressed.insert(id.to_owned());

        Ok(())
    }

    pub fn end_old_previews(&mut self, now: Instant) -> Option<Instant> {
        for (id, strip) in &mut self.strips {
            if strip.preview.is_some() && strip.preview_at(now).is_none() {
                strip.preview = None;
                self.pressed.insert(id.clone());
            }
        }

        self.strips
            .values()
            .filter_map(|strip| Some(strip.preview.as_ref()?.ends_at))
            .min()
    }

    pub fn is_pressed(&self, id: &str) -> bool {
        self.pressed.contains(id)
    }

    pub fn press_is_shown(&mut self, id: &str) {
        self.pressed.remove(id);
    }

    pub fn wanted(&self, id: &str, now: Instant) -> Wanted {
        let Some(strip) = self.strips.get(id) else {
            return Wanted::NotOurs;
        };
        let Some(leds) = strip.leds else {
            return Wanted::NotOurs;
        };

        if let Some(preview) = strip.preview_at(now) {
            let looks = preview.looks.as_ref().unwrap_or(&self.settings.looks);

            return Wanted::Shown {
                parts: picture_of(
                    &preview.settings,
                    looks,
                    &BTreeMap::new(),
                    preview.now,
                    leds,
                ),
                is_preview: true,
            };
        }

        let settings = self.of_strip(id);

        if !settings.is_used {
            return Wanted::NotOurs;
        }

        match self.shows {
            Some(shows) if strip.left_alone_for.is_none() => Wanted::Shown {
                parts: picture_of(&settings, &self.settings.looks, &strip.held, shows, leds),
                is_preview: false,
            },

            _ => Wanted::LeftAlone,
        }
    }

    pub fn begin_telling(&mut self, now: Instant) {
        self.told_last = Some(self.told(now));
        self.answered_differently = false;
    }

    pub fn answered(&mut self, now: Instant) -> LightsStatus {
        let status = self.told(now);

        if self.told_last.as_ref().is_some_and(|last| *last != status) {
            self.answered_differently = true;
        }

        status
    }

    pub fn next_to_tell(&mut self, now: Instant) -> Option<LightsStatus> {
        let status = self.told(now);
        let should_tell =
            self.answered_differently || self.told_last.as_ref().is_none_or(|last| *last != status);

        if !should_tell {
            return None;
        }

        self.told_last = Some(status.clone());
        self.answered_differently = false;

        Some(status)
    }

    pub fn told(&self, now: Instant) -> LightsStatus {
        let forgotten = self
            .settings
            .strips
            .keys()
            .filter(|id| !self.strips.contains_key(*id))
            .map(|id| {
                let (kind, name) = kind_and_name_of(id);

                let mut strip = Strip::new(name, kind);

                strip.is_there = false;

                (id, strip)
            })
            .collect::<Vec<_>>();

        let strips = self
            .strips
            .iter()
            .chain(forgotten.iter().map(|(id, strip)| (*id, strip)))
            .map(|(id, strip)| self.told_of(id, strip, now))
            .collect();

        let shows = self.shows.unwrap_or_default();

        LightsStatus {
            now: StageNow {
                stage: shows.stage,
                progress: (shows.progress * 100.0).floor() / 100.0,
            },
            strips,
            looks: self.settings.looks,
            goes_out_after_minutes: self.settings.goes_out_after_minutes,
            scenes: self.settings.scenes.clone(),
        }
    }

    fn told_of(&self, id: &str, strip: &Strip, now: Instant) -> StripNow {
        let settings = self.of_strip(id);

        let follows = if strip.preview_at(now).is_some() {
            StripFollows::Preview
        } else if !settings.is_used {
            StripFollows::Nothing
        } else if let Some(left_alone_for) = strip.left_alone_for {
            left_alone_for
        } else if strip.held.is_empty() {
            StripFollows::Print
        } else {
            StripFollows::Person
        };

        StripNow {
            strip: id.to_owned(),
            name: strip.name.clone(),
            kind: strip.kind,
            is_there: strip.is_there,
            leds: strip.leds,
            has_white: strip.has_white,
            follows,
            held: strip
                .held
                .iter()
                .map(|(part, look)| HeldLook {
                    part: (part != WHOLE_STRIP).then(|| part.clone()),
                    look: *look,
                })
                .collect(),
            pixels: strip.pixels.clone(),
            parts_beyond_the_end: strip.leds.map_or_default(|leds| {
                settings
                    .beyond(leds)
                    .map(|part| part.name.clone())
                    .collect()
            }),
            trouble: strip.trouble.clone(),
            settings,
        }
    }

    fn used(&self, id: &str) -> Result<StripSettings, StripError> {
        if !self.strips.contains_key(id) {
            return Err(StripError::Unknown(id.to_owned()));
        }

        let settings = self.of_strip(id);

        if settings.is_used {
            Ok(settings)
        } else {
            Err(StripError::NotUsed(id.to_owned()))
        }
    }
}

pub const WLED: &str = "wled";

pub fn kind_and_name_of(id: &str) -> (StripKind, &str) {
    let (section, name) = id.split_once(' ').unwrap_or((id, id));
    let kind = if section == WLED {
        StripKind::Wled
    } else {
        StripKind::Klipper
    };

    (kind, name)
}

fn has_part(settings: &StripSettings, part: &str) -> bool {
    if settings.parts.is_empty() {
        part == WHOLE_STRIP
    } else {
        settings.part(part).is_some()
    }
}

fn named_parts(
    strip: &str,
    settings: &StripSettings,
    part: Option<&str>,
) -> Result<Vec<String>, StripError> {
    match part {
        Some(part) if settings.part(part).is_some() => Ok(vec![part.to_owned()]),

        Some(part) => Err(StripError::PartUnknown {
            strip: strip.to_owned(),
            part: part.to_owned(),
        }),

        None if settings.parts.is_empty() => Ok(vec![WHOLE_STRIP.to_owned()]),
        None => Ok(settings
            .parts
            .iter()
            .map(|part| part.name.clone())
            .collect()),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tiller_protocol::lights::{LightPart, LightScene, SceneLook, Shows, Stage};

    use super::*;

    const CASE: &str = "neopixel case";
    const WHITE: Look = Look::in_one_colour(Shows::Still, Rgbw::rgb(255, 255, 255));

    fn part(name: &str, first: u32, last: u32) -> LightPart {
        LightPart {
            name: name.to_owned(),
            first,
            last,
            is_reversed: false,
            brightness: 100,
            always: None,
            looks: None,
        }
    }

    fn state_with(parts: Vec<LightPart>, is_used: bool) -> State {
        let mut state = State::new(LightsSettings {
            strips: BTreeMap::from([(
                CASE.to_owned(),
                StripSettings {
                    is_used,
                    parts,
                    ..StripSettings::default()
                },
            )]),
            ..LightsSettings::default()
        });

        state
            .strip_or_insert(CASE, || Strip::new("case", StripKind::Klipper))
            .leds = Some(4);
        state.moved_to(at(Stage::Printing, 0.5), true);

        state
    }

    fn at(stage: Stage, progress: f64) -> StageNow {
        StageNow { stage, progress }
    }

    fn follows(state: &State) -> StripFollows {
        state.told(Instant::now()).strips[0].follows
    }

    fn looks_of(state: &State) -> Vec<Look> {
        match state.wanted(CASE, Instant::now()) {
            Wanted::Shown { parts, .. } => parts.iter().map(|part| part.look).collect(),
            Wanted::NotOurs | Wanted::LeftAlone => Vec::new(),
        }
    }

    #[tokio::test]
    async fn a_strip_nobody_turned_on_is_left_as_it_is() {
        let mut state = state_with(vec![], false);

        assert_eq!(state.wanted(CASE, Instant::now()), Wanted::NotOurs);
        assert_eq!(follows(&state), StripFollows::Nothing);
        assert!(matches!(
            state.press(CASE, None, WHITE),
            Err(StripError::NotUsed(_))
        ));
    }

    #[tokio::test]
    async fn a_press_holds_until_it_is_released_or_the_next_print_begins() {
        let mut state = state_with(vec![part("logo", 1, 1), part("chamber", 2, 4)], true);

        let by_itself = looks_of(&state);

        state.press(CASE, Some("chamber"), WHITE).unwrap();

        assert_eq!(looks_of(&state), [by_itself[0], WHITE]);
        assert_eq!(follows(&state), StripFollows::Person);

        state.moved_to(at(Stage::Paused, 0.5), false);

        assert_eq!(looks_of(&state)[1], WHITE);

        state.release(CASE, Some("chamber")).unwrap();

        assert_eq!(follows(&state), StripFollows::Print);

        state.press(CASE, None, WHITE).unwrap();
        state.moved_to(at(Stage::Printing, 0.0), true);

        assert_eq!(looks_of(&state), by_itself);
    }

    #[tokio::test]
    async fn a_change_from_outside_holds_until_the_next_stage_and_a_press_ends_it() {
        let mut state = state_with(vec![], true);

        state.was_changed_outside(CASE);

        assert_eq!(state.wanted(CASE, Instant::now()), Wanted::LeftAlone);
        assert_eq!(follows(&state), StripFollows::Outside);

        state.moved_to(at(Stage::Printing, 0.6), false);

        assert_eq!(follows(&state), StripFollows::Outside);

        state.moved_to(at(Stage::Done, 1.0), false);

        assert_eq!(follows(&state), StripFollows::Print);

        state.was_changed_outside(CASE);
        state.press(CASE, None, WHITE).unwrap();

        assert_eq!(looks_of(&state), [WHITE]);
    }

    #[tokio::test]
    async fn a_person_commanding_the_controller_itself_outlasts_the_stages_of_a_print() {
        let mut state = state_with(vec![], true);

        state.was_commanded(CASE, StripFollows::Person);
        state.was_changed_outside(CASE);
        state.moved_to(at(Stage::Done, 1.0), false);

        assert_eq!(follows(&state), StripFollows::Person);

        state.moved_to(at(Stage::Heating, 0.0), true);

        assert_eq!(follows(&state), StripFollows::Print);
    }

    #[tokio::test]
    async fn a_preview_needs_no_strip_that_is_turned_on_and_ends_by_itself() {
        let mut state = state_with(vec![], false);
        let now = Instant::now();
        let ends_at = now + Duration::from_secs(20);

        state
            .preview(
                CASE,
                Preview {
                    settings: StripSettings::default(),
                    looks: None,
                    now: at(Stage::Done, 1.0),
                    ends_at,
                },
            )
            .unwrap();

        assert!(matches!(
            state.wanted(CASE, now),
            Wanted::Shown {
                is_preview: true,
                ..
            }
        ));
        assert_eq!(state.end_old_previews(now), Some(ends_at));

        state.press_is_shown(CASE);

        assert_eq!(state.wanted(CASE, ends_at), Wanted::NotOurs);
        assert_eq!(state.end_old_previews(ends_at), None);
        assert!(state.is_pressed(CASE));
    }

    #[tokio::test]
    async fn a_scene_sets_what_is_there_and_skips_what_is_gone() {
        let mut state = state_with(vec![part("logo", 1, 1)], true);
        let of = |strip: &str, part: Option<&str>| SceneLook {
            strip: strip.to_owned(),
            part: part.map(str::to_owned),
            look: WHITE,
        };

        state.settings.scenes.push(LightScene {
            name: "evening".to_owned(),
            looks: vec![
                of("wled gone", None),
                of(CASE, Some("gone")),
                of(CASE, Some("logo")),
            ],
        });

        assert!(matches!(
            state.apply("morning"),
            Err(StripError::SceneUnknown(_))
        ));

        state.apply("evening").unwrap();

        assert_eq!(looks_of(&state), [WHITE]);
    }

    #[tokio::test]
    async fn turning_a_strip_off_forgets_what_was_held_on_it() {
        let mut state = state_with(vec![], true);

        state.press(CASE, None, WHITE).unwrap();
        state.replace_settings(LightsSettings::default());

        assert_eq!(state.wanted(CASE, Instant::now()), Wanted::NotOurs);

        let mut used = LightsSettings::default();

        used.strips.entry(CASE.to_owned()).or_default().is_used = true;
        state.replace_settings(used);

        assert_eq!(follows(&state), StripFollows::Print);
    }

    #[tokio::test]
    async fn a_status_given_out_in_an_answer_is_told_again_even_if_the_lights_go_back() {
        let mut state = state_with(vec![], true);
        let now = Instant::now();

        state.begin_telling(now);

        assert!(state.next_to_tell(now).is_none());

        state.press(CASE, None, WHITE).unwrap();

        let in_between = state.answered(now);

        assert_eq!(in_between.strips[0].follows, StripFollows::Person);

        state.release(CASE, None).unwrap();

        let told = state.next_to_tell(now);

        assert_eq!(
            told.as_ref().map(|status| status.strips[0].follows),
            Some(StripFollows::Print)
        );
        assert!(state.next_to_tell(now).is_none());

        let again = state.answered(now);

        assert_eq!(again.strips[0].follows, StripFollows::Print);
        assert!(state.next_to_tell(now).is_none());
    }
}
