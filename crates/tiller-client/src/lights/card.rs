use tiller_protocol::{
    KlippyState,
    calls::lights::{LightsStatus, StripFollows, StripKind, StripNow},
    lights::{Look, MOST_SCENES, Shows, Stage},
};

use super::{
    LightsDeed, LightsReason, LightsSubject, StripPicture, TypedColour,
    deed::is_away_from_the_print,
    draft::parts_of,
    words::{
        EVERY_STAGE, capitalised, fit_to_read, look_in_words, now_in_words, on_screen, while_at,
    },
};
use crate::{
    Action, Session, Tint, format,
    readable::readable,
    tell_apart::{Named, tell_apart},
};

const LONGEST_TROUBLE: usize = 300;

pub(super) const WAITS_FOR_THE_HEAT: &str =
    " While the printer waits for a temperature, a strip on its board keeps the light it has.";

#[derive(Clone, Debug, PartialEq)]
pub struct ShownLights {
    pub now: String,
    pub strips: Vec<StripCard>,
    pub scenes: Vec<SceneRow>,
    pub new_scene_refused: Option<String>,
    pub stages: Vec<StageRow>,
    pub goes_out: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StripCard {
    pub strip: String,
    pub name: String,
    pub about: String,
    pub picture: Option<StripPicture>,
    pub is_used: bool,
    pub turn_refused: Option<String>,
    pub says: String,
    pub troubles: Vec<String>,
    pub follow: Option<Action>,
    pub forget: Option<Action>,
    pub targets: Vec<PressTarget>,
    pub press_refused: Option<String>,
    pub has_white: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PressTarget {
    pub label: String,
    part: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SceneRow {
    pub name: String,
    pub about: String,
    pub glow: Option<[u8; 3]>,
    pub change: LightsSubject,
    pub apply: Action,
    pub delete: Action,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StageRow {
    pub title: &'static str,
    pub shows: String,
    pub glow: Option<[u8; 3]>,
}

impl ShownLights {
    pub const SCENES: &str = "Scenes";
    pub const NEW_SCENE: &str = "New scene";
    pub const NO_SCENES: &str = "A scene lights several strips and parts with one press.";
    pub const STAGES: &str = "What a print looks like";
    pub const CHANGE: &str = "Change";
    pub const SHOW: &str = "Show";
    pub const DELETE: &str = "Delete";
    pub const LASTS: &str = "A colour or a scene stays until you let the strip follow the print again, or the next \
         print begins.";

    pub fn of(session: &Session) -> Option<Self> {
        let status = session
            .lights()
            .status()
            .filter(|status| !status.strips.is_empty())?;

        let mut strips = status
            .strips
            .iter()
            .map(|strip| StripCard::of(session, strip))
            .collect::<Vec<_>>();

        tell_apart(&mut strips);

        Some(Self {
            now: now_in_words(status.now),
            strips,
            scenes: scenes_of(status),
            new_scene_refused: refuses_a_new_scene(status),
            stages: EVERY_STAGE
                .into_iter()
                .map(|stage| StageRow::of(stage, status.looks.of(stage)))
                .collect(),
            goes_out: goes_out_in_words(status.goes_out_after_minutes),
        })
    }
}

impl StripCard {
    pub const SWITCH: &str = "Follow prints";
    pub const SET_UP: &str = "Set up";
    pub const COLOUR: &str = "Show a colour";
    pub const WHERE: &str = "Where";
    pub const TYPED: &str = "Colour as a number";
    pub const SHOW_TYPED: &str = "Show it";
    pub const DARK: &str = "Dark";

    pub(super) fn of(session: &Session, strip: &StripNow) -> Self {
        let refusal = |deed: LightsDeed| {
            session
                .offer(&deed.into())
                .reason()
                .map(ToString::to_string)
        };
        let parts = parts_of(strip);

        let mut targets = vec![PressTarget {
            label: "The whole strip".to_owned(),
            part: None,
        }];

        targets.extend(parts.into_iter().flatten().map(|name| PressTarget {
            label: fit_to_read(&name),
            part: Some(name),
        }));

        Self {
            strip: strip.strip.clone(),
            name: fit_to_read(&strip.name),
            about: about(strip),
            picture: StripPicture::of_the_strip(strip),
            is_used: strip.settings.is_used,
            turn_refused: refusal(LightsDeed::Turn {
                strip: strip.strip.clone(),
                is_on: !strip.settings.is_used,
            }),
            says: says(session, strip),
            troubles: troubles(session, strip),
            follow: (strip.settings.is_used && is_away_from_the_print(strip)).then(|| {
                LightsDeed::FollowThePrint {
                    strip: strip.strip.clone(),
                    part: None,
                }
                .into()
            }),
            forget: is_gone_for_good(session, strip).then(|| {
                LightsDeed::Forget {
                    strip: strip.strip.clone(),
                }
                .into()
            }),
            targets,
            press_refused: refusal(LightsDeed::Show {
                strip: strip.strip.clone(),
                part: None,
                look: Look::DARK,
            }),
            has_white: strip.has_white,
        }
    }

    pub fn turned(&self, is_on: bool) -> Action {
        LightsDeed::Turn {
            strip: self.strip.clone(),
            is_on,
        }
        .into()
    }

    pub fn tinted(&self, target: usize, tint: Tint) -> Action {
        self.showing(
            target,
            Look::in_one_colour(Shows::Still, tint.on_a_strip(self.has_white)),
        )
    }

    pub fn darkened(&self, target: usize) -> Action {
        self.showing(target, Look::DARK)
    }

    pub fn typed(&self, target: usize, text: &str) -> Result<Action, &'static str> {
        let colour = TypedColour::read(text, self.has_white)?;

        Ok(self.showing(target, Look::in_one_colour(Shows::Still, colour)))
    }

    fn showing(&self, target: usize, look: Look) -> Action {
        LightsDeed::Show {
            strip: self.strip.clone(),
            part: self
                .targets
                .get(target)
                .and_then(|target| target.part.clone()),
            look,
        }
        .into()
    }
}

impl Named for StripCard {
    fn object(&self) -> &str {
        &self.strip
    }

    fn name(&mut self) -> &mut String {
        &mut self.name
    }
}

impl StageRow {
    fn of(stage: Stage, look: Look) -> Self {
        Self {
            title: while_at(stage),
            shows: capitalised(&look_in_words(look)),
            glow: glow_of(look),
        }
    }
}

pub(super) fn scenes_of(status: &LightsStatus) -> Vec<SceneRow> {
    status
        .scenes
        .iter()
        .map(|scene| SceneRow {
            name: fit_to_read(&scene.name),
            about: format::counted(scene.looks.len(), "place"),
            glow: scene.looks.iter().find_map(|chosen| glow_of(chosen.look)),
            change: LightsSubject::Scene(Some(scene.name.clone())),
            apply: LightsDeed::Apply {
                scene: scene.name.clone(),
            }
            .into(),
            delete: LightsDeed::DeleteScene {
                scene: scene.name.clone(),
            }
            .into(),
        })
        .collect()
}

fn refuses_a_new_scene(status: &LightsStatus) -> Option<String> {
    if status.scenes.len() >= MOST_SCENES {
        return Some(format!("There are {MOST_SCENES} scenes at most"));
    }

    (!status.strips.iter().any(|strip| strip.settings.is_used))
        .then(|| LightsReason::NotUsed.to_string())
}

fn glow_of(look: Look) -> Option<[u8; 3]> {
    (!matches!(look.shows, Shows::Dark | Shows::Rainbow) && !look.color.is_dark())
        .then(|| on_screen(look.color))
}

pub(super) fn about(strip: &StripNow) -> String {
    let place = match strip.kind {
        StripKind::Klipper => "On the printer's board",
        StripKind::Wled => "A WLED",
        StripKind::Unrecognised => "Of a kind this app does not know",
    };

    match strip.leds {
        Some(leds) => format!("{place}, {}", format::counted(leds as usize, "light")),
        None => place.to_owned(),
    }
}

fn says(session: &Session, strip: &StripNow) -> String {
    match strip.follows {
        StripFollows::Nothing => "Left alone. Turn it on and it follows your prints.".to_owned(),
        StripFollows::Print => "Follows the print.".to_owned(),

        StripFollows::Preview if session.lights().trial().is_ours(&strip.strip) => {
            "Shows your preview.".to_owned()
        }

        StripFollows::Preview => "Another app shows a preview on it. It ends by itself within 20 \
                                  seconds."
            .to_owned(),

        StripFollows::Unrecognised => "What it shows now is not known.".to_owned(),

        StripFollows::Person => {
            let held = strip
                .held
                .iter()
                .map(|held| {
                    let look = look_in_words(held.look);

                    held.part.as_ref().map_or_else(
                        || look.clone(),
                        |part| format!("{}: {look}", fit_to_read(part)),
                    )
                })
                .collect::<Vec<_>>();
            let what = if held.is_empty() {
                String::new()
            } else {
                format!(" ({})", held.join(", "))
            };

            let waits = if waits_for_the_heat(session, strip) {
                WAITS_FOR_THE_HEAT
            } else {
                ""
            };

            format!(
                "Shows what somebody chose{what}. It stays until you let it follow the print \
                 again, or the next print begins.{waits}"
            )
        }

        StripFollows::Outside => {
            let who = if strip.kind == StripKind::Wled {
                "WLED's own app or a macro"
            } else {
                "A macro, the console or another app"
            };

            format!(
                "{who} changed it. It stays so until the print gets to its next stage, such as \
                 from heating to printing."
            )
        }
    }
}

pub(super) fn waits_for_the_heat(session: &Session, strip: &StripNow) -> bool {
    let is_heating = session
        .lights()
        .status()
        .is_some_and(|status| status.now.stage == Stage::Heating);

    strip.kind == StripKind::Klipper && is_heating
}

fn troubles(session: &Session, strip: &StripNow) -> Vec<String> {
    let mut troubles = Vec::new();

    if let Some(trouble) = &strip.trouble {
        troubles.push(format::sentence(&readable(trouble, LONGEST_TROUBLE)));
    }

    if !strip.is_there && strip.trouble.is_none() {
        let klipper_is_ready = session.printer().klippy().state == KlippyState::Ready;

        troubles.push(
            match strip.kind {
                StripKind::Wled if strip.leds.is_none() => {
                    "This WLED has not answered, or is not in tiller.toml any more."
                }

                StripKind::Wled => "This WLED does not answer at the moment.",

                _ if klipper_is_ready => {
                    "Klipper's configuration does not have this strip any more. What was set up \
                     for it is kept."
                }

                _ => "Klipper is not ready. The strip gets its colours once it is.",
            }
            .to_owned(),
        );
    }

    if strip.is_there && strip.leds.is_none() {
        troubles.push("It has not said yet how many lights it has.".to_owned());
    }

    if !strip.parts_beyond_the_end.is_empty() {
        troubles.push(format!(
            "The strip ends before these parts do: {}.",
            fit_to_read(&strip.parts_beyond_the_end.join(", "))
        ));
    }

    troubles
}

fn is_gone_for_good(session: &Session, strip: &StripNow) -> bool {
    let is_ready = session.printer().klippy().state == KlippyState::Ready;

    !strip.is_there
        && match strip.kind {
            StripKind::Klipper => is_ready,

            StripKind::Wled | StripKind::Unrecognised => {
                strip.leds.is_none() && strip.trouble.is_none()
            }
        }
}

fn goes_out_in_words(minutes: u32) -> String {
    match minutes {
        0 => "What is shown after a print stays on.".to_owned(),

        minutes => format!(
            "What is shown after a print goes out {} later.",
            format::counted(minutes as usize, "minute")
        ),
    }
}
