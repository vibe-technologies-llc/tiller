use std::fmt::Display;

use tiller_protocol::calls::macros::{MacrosStanding, MacrosState};

use super::shipped::{Shipped, sections_of};
use crate::klipper_config::{ConfigFolder, LoadedConfig, Section, WholeConfig};

#[derive(Clone, Copy)]
pub struct View<'v> {
    pub config: &'v WholeConfig,
    pub loaded: Option<&'v LoadedConfig>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Sight<'v> {
    In(&'v str),
    OnlyLoaded,
    Nowhere,
    Unknown,
}

impl<'v> View<'v> {
    pub fn section(&self, name: &str) -> Sight<'v> {
        let is_wanted = |section: &Section| section.name == name;

        self.sight(
            self.config.files_with(is_wanted).last().copied(),
            |loaded| loaded.has(name),
        )
    }

    pub fn macro_called(&self, name: &str) -> Option<(Option<&'v str>, Section)> {
        let in_a_file = self
            .config
            .sections
            .iter()
            .rfind(|found| found.section.macro_name().as_deref() == Some(name))
            .map(|found| (Some(found.file.as_str()), found.section.clone()));

        in_a_file.or_else(|| {
            let loaded = self.loaded.filter(|_| !self.config.has_seen_everything())?;

            Some((None, loaded.macro_called(name)?))
        })
    }

    pub fn has_macro(&self, name: &str) -> bool {
        self.macro_called(name).is_some()
    }

    pub fn has_section(&self, name: &str) -> bool {
        matches!(self.section(name), Sight::In(_) | Sight::OnlyLoaded)
    }

    fn sight(&self, file: Option<&'v str>, is_in: impl Fn(&LoadedConfig) -> bool) -> Sight<'v> {
        match (file, self.loaded) {
            (Some(file), _) => Sight::In(file),
            (None, _) if self.config.has_seen_everything() => Sight::Nowhere,
            (None, Some(loaded)) if is_in(loaded) => Sight::OnlyLoaded,
            (None, Some(_)) => Sight::Nowhere,
            (None, None) => Sight::Unknown,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Standing {
    pub state: MacrosState,
    pub path: Option<String>,
    pub contents: Option<Vec<u8>>,
    pub version: Option<usize>,
    pub words: String,
}

impl Standing {
    fn without_a_file(state: MacrosState, words: String) -> Self {
        Self {
            state,
            path: None,
            contents: None,
            version: None,
            words,
        }
    }

    pub fn of<F: ConfigFolder>(
        shipped: &Shipped,
        view: View<'_>,
        folder: &F,
        beside: &str,
    ) -> Self {
        let macros = shipped.macros();
        let is_ours = |section: &Section| {
            section
                .macro_name()
                .is_some_and(|named| macros.contains(&named))
        };

        let files = view.config.files_with(is_ours);

        match files[..] {
            [] => Self::unless_loaded(shipped, view, folder, beside),
            [file] => Self::in_the_file(shipped, view, file),

            _ => Self::without_a_file(
                MacrosState::Twice,
                format!(
                    "{} are defined in {}. Klipper mixes the two, so one of them has to go first.",
                    in_a_row(&macros),
                    in_a_row(&files)
                ),
            ),
        }
    }

    fn in_the_file(shipped: &Shipped, view: View<'_>, file: &str) -> Self {
        let macros = shipped.macros();
        let contents = view
            .config
            .file(file)
            .map_or_default(|file| file.bytes.clone());
        let text = String::from_utf8_lossy(&contents);

        let holds_only_ours = sections_of(&text).iter().all(|section| {
            section
                .macro_name()
                .is_some_and(|name| macros.contains(&name))
        });

        if !holds_only_ours {
            return Self {
                path: Some(file.to_owned()),
                ..Self::without_a_file(
                    MacrosState::AmongOthers,
                    format!(
                        "{file} holds {} among other things, so it is not replaced from here. \
                         Take them out there, and {} can be put in place.",
                        in_a_row(&macros),
                        shipped.name()
                    ),
                )
            };
        }

        let version = shipped.version_of(&text);
        let latest = shipped.latest();

        let (state, words) = match version {
            Some(version) if version == latest => {
                (MacrosState::Current, format!("{file} is up to date."))
            }

            Some(version) => (
                MacrosState::Older,
                format!("{file} is version {version}, and {latest} is there."),
            ),

            None => (
                MacrosState::Edited,
                format!(
                    "{file} was edited, or comes from a newer tillerd: it is none of the \
                     {latest} versions known here."
                ),
            ),
        };

        Self {
            state,
            path: Some(file.to_owned()),
            contents: Some(contents),
            version,
            words,
        }
    }

    fn unless_loaded<F: ConfigFolder>(
        shipped: &Shipped,
        view: View<'_>,
        folder: &F,
        beside: &str,
    ) -> Self {
        let macros = shipped.macros();
        let out_of_sight = |words| Self::without_a_file(MacrosState::OutOfSight, words);

        let sight = view.sight(None, |loaded| {
            macros.iter().any(|name| loaded.has_macro(name))
        });

        match sight {
            Sight::OnlyLoaded => {
                return out_of_sight(format!(
                    "Klipper has {} from a file tillerd cannot read.",
                    in_a_row(&macros)
                ));
            }

            Sight::Unknown => {
                return out_of_sight(
                    "Not all files of the configuration can be read, and Klipper does not say \
                     what is in them."
                        .to_owned(),
                );
            }

            Sight::In(_) | Sight::Nowhere => {}
        }

        let path = beside_the_main_file(beside, shipped.name());

        match folder.read(&path) {
            Err(refusal) => out_of_sight(format!("{path} could not be read: {refusal}")),

            Ok(None) => Self {
                path: Some(path),
                ..Self::without_a_file(
                    MacrosState::Missing,
                    format!("{} are not installed.", in_a_row(&macros)),
                )
            },

            Ok(Some(contents)) => {
                let version = shipped.version_of(&String::from_utf8_lossy(&contents));

                Self {
                    state: MacrosState::NotIncluded,
                    words: format!("{path} is there, but {beside} does not include it."),
                    path: Some(path),
                    contents: Some(contents),
                    version,
                }
            }
        }
    }

    pub fn told(&self, shipped: &Shipped) -> MacrosStanding {
        MacrosStanding {
            name: shipped.name().to_owned(),
            macros: shipped.macros(),
            state: self.state,
            words: self.words.clone(),
            path: self.path.clone(),
            version: self.version,
            latest: shipped.latest(),
            is_optional: shipped.is_optional(),
        }
    }
}

fn beside_the_main_file(main: &str, name: &str) -> String {
    main.rsplit_once('/')
        .map_or_else(|| name.to_owned(), |(folder, _)| format!("{folder}/{name}"))
}

pub fn in_a_row(names: &[impl Display]) -> String {
    match names {
        [] => String::new(),
        [name] => name.to_string(),

        [first @ .., last] => {
            let first = first.iter().map(ToString::to_string).collect::<Vec<_>>();

            format!("{} and {last}", first.join(", "))
        }
    }
}
