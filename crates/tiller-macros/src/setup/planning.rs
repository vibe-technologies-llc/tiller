use std::collections::BTreeMap;

use sha2::{Digest as _, Sha256};
use tiller_protocol::calls::macros::{
    MacroSetup, MacrosState, OfferedStep, PlannedChange, SectionStanding, SectionState, SetupStep,
    StepKind,
};

use super::{
    difference::difference,
    insertion::with_added,
    kamp::Kamp,
    needed::NEEDED_SECTIONS,
    settings::{purge_settings, with_values},
    shipped::{Shipped, in_hex},
    standing::{Standing, View, beside_the_main_file, in_a_row},
    start_macro,
};
use crate::{
    ConfigFault, PURGE,
    klipper_config::{ConfigFolder, LoadedConfig, Section, WholeConfig},
};

const PROBE_THE_BED: &str = "BED_MESH_CALIBRATE";
const MACROS_OF_KAMP: [&str; 3] = ["LINE_PURGE", "VORON_PURGE", "SMART_PARK"];

pub struct Surroundings<'s> {
    pub main: &'s str,
    pub loaded: Option<&'s LoadedConfig>,
    pub gcodes: Option<&'s str>,
    pub is_set_elsewhere: &'s dyn Fn(&str) -> bool,
    pub lacks_module: &'s dyn Fn(&str) -> bool,
    pub shipped: &'s [Shipped],
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub path: String,
    pub before: Option<Vec<u8>>,
    pub after: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub setup: MacroSetup,
    pub edits: Vec<Edit>,
    pub config: WholeConfig,
}

impl Plan {
    pub fn impossible(config_file: &str, why: String) -> Self {
        Self {
            setup: MacroSetup {
                config_file: config_file.to_owned(),
                trouble: Some(why),
                ..MacroSetup::default()
            },
            ..Self::default()
        }
    }

    pub fn make<F: ConfigFolder>(
        folder: &F,
        around: &Surroundings<'_>,
        chosen: Option<&[SetupStep]>,
    ) -> Self {
        let main = around.main;
        let config = WholeConfig::read(folder, main);

        let Some(main_text) = config.file(main).and_then(|file| file.text()) else {
            let why = config
                .faults
                .first()
                .cloned()
                .unwrap_or_else(|| ConfigFault::Missing(main.to_owned()));

            return Self::impossible(main, why.to_string());
        };

        let view = View {
            config: &config,
            loaded: around.loaded.filter(|loaded| !loaded.is_empty()),
        };

        let start_commands = start_macro::found(view)
            .map_or_default(|(_, section)| start_macro::commands_of(&section));
        let found = Found::by(view, folder, around, &start_commands);

        let mut steps = found.steps(folder, around);

        choose(&mut steps, chosen);
        choose_what_they_need(&mut steps, around.shipped);

        let edits = found.edits(around, main_text, &steps);

        let setup = MacroSetup {
            token: token_of(&steps, &edits),
            config_file: main.to_owned(),
            trouble: None,
            macros: found
                .standings
                .iter()
                .map(|(shipped, standing)| standing.told(shipped))
                .collect(),
            start_macro: start_macro::suggested(view),
            notes: notes(view, &start_commands),
            changes: edits.iter().map(Edit::told).collect(),
            needs_a_restart: needs_a_restart(view, around.shipped),
            kamp: found.kamp.told,
            sections: found.sections,
            steps,
        };

        Self {
            setup,
            edits,
            config,
        }
    }
}

struct Found<'v> {
    view: View<'v>,
    standings: Vec<(Shipped, Standing)>,
    sections: Vec<SectionStanding>,
    kamp: Kamp,
}

impl<'v> Found<'v> {
    fn by<F: ConfigFolder>(
        view: View<'v>,
        folder: &F,
        around: &Surroundings<'_>,
        start_commands: &[String],
    ) -> Self {
        Self {
            view,
            standings: around
                .shipped
                .iter()
                .map(|shipped| (*shipped, Standing::of(shipped, view, folder, around.main)))
                .collect(),
            sections: NEEDED_SECTIONS
                .iter()
                .map(|needed| needed.standing(view))
                .collect(),
            kamp: Kamp::read(
                view,
                &purge_settings(),
                start_commands,
                around.is_set_elsewhere,
            ),
        }
    }

