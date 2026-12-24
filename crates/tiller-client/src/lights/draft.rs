use std::collections::BTreeMap;

use tiller_protocol::{
    calls::lights::{LightsStatus, PreviewLights, SaveLooks, SaveScene, SaveStrip, StripNow},
    lights::{
        LightPart, LightScene, LightsError, LightsSettings, Look, MOST_PARTS, Rgbw, SceneLook,
        Shows, Stage, StageLooks, StageNow, StripSettings,
    },
};

use super::{
    LightsEdit, LightsKey, LightsReason, LightsSubject, TypedColour,
    words::{EVERY_LOOK, strip_called},
};

const WHITE: Rgbw = Rgbw::rgb(255, 255, 255);
const LENGTH_NOT_KNOWN: u32 = 10;

pub(super) const AS_THE_PRINT: usize = 0;
pub(super) const ALWAYS_THE_SAME: usize = 1;
pub(super) const ITS_OWN: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Edited {
    Strip {
        strip: String,
        settings: StripSettings,
    },
    Stages {
        looks: StageLooks,
        goes_out_after_minutes: u32,
    },
    Scene {
        instead_of: Option<String>,
        name: String,
        targets: Vec<Target>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Target {
    pub strip: String,
    pub part: Option<String>,
    pub look: Option<Look>,
}

#[derive(Clone, Debug)]
pub(super) struct Draft {
    pub edited: Edited,
    began: Edited,
    pub picked: usize,
    pub shows: StageNow,
    pub typed: BTreeMap<LightsKey, String>,
    pub is_being_kept: bool,
    pub number: u64,
}

#[derive(Clone, Debug)]
pub(crate) enum Keeping {
    Strip(SaveStrip),
    Stages(SaveLooks),
    Scene(SaveScene),
}

impl Draft {
    pub fn of(subject: &LightsSubject, status: &LightsStatus, number: u64) -> Option<Self> {
        let edited = Edited::kept(subject, status)?;
        let shows = match subject {
            LightsSubject::Scene(_) => status.now,

            LightsSubject::Strip(_) | LightsSubject::Stages => StageNow {
                stage: Stage::Printing,
                progress: 0.5,
            },
        };

        Some(Self {
            began: edited.clone(),
            edited,
            picked: 0,
            shows,
            typed: BTreeMap::new(),
            is_being_kept: false,
            number,
        })
    }

    pub fn is_changed(&self) -> bool {
        self.edited != self.began || !self.typed.is_empty()
    }

    pub fn was_changed_elsewhere(&self, status: &LightsStatus) -> bool {
        let is_the_same = match &self.began {
            Edited::Strip { strip, settings } => strip_called(status, strip).is_none_or(|now| {
                now.settings.clone()
                    == StripSettings {
                        is_used: now.settings.is_used,
                        ..settings.clone()
                    }
            }),

            Edited::Stages {
                looks,
                goes_out_after_minutes,
            } => *looks == status.looks && *goes_out_after_minutes == status.goes_out_after_minutes,

            Edited::Scene {
                instead_of: Some(name),
                ..
            } => Edited::kept(&LightsSubject::Scene(Some(name.clone())), status)
                .is_some_and(|now| now == self.began),

            Edited::Scene {
                instead_of: None, ..
            } => true,
        };

        !is_the_same
    }

    pub fn has_white(&self, status: &LightsStatus) -> bool {
        let has_white =
            |strip: &str| strip_called(status, strip).is_some_and(|strip| strip.has_white);

        match &self.edited {
            Edited::Strip { strip, .. } => has_white(strip),
            Edited::Stages { .. } => status.strips.iter().any(|strip| strip.has_white),

            Edited::Scene { targets, .. } => targets
                .get(self.picked)
                .is_some_and(|target| has_white(&target.strip)),
        }
    }

    pub fn look(&self) -> Option<Look> {
        match &self.edited {
            Edited::Strip { settings, .. } => {
                let part = settings.parts.get(self.picked)?;

                part.always
                    .or_else(|| Some(part.looks.as_ref()?.of(self.shows.stage)))
            }

            Edited::Stages { looks, .. } => Some(looks.of(self.shows.stage)),
            Edited::Scene { targets, .. } => targets.get(self.picked)?.look,
        }
    }

    fn look_mut(&mut self) -> Option<&mut Look> {
        let stage = self.shows.stage;

        match &mut self.edited {
            Edited::Strip { settings, .. } => {
                let part = settings.parts.get_mut(self.picked)?;

                match (&mut part.always, &mut part.looks) {
                    (Some(always), _) => Some(always),
                    (None, Some(looks)) => Some(look_at(looks, stage)),
                    (None, None) => None,
                }
            }

            Edited::Stages { looks, .. } => Some(look_at(looks, stage)),
            Edited::Scene { targets, .. } => targets.get_mut(self.picked)?.look.as_mut(),
        }
    }

    pub fn part(&self) -> Option<&LightPart> {
        match &self.edited {
            Edited::Strip { settings, .. } => settings.parts.get(self.picked),
            Edited::Stages { .. } | Edited::Scene { .. } => None,
        }
    }

    fn part_mut(&mut self) -> Option<&mut LightPart> {
        match &mut self.edited {
            Edited::Strip { settings, .. } => settings.parts.get_mut(self.picked),
            Edited::Stages { .. } | Edited::Scene { .. } => None,
        }
    }

    pub fn change(&mut self, edit: LightsEdit, status: &LightsStatus) {
        match edit {
            LightsEdit::Stage(stage) => {
                self.shows.stage = stage;
                self.forget_the_typed_colours();
            }

            LightsEdit::Progress(percent) if percent.is_finite() => {
                self.shows.progress = (percent / 100.0).clamp(0.0, 1.0);
            }

            LightsEdit::Pick(at) if at < self.edited.items() => {
                self.picked = at;
                self.forget_the_typed_colours();
            }

            LightsEdit::Add => self.add_a_part(status),
            LightsEdit::Remove => self.remove_the_part(),
            LightsEdit::Turn(key, is_on) => self.turn(key, is_on),
            LightsEdit::Put(key, value) => self.put(key, value),
            LightsEdit::Choose(key, at) => self.choose(key, at, status),
            LightsEdit::Write(key, text) => self.write(key, text, status),

            LightsEdit::Paint(key, colour) => {
                self.typed.remove(&key);
                self.paint(key, colour);
            }

            LightsEdit::Progress(_) | LightsEdit::Pick(_) => {}
        }
    }

    fn turn(&mut self, key: LightsKey, is_on: bool) {
        match key {
            LightsKey::Reversed => {
                if let Edited::Strip { settings, .. } = &mut self.edited {
                    settings.is_reversed = is_on;
                }
            }

            LightsKey::PartReversed => {
                if let Some(part) = self.part_mut() {
                    part.is_reversed = is_on;
                }
            }

            LightsKey::InTheScene => {
                self.forget_the_typed_colours();

                if let Edited::Scene { targets, .. } = &mut self.edited
                    && let Some(target) = targets.get_mut(self.picked)
                {
                    target.look = is_on.then(|| Look::in_one_colour(Shows::Still, WHITE));
                }
            }

            _ => {}
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn put(&mut self, key: LightsKey, value: f64) {
        let whole = value.round().max(0.0) as u32;
        let percent = whole.clamp(1, 100) as u8;

        match key {
            LightsKey::Brightness => {
                if let Edited::Strip { settings, .. } = &mut self.edited {
                    settings.brightness = percent;
                }
            }

            LightsKey::GoesOutAfter => {
                if let Edited::Stages {
                    goes_out_after_minutes,
                    ..
                } = &mut self.edited
                {
                    *goes_out_after_minutes = whole;
                }
            }

            _ => {
                if let Some(part) = self.part_mut() {
                    match key {
                        LightsKey::PartFirst => part.first = whole.max(1),
                        LightsKey::PartLast => part.last = whole.max(1),
                        LightsKey::PartBrightness => part.brightness = percent,
                        _ => {}
                    }
                }
            }
        }
    }

    fn choose(&mut self, key: LightsKey, at: usize, status: &LightsStatus) {
        match key {
            LightsKey::Shows => {
                self.forget_the_typed_colours();

                if let Some((look, shows)) = self.look_mut().zip(EVERY_LOOK.get(at)) {
                    look.shows = *shows;

                    if look.color.is_dark() {
                        look.color = WHITE;
                    }
                }
            }

            LightsKey::PartShows => {
                self.forget_the_typed_colours();

                if let Some(part) = self.part_mut() {
                    match at {
                        AS_THE_PRINT => {
                            part.always = None;
                            part.looks = None;
                        }

                        ALWAYS_THE_SAME => {
                            part.looks = None;
                            part.always
                                .get_or_insert(Look::in_one_colour(Shows::Still, WHITE));
                        }

                        ITS_OWN => {
                            part.always = None;
                            part.looks.get_or_insert(status.looks);
                        }

                        _ => {}
                    }
                }
            }

            _ => {}
        }
    }

    fn write(&mut self, key: LightsKey, text: String, status: &LightsStatus) {
        match key {
            LightsKey::PartName => {
                if let Some(part) = self.part_mut() {
                    part.name = text;
                }
            }

            LightsKey::SceneName => {
                if let Edited::Scene { name, .. } = &mut self.edited {
                    *name = text;
                }
            }

            LightsKey::Colour | LightsKey::Background if self.look().is_some() => {
                match TypedColour::read(&text, self.has_white(status)) {
                    Ok(colour) => {
                        self.typed.remove(&key);
                        self.paint(key, colour);
                    }

                    Err(_) => {
                        self.typed.insert(key, text);
                    }
                }
            }

            _ => {}
        }
    }

    fn paint(&mut self, key: LightsKey, colour: Rgbw) {
        if let Some(look) = self.look_mut() {
            match key {
                LightsKey::Colour => look.color = colour,
                LightsKey::Background => look.background = colour,
                _ => {}
            }
        }
    }

    fn forget_the_typed_colours(&mut self) {
        self.typed.clear();
    }

    pub fn can_add_a_part(&self) -> bool {
        matches!(&self.edited, Edited::Strip { settings, .. } if settings.parts.len() < MOST_PARTS)
    }

    fn add_a_part(&mut self, status: &LightsStatus) {
        if !self.can_add_a_part() {
            return;
        }

        self.forget_the_typed_colours();

        let Edited::Strip { strip, settings } = &mut self.edited else {
            return;
        };

        let leds = strip_called(status, strip)
            .and_then(|strip| strip.leds)
            .filter(|leds| *leds > 0)
            .unwrap_or_else(|| {
                let last = settings.parts.iter().map(|part| part.last).max();

                last.unwrap_or_default().saturating_add(LENGTH_NOT_KNOWN)
            });

        let (first, last) = widest_gap(&settings.parts, leds)
            .or_else(|| halve_the_longest(&mut settings.parts))
            .unwrap_or((leds, leds));
        let name = (1..=MOST_PARTS + 1)
            .map(|number| format!("Part {number}"))
            .find(|name| settings.part(name).is_none())
            .unwrap_or_default();

        settings.parts.push(LightPart {
            name,
            first,
            last,
            is_reversed: false,
            brightness: 100,
            always: None,
            looks: None,
        });
        self.picked = settings.parts.len() - 1;
    }

    fn remove_the_part(&mut self) {
        self.forget_the_typed_colours();

        if let Edited::Strip { settings, .. } = &mut self.edited
            && self.picked < settings.parts.len()
        {
            settings.parts.remove(self.picked);
            self.picked = self.picked.min(settings.parts.len().saturating_sub(1));
        }
    }

    pub fn unfit(&self) -> Option<LightsReason> {
        if !self.typed.is_empty() {
            return Some(LightsReason::NotAColour);
        }

        let unfit = match &self.edited {
            Edited::Strip { settings, .. } => settings.refuse_what_is_unfit(),

            Edited::Stages {
                goes_out_after_minutes,
                ..
            } => LightsSettings {
                goes_out_after_minutes: *goes_out_after_minutes,
                ..LightsSettings::default()
            }
            .refuse_what_is_unfit(),

            Edited::Scene { .. } => self.scene().refuse_what_is_unfit(),
        };

        unfit.err().map(LightsReason::Unfit)
    }

    pub fn picture_is_unfit(&self) -> Option<LightsReason> {
        self.unfit().filter(|reason| {
            !matches!(self.edited, Edited::Scene { .. })
                || !matches!(
                    reason,
                    LightsReason::Unfit(LightsError::NameMissing | LightsError::NameTooLong(_))
                )
        })
    }

    fn scene(&self) -> LightScene {
        let Edited::Scene { name, targets, .. } = &self.edited else {
            return LightScene {
                name: String::new(),
                looks: Vec::new(),
            };
        };

        LightScene {
            name: name.trim().to_owned(),
            looks: targets
                .iter()
                .filter_map(|target| {
                    Some(SceneLook {
                        strip: target.strip.clone(),
                        part: target.part.clone(),
                        look: target.look?,
                    })
                })
                .collect(),
        }
    }

    pub fn is_of_a_strip_gone_from(&self, status: &LightsStatus) -> bool {
        matches!(&self.edited, Edited::Strip { strip, .. } if strip_called(status, strip).is_none())
    }

    pub fn keeping(&self, status: &LightsStatus) -> Keeping {
        match &self.edited {
            Edited::Strip { strip, settings } => {
                let mut settings = settings.clone();

                settings.is_used =
                    strip_called(status, strip).is_some_and(|strip| strip.settings.is_used);

                for part in &mut settings.parts {
                    part.name = part.name.trim().to_owned();
                }

                Keeping::Strip(SaveStrip {
                    strip: strip.clone(),
                    settings,
                })
            }

            Edited::Stages {
                looks,
                goes_out_after_minutes,
            } => Keeping::Stages(SaveLooks {
                looks: *looks,
                goes_out_after_minutes: *goes_out_after_minutes,
            }),

            Edited::Scene { instead_of, .. } => Keeping::Scene(SaveScene {
                scene: self.scene(),
                instead_of: instead_of.clone(),
            }),
        }
    }

    pub fn shown_on(&self, status: &LightsStatus) -> Vec<Drawn> {
        match &self.edited {
            Edited::Strip { strip, settings } => vec![Drawn {
                strip: strip.clone(),
                settings: settings.clone(),
                looks: status.looks,
            }],

            Edited::Stages { looks, .. } => {
                let there = |strip: &&StripNow| strip.is_there;
                let is_any_used = status
                    .strips
                    .iter()
                    .filter(there)
                    .any(|strip| strip.settings.is_used);

                status
                    .strips
                    .iter()
                    .filter(there)
                    .filter(|strip| strip.settings.is_used || !is_any_used)
                    .map(|strip| Drawn {
                        strip: strip.strip.clone(),
                        settings: strip.settings.clone(),
                        looks: *looks,
                    })
                    .collect()
            }

            Edited::Scene { targets, .. } => status
                .strips
                .iter()
                .filter(|strip| {
                    targets
                        .iter()
                        .any(|target| target.strip == strip.strip && target.look.is_some())
                })
                .map(|strip| Drawn {
                    strip: strip.strip.clone(),
                    settings: lit_as_in_the_scene(strip, targets),
                    looks: status.looks,
                })
                .collect(),
        }
    }

    pub fn previews(&self, status: &LightsStatus) -> Vec<PreviewLights> {
        self.shown_on(status)
            .into_iter()
            .filter(|drawn| strip_called(status, &drawn.strip).is_some_and(|strip| strip.is_there))
            .map(|drawn| PreviewLights {
                strip: drawn.strip,
                settings: drawn.settings,
                looks: Some(drawn.looks),
                stage: self.shows.stage,
                progress: self.shows.progress,
            })
            .collect()
    }
}

pub(super) struct Drawn {
    pub strip: String,
    pub settings: StripSettings,
    pub looks: StageLooks,
}

impl Edited {
    fn kept(subject: &LightsSubject, status: &LightsStatus) -> Option<Self> {
        match subject {
            LightsSubject::Strip(strip) => Some(Self::Strip {
                strip: strip.clone(),
                settings: strip_called(status, strip)?.settings.clone(),
            }),

            LightsSubject::Stages => Some(Self::Stages {
                looks: status.looks,
                goes_out_after_minutes: status.goes_out_after_minutes,
            }),

            LightsSubject::Scene(None) => Some(Self::Scene {
                instead_of: None,
                name: String::new(),
                targets: targets_of_a_new_scene(status),
            }),

            LightsSubject::Scene(Some(name)) => {
                let scene = status.scenes.iter().find(|scene| scene.name == *name)?;

                Some(Self::Scene {
                    instead_of: Some(name.clone()),
                    name: name.clone(),
                    targets: targets_of(scene, status),
                })
            }
        }
    }

    fn items(&self) -> usize {
        match self {
            Self::Strip { settings, .. } => settings.parts.len(),
            Self::Stages { .. } => 0,
            Self::Scene { targets, .. } => targets.len(),
        }
    }
}

fn look_at(looks: &mut StageLooks, stage: Stage) -> &mut Look {
    match stage {
        Stage::Idle => &mut looks.idle,
        Stage::Heating => &mut looks.heating,
        Stage::Printing => &mut looks.printing,
        Stage::Paused => &mut looks.paused,
        Stage::Failed => &mut looks.failed,
        Stage::Done => &mut looks.done,
    }
}

pub(super) fn parts_of(strip: &StripNow) -> Vec<Option<String>> {
    if strip.settings.parts.is_empty() {
        vec![None]
    } else {
        strip
            .settings
            .parts
            .iter()
            .map(|part| Some(part.name.clone()))
            .collect()
    }
}

fn every_target(status: &LightsStatus) -> Vec<Target> {
    status
        .strips
        .iter()
        .filter(|strip| strip.settings.is_used)
        .flat_map(|strip| {
            parts_of(strip).into_iter().map(|part| Target {
                strip: strip.strip.clone(),
                part,
                look: None,
            })
        })
        .collect()
}

fn targets_of_a_new_scene(status: &LightsStatus) -> Vec<Target> {
    let mut targets = every_target(status);

    for target in &mut targets {
        target.look = strip_called(status, &target.strip).and_then(|strip| {
            strip
                .held
                .iter()
                .find(|held| held.part == target.part)
                .map(|held| held.look)
        });
    }

    if targets.iter().all(|target| target.look.is_none()) {
        for target in &mut targets {
            target.look = Some(Look::in_one_colour(Shows::Still, WHITE));
        }
    }

    targets
}

fn targets_of(scene: &LightScene, status: &LightsStatus) -> Vec<Target> {
    let mut targets = every_target(status);

    for chosen in &scene.looks {
        let mut is_found = false;

        for target in targets.iter_mut().filter(|target| {
            target.strip == chosen.strip && (chosen.part.is_none() || target.part == chosen.part)
        }) {
            target.look = Some(chosen.look);
            is_found = true;
        }

        if !is_found {
            targets.push(Target {
                strip: chosen.strip.clone(),
                part: chosen.part.clone(),
                look: Some(chosen.look),
            });
        }
    }

    targets
}

fn lit_as_in_the_scene(strip: &StripNow, targets: &[Target]) -> StripSettings {
    let mut settings = strip.settings.clone();
    let look_of = |part: Option<&str>| {
        targets
            .iter()
            .find(|target| target.strip == strip.strip && target.part.as_deref() == part)
            .and_then(|target| target.look)
    };

    if settings.parts.is_empty() {
        settings.parts.extend(look_of(None).map(|look| LightPart {
            name: strip.name.clone(),
            first: 1,
            last: strip.leds.unwrap_or(1).max(1),
            is_reversed: false,
            brightness: 100,
            always: Some(look),
            looks: None,
        }));
    }

    for part in &mut settings.parts {
        if let Some(look) = look_of(Some(&part.name)) {
            part.always = Some(look);
        }
    }

    settings
}

fn widest_gap(parts: &[LightPart], leds: u32) -> Option<(u32, u32)> {
    let mut along = parts
        .iter()
        .map(|part| (part.first, part.last))
        .collect::<Vec<_>>();

    along.sort_unstable();

    let mut gaps = Vec::new();
    let mut from = 1_u32;

    for (first, last) in along {
        if first > from && from <= leds {
            gaps.push((from, (first - 1).min(leds)));
        }

        from = from.max(last.saturating_add(1));
    }

    if from <= leds {
        gaps.push((from, leds));
    }

    gaps.into_iter().max_by_key(|(first, last)| last - first)
}

fn halve_the_longest(parts: &mut [LightPart]) -> Option<(u32, u32)> {
    let longest = parts
        .iter_mut()
        .filter(|part| part.last > part.first)
        .max_by_key(|part| part.last - part.first)?;
    let end = longest.last;

    longest.last = longest.first + (end - longest.first) / 2;

    Some((longest.last + 1, end))
}
