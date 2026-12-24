use std::fmt;

use percent_encoding::{percent_decode_str, utf8_percent_encode};

use crate::picture::NOT_IN_A_SEGMENT;

const FOLDER_ENDS: char = '/';
const SERVED_UNDER: &str = "/server/files/";
const GCODES: &str = "gcodes";
const CONFIG: &str = "config";
const LOGS: &str = "logs";
const FIRST_ROOTS: [&str; 3] = [GCODES, CONFIG, LOGS];
const GCODE_ENDINGS: [&str; 5] = ["gcode", "g", "gco", "ufp", "nc"];
const PACKAGE: &str = "ufp";
const PICTURES: &str = ".thumbs";

#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct FilePath(String);

impl Default for FilePath {
    fn default() -> Self {
        Self::gcodes()
    }
}

impl fmt::Display for FilePath {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl FilePath {
    pub fn gcodes() -> Self {
        Self(GCODES.to_owned())
    }

    pub fn of_a_gcode(file: &str) -> Option<Self> {
        Self::in_root(GCODES, file)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let segments: Vec<_> = text
            .split(FOLDER_ENDS)
            .filter(|segment| !segment.is_empty())
            .collect();
        let is_fit = segments.iter().all(|segment| is_a_segment(segment));

        (is_fit && !segments.is_empty()).then(|| Self(segments.join("/")))
    }

    pub fn from_an_address(encoded: &str) -> Option<Self> {
        Self::parse(&percent_decode_str(encoded).decode_utf8().ok()?)
    }