    fn steps<F: ConfigFolder>(&self, folder: &F, around: &Surroundings<'_>) -> Vec<OfferedStep> {
        let main = around.main;

        let of_the_sections = NEEDED_SECTIONS
            .iter()
            .zip(&self.sections)
            .filter(|(_, standing)| standing.state == SectionState::Missing)
            .map(|(needed, _)| {
                let refused = refusal(folder, main)
                    .or_else(|| needed.refusal(around.gcodes, (around.lacks_module)(needed.name)));

                OfferedStep {
                    words: format!("Add [{}] to {main}.", needed.name),
                    ..offered(StepKind::AddSection, needed.name, refused)
                }
            })
            .collect::<Vec<_>>();

        let of_the_macros = self.standings.iter().flat_map(|(shipped, standing)| {
            let mut steps = steps_for(shipped, standing, &self.kamp, folder, main);

            for step in &mut steps {
                with_what_it_needs(step, shipped, &of_the_sections);
            }

            steps
        });

        of_the_macros.chain(of_the_sections.clone()).collect()
    }

    fn edits(
        &self,
        around: &Surroundings<'_>,
        main_text: &str,
        steps: &[OfferedStep],
    ) -> Vec<Edit> {
        let is_chosen = |kind, name: &str| {
            steps.iter().any(|offered| {
                offered.is_chosen && offered.step.kind == kind && offered.step.name == name
            })
        };

        let macro_files = self.standings.iter().filter_map(|(shipped, standing)| {
            edit_of(shipped, standing, &self.kamp, |kind| {
                is_chosen(kind, shipped.name())
            })
        });

        let is_included = |standing: &Standing| {
            standing
                .path
                .as_deref()
                .is_none_or(|path| self.view.config.includes(path))
        };
        let with_includes = self
            .standings
            .iter()
            .filter(|(shipped, standing)| {
                is_chosen(StepKind::PutInPlace, shipped.name()) && !is_included(standing)
            })
            .fold(main_text.to_owned(), |text, (shipped, _)| {
                with_added(&text, Some(shipped.name()), &[])
            });

        let added = NEEDED_SECTIONS
            .iter()
            .filter(|needed| is_chosen(StepKind::AddSection, needed.name))
            .map(|needed| needed.lines(around.gcodes))
            .collect::<Vec<_>>();
        let after = with_added(&with_includes, None, &added);

        let main_file = (after != main_text).then(|| Edit {
            path: around.main.to_owned(),
            before: Some(main_text.as_bytes().to_vec()),
            after: after.into_bytes(),
        });

        macro_files.chain(main_file).collect()
    }
}

impl Edit {
    fn told(&self) -> PlannedChange {
        let before = self.before.as_deref().unwrap_or_default();

        PlannedChange {
            path: self.path.clone(),
            is_new: self.before.is_none(),
            lines: difference(
                &String::from_utf8_lossy(before),
                &String::from_utf8_lossy(&self.after),
            ),
        }
    }
}

fn offered(kind: StepKind, name: &str, refused: Option<String>) -> OfferedStep {
    OfferedStep {
        step: SetupStep {
            kind,
            name: name.to_owned(),
        },
        words: String::new(),
        is_chosen: true,
        needs_a_yes: false,
        refused,
    }
}

fn refusal<F: ConfigFolder>(folder: &F, path: &str) -> Option<String> {
    folder
        .refusal_to_change(path)
        .map(|refusal| refusal.to_string())
}