    pub(crate) fn in_root(root: &str, rest: &str) -> Option<Self> {
        let root = Self::parse(root).filter(Self::is_root)?;

        match rest.trim_matches(FOLDER_ENDS) {
            "" | "." => Some(root),
            rest => Self::parse(&format!("{root}{FOLDER_ENDS}{rest}")),
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn root(&self) -> &str {
        self.0
            .split_once(FOLDER_ENDS)
            .map_or(self.0.as_str(), |(root, _)| root)
    }

    pub fn in_its_root(&self) -> &str {
        self.0.split_once(FOLDER_ENDS).map_or("", |(_, rest)| rest)
    }

    pub fn name(&self) -> &str {
        self.0
            .rsplit_once(FOLDER_ENDS)
            .map_or(self.0.as_str(), |(_, name)| name)
    }

    pub fn title(&self) -> String {
        if self.is_root() {
            Self::root_title(&self.0)
        } else {
            self.name().to_owned()
        }
    }

    pub fn root_title(root: &str) -> String {
        match root {
            GCODES => "G-codes".to_owned(),
            CONFIG => "Config".to_owned(),
            LOGS => "Logs".to_owned(),

            _ => {
                let spaced = root.replace('_', " ");
                let mut letters = spaced.chars();

                letters.next().map_or_else(String::new, |first| {
                    first.to_uppercase().chain(letters).collect()
                })
            }
        }
    }

    pub(crate) fn rank_of_a_root(root: &str) -> (usize, &str) {
        let known = FIRST_ROOTS.iter().position(|first| *first == root);

        (known.unwrap_or(FIRST_ROOTS.len()), root)
    }

    pub fn is_root(&self) -> bool {
        !self.0.contains(FOLDER_ENDS)
    }

    pub fn is_among_gcodes(&self) -> bool {
        self.root() == GCODES
    }

    pub fn is_a_gcode(&self) -> bool {
        self.is_among_gcodes()
            && self.ending().is_some_and(|ending| {
                GCODE_ENDINGS
                    .iter()
                    .any(|known| known.eq_ignore_ascii_case(ending))
            })
    }

    pub fn has_toolpaths(&self) -> bool {
        let is_a_package = self
            .ending()
            .is_some_and(|ending| PACKAGE.eq_ignore_ascii_case(ending));

        self.is_a_gcode() && !is_a_package
    }

    pub(crate) fn ending(&self) -> Option<&str> {
        let (stem, ending) = self.name().rsplit_once('.')?;

        (!stem.is_empty()).then_some(ending)
    }

    pub fn is_hidden(&self) -> bool {
        self.name().starts_with('.')
    }

    pub(crate) fn holds_pictures(&self) -> bool {
        self.name() == PICTURES
    }

    pub fn parent(&self) -> Option<Self> {
        self.0
            .rsplit_once(FOLDER_ENDS)
            .map(|(parent, _)| Self(parent.to_owned()))
    }

    pub fn join(&self, name: &str) -> Option<Self> {
        is_a_segment(name).then(|| Self(format!("{self}{FOLDER_ENDS}{name}")))
    }

    pub(crate) fn once_unpacked(&self) -> Self {
        let is_package = self.is_among_gcodes()
            && self
                .ending()
                .is_some_and(|ending| ending.eq_ignore_ascii_case(PACKAGE));

        if is_package {
            Self(format!("{}gcode", &self.0[..self.0.len() - PACKAGE.len()]))
        } else {
            self.clone()
        }
    }

    pub fn covers(&self, other: &Self) -> bool {
        other
            .0
            .strip_prefix(&self.0)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(FOLDER_ENDS))
    }

    pub fn beneath(&self, folder: &Self) -> Option<&str> {
        self.0
            .strip_prefix(&folder.0)?
            .strip_prefix(FOLDER_ENDS)
            .filter(|rest| !rest.is_empty())
    }

    pub fn way_here(&self) -> Vec<Self> {
        let mut way: Vec<_> = self
            .0
            .match_indices(FOLDER_ENDS)
            .map(|(index, _)| Self(self.0[..index].to_owned()))
            .collect();

        way.push(self.clone());
        way
    }

    pub fn as_an_address(&self) -> String {
        self.0
            .split(FOLDER_ENDS)
            .map(|segment| utf8_percent_encode(segment, NOT_IN_A_SEGMENT).to_string())
            .collect::<Vec<_>>()
            .join("/")
    }

    pub fn served_at(&self) -> String {
        format!("{SERVED_UNDER}{}", self.as_an_address())
    }
}

pub(super) fn is_a_segment(name: &str) -> bool {
    !name.trim().is_empty()
        && !matches!(name, "." | "..")
        && !name.contains(['/', '\\'])
        && !name.chars().any(char::is_control)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(text: &str) -> FilePath {
        FilePath::parse(text).unwrap()
    }

    #[test]
    fn a_path_knows_its_root_its_name_and_the_way_to_it() {
        let file = path("/gcodes/my parts/50% ł.gcode");

        assert_eq!(file.root(), "gcodes");
        assert_eq!(file.in_its_root(), "my parts/50% ł.gcode");
        assert_eq!(file.name(), "50% ł.gcode");
        assert_eq!(file.parent(), Some(path("gcodes/my parts")));
        assert_eq!(
            file.way_here(),
            [path("gcodes"), path("gcodes/my parts"), file.clone()]
        );
        assert_eq!(path("config_examples").title(), "Config examples");
        assert_eq!(path("gcodes").title(), "G-codes");
    }

    #[test]
    fn an_address_leads_back_to_its_file() {
        let file = path("gcodes/a+b #1?/50% ł.gcode");

        assert_eq!(
            file.served_at(),
            "/server/files/gcodes/a%2Bb%20%231%3F/50%25%20%C5%82.gcode"
        );
        assert_eq!(FilePath::from_an_address(&file.as_an_address()), Some(file));
    }

    #[test]
    fn a_path_that_leads_out_of_its_root_is_none() {
        for text in [
            "",
            "/",
            "gcodes/../config",
            "gcodes/.",
            "gcodes/a\nb",
            "a\\b",
        ] {
            assert_eq!(FilePath::parse(text), None, "{text:?}");
        }

        assert_eq!(path("gcodes").join("a/b"), None);
        assert_eq!(FilePath::from_an_address("gcodes/%2e%2e/a"), None);
    }

    #[test]
    fn a_folder_covers_what_is_in_it_and_not_what_begins_alike() {
        let parts = path("gcodes/parts");

        assert!(parts.covers(&path("gcodes/parts/a.gcode")));
        assert!(parts.covers(&parts));
        assert!(!parts.covers(&path("gcodes/parts2/a.gcode")));
        assert_eq!(path("gcodes/parts/x/a").beneath(&parts), Some("x/a"));
        assert_eq!(parts.beneath(&parts), None);
    }

    #[test]
    fn only_a_file_klipper_can_print_is_a_gcode() {
        for name in ["gcodes/a.gcode", "gcodes/a.GCO", "gcodes/b/c.ufp"] {
            assert!(path(name).is_a_gcode(), "{name}");
        }

        for name in [
            "config/a.gcode",
            "gcodes/a.stl",
            "gcodes/.gcode",
            "gcodes/g",
        ] {
            assert!(!path(name).is_a_gcode(), "{name}");
        }

        assert_eq!(
            path("gcodes/b/c.ufp").once_unpacked(),
            path("gcodes/b/c.gcode")
        );
        assert_eq!(path("config/c.ufp").once_unpacked(), path("config/c.ufp"));
    }
}