fn steps_for<F: ConfigFolder>(
    shipped: &Shipped,
    standing: &Standing,
    kamp: &Kamp,
    folder: &F,
    main: &str,
) -> Vec<OfferedStep> {
    let name = shipped.name();
    let latest = shipped.latest();

    if let Some(reason) = &standing.refused {
        let path = beside_the_main_file(main, name);

        return vec![OfferedStep {
            words: with_its_use(shipped, format!("Write {path} and include it in {main}.")),
            is_chosen: false,
            ..offered(StepKind::PutInPlace, name, Some(reason.clone()))
        }];
    }

    let Some(path) = standing.path.as_deref() else {
        return Vec::new();
    };

    let of_the_copy = refusal(folder, path);
    let mut steps = Vec::new();

    match standing.state {
        MacrosState::Missing => steps.push(OfferedStep {
            words: with_its_use(shipped, format!("Write {path} and include it in {main}.")),
            is_chosen: !shipped.is_optional(),
            ..offered(
                StepKind::PutInPlace,
                name,
                of_the_copy.clone().or_else(|| refusal(folder, main)),
            )
        }),

        MacrosState::NotIncluded => steps.push(OfferedStep {
            words: with_its_use(shipped, format!("Include {path} in {main}, as it is.")),
            is_chosen: standing.version.is_some() && !shipped.is_optional(),
            ..offered(StepKind::PutInPlace, name, refusal(folder, main))
        }),

        MacrosState::Current
        | MacrosState::Older
        | MacrosState::Edited
        | MacrosState::AmongOthers
        | MacrosState::Twice
        | MacrosState::OutOfSight => {}
    }

    match (standing.state, standing.version) {
        (MacrosState::Missing | MacrosState::AmongOthers, _) => {}

        (_, Some(version)) if version < latest => steps.push(OfferedStep {
            words: format!(
                "Replace {path}, version {version}, with version {latest}. {}",
                if shipped.keeps_its_settings() {
                    "Its settings stay, and so does a copy of it."
                } else {
                    "A copy of it stays."
                }
            ),
            ..offered(StepKind::Update, name, of_the_copy.clone())
        }),

        (_, None) => steps.push(OfferedStep {
            words: format!(
                "Replace {path}, which was edited, with version {latest}. {}",
                if shipped.keeps_its_settings() {
                    "Its settings stay, and what else was changed in it is left in a copy beside it."
                } else {
                    "What was changed in it is left in a copy beside it."
                }
            ),
            is_chosen: false,
            needs_a_yes: true,
            ..offered(StepKind::ReplaceEdited, name, of_the_copy.clone())
        }),

        _ => {}
    }

    let installed = standing.contents.as_deref().map(String::from_utf8_lossy);
    let values = shipped.values_in(installed.as_deref().unwrap_or(shipped.file.contents));
    let brings_something = kamp
        .values
        .iter()
        .any(|(variable, value)| values.get(variable) != Some(value));

    if name == PURGE.name && brings_something && standing.state != MacrosState::AmongOthers {
        steps.push(OfferedStep {
            words: format!("Take KAMP's settings over into {path}."),
            is_chosen: standing.state == MacrosState::Missing,
            ..offered(StepKind::TakeKampSettings, name, of_the_copy)
        });
    }

    steps
}

fn with_its_use(shipped: &Shipped, words: String) -> String {
    match shipped.needed_only_to {
        None => words,
        Some(purpose) => format!("{words} Needed only to {purpose}."),
    }
}

fn with_what_it_needs(step: &mut OfferedStep, shipped: &Shipped, sections: &[OfferedStep]) {
    let lacking = sections.iter().find(|section| {
        step.step.kind == StepKind::PutInPlace
            && shipped.needs_section == Some(section.step.name.as_str())
    });

    if let Some(section) = lacking {
        let name = &section.step.name;

        step.words = format!("{} It adds [{name}] too, which it needs.", step.words);
        step.refused = step.refused.take().or_else(|| {
            let reason = section.refused.as_ref()?;

            Some(format!("it needs [{name}], and {reason}"))
        });
    }
}

fn choose_what_they_need(steps: &mut [OfferedStep], shipped: &[Shipped]) {
    let needed = shipped
        .iter()
        .filter(|shipped| {
            steps.iter().any(|offered| {
                offered.is_chosen
                    && offered.step.kind == StepKind::PutInPlace
                    && offered.step.name == shipped.name()
            })
        })
        .filter_map(|shipped| shipped.needs_section)
        .collect::<Vec<_>>();

    for offered in steps.iter_mut() {
        offered.is_chosen |= offered.refused.is_none()
            && offered.step.kind == StepKind::AddSection
            && needed.contains(&offered.step.name.as_str());
    }
}

fn choose(steps: &mut [OfferedStep], chosen: Option<&[SetupStep]>) {
    for offered in steps.iter_mut() {
        offered.is_chosen = offered.refused.is_none()
            && chosen.map_or(offered.is_chosen, |chosen| chosen.contains(&offered.step));
    }
}

fn edit_of(
    shipped: &Shipped,
    standing: &Standing,
    kamp: &Kamp,
    is_asked: impl Fn(StepKind) -> bool,
) -> Option<Edit> {
    let settings = (shipped.settings)();
    let before = standing.contents.clone();
    let old = before.as_deref().map(String::from_utf8_lossy);

    let is_ours = match &old {
        None => is_asked(StepKind::PutInPlace),
        Some(_) => is_asked(StepKind::Update) || is_asked(StepKind::ReplaceEdited),
    };

    let contents = match old {
        None if is_ours => shipped.file.contents.to_owned(),
        None => return None,

        Some(old) if is_ours => {
            with_values(shipped.file.contents, &settings, &shipped.values_in(&old))
        }

        Some(old) => old.into_owned(),
    };

    let contents = if is_asked(StepKind::TakeKampSettings) {
        with_values(&contents, &settings, &kamp.values)
    } else if is_ours {
        contents
    } else {
        return None;
    };

    let after = contents.into_bytes();

    (before.as_ref() != Some(&after)).then_some(Edit {
        path: standing.path.clone()?,
        before,
        after,
    })
}

fn notes(view: View<'_>, start_commands: &[String]) -> Vec<String> {
    let mut notes = view
        .config
        .faults
        .iter()
        .map(|fault| format!("{fault}."))
        .collect::<Vec<_>>();

    if let Some((file, _)) = view.macro_called(PROBE_THE_BED) {
        let place = file.map_or_else(
            || "a file tillerd cannot read".to_owned(),
            ToOwned::to_owned,
        );

        notes.push(format!(
            "A macro in {place} stands in for Klipper's own {PROBE_THE_BED}, which TILLER_MESH \
             calls. Take that macro out, as KAMP's Adaptive_Meshing.cfg, or leave TILLER_MESH out."
        ));
    }

    let has_kamp = MACROS_OF_KAMP.iter().any(|name| view.has_macro(name));
    let calls_kamp = start_commands
        .iter()
        .any(|command| MACROS_OF_KAMP.contains(&command.as_str()));

    if has_kamp && !calls_kamp {
        notes.push(format!(
            "KAMP is still included. Its [include] lines can go once nothing calls {}.",
            in_a_row(&MACROS_OF_KAMP)
        ));
    }

    notes
}

fn needs_a_restart(view: View<'_>, shipped: &[Shipped]) -> bool {
    let Some(loaded) = view.loaded else {
        return false;
    };

    let lacks_a_section = NEEDED_SECTIONS
        .iter()
        .any(|needed| view.has_section(needed.name) && !loaded.has(needed.name));

    let ours = shipped.iter().flat_map(Shipped::macros).collect::<Vec<_>>();

    let has_another_macro = view.config.sections.iter().any(|found| {
        found.section.macro_name().is_some_and(|name| {
            ours.contains(&name)
                && loaded
                    .macro_called(&name)
                    .is_none_or(|loaded| options_of(&loaded) != options_of(&found.section))
        })
    });

    lacks_a_section || has_another_macro
}

fn options_of(section: &Section) -> BTreeMap<&str, Vec<&str>> {
    section
        .options
        .iter()
        .map(|option| {
            let lines = option
                .lines
                .iter()
                .map(|line| line.trim())
                .filter(|line| !line.is_empty())
                .collect();

            (option.name.as_str(), lines)
        })
        .collect()
}

fn token_of(steps: &[OfferedStep], edits: &[Edit]) -> String {
    let mut digest = Sha256::new();

    let mut take = |bytes: &[u8]| {
        digest.update(bytes.len().to_be_bytes());
        digest.update(bytes);
    };

    for offered in steps.iter().filter(|offered| offered.is_chosen) {
        take(format!("{:?} {}", offered.step.kind, offered.step.name).as_bytes());
    }

    for edit in edits {
        take(edit.path.as_bytes());
        take(edit.before.as_ref().map_or(b"new", |_| b"old"));
        take(edit.before.as_deref().unwrap_or_default());
        take(&edit.after);
    }

    in_hex(&digest.finalize())
}
