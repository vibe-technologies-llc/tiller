use std::fmt::Write as _;

use sha2::{Digest as _, Sha256};

use super::settings::{Setting, Value, Values, pause_settings, purge_settings, variable_on};
use crate::{
    MacroFile, PAUSE, PURGE, TIMELAPSE,
    klipper_config::{ConfigText, Item, Section, lines_of},
};

#[derive(Clone, Copy, Debug)]
pub struct Shipped {
    pub file: MacroFile,
    pub settings: fn() -> Vec<Setting>,
    pub needed_only_to: Option<&'static str>,
    pub known_by: Option<&'static str>,
    pub needs_section: Option<&'static str>,
    pub versions: &'static [&'static str],
}

pub const SHIPPED: [Shipped; 3] = [
    Shipped {
        file: PURGE,
        settings: purge_settings,
        needed_only_to: None,
        known_by: None,
        needs_section: None,
        versions: &[
            "40ba7cb1d6818234ef10055b59c03c04e6d2b60148c8061c6b670dd128f11b62",
            "c879d36a54d796e1dab5553aae5461979ea55d2d63eb7060766c4ffeb910645d",
            "dd2c073d27a94d82f7a2aed597f96ba79aa7520a537060bc922ecb9cb8e3333f",
            "6bb5e4e166adf9e43ddd0e20fe6c7fcfedc1efb7139d8c7681add58f4b72081a",
            "d034cc4ed7a0abf8e658e9877f27865144543b6bfc37e4e6d7d2ea302ed46695",
            "65f6fef45a226ad9c12a29816d225023e5b9ef243d7739708cd729f7dc3095f0",
            "48a00eee2d928aeee500da4e9468a41534465739e17bf56f05f90bfe0abc084e",
            "d3b3a6c544f207a6132dccd080548082142b049b93063cc5bfb3f04cc3586781",
        ],
    },
    Shipped {
        file: TIMELAPSE,
        settings: Vec::new,
        needed_only_to: Some("park the nozzle for each picture of a time-lapse"),
        known_by: None,
        needs_section: None,
        versions: &["4df555d39dccec499bc6d73c0387fefb0d1bac82004b21154640d9820b3b6def"],
    },
    Shipped {
        file: PAUSE,
        settings: pause_settings,
        needed_only_to: Some(
            "lift the nozzle off a print that is paused or cancelled and park it, and to switch \
             the heaters off on a cancel",
        ),
        known_by: Some("_TILLER_STEP_ASIDE"),
        needs_section: Some("pause_resume"),
        versions: &["23550f1d728ab859d52da71d43885f10253ea9d79d433fb120a08e8ed6312e27"],
    },
];

impl Shipped {
    pub fn name(&self) -> &'static str {
        self.file.name
    }

    pub fn is_optional(&self) -> bool {
        self.needed_only_to.is_some()
    }

    pub fn keeps_its_settings(&self) -> bool {
        !(self.settings)().is_empty()
    }

    pub fn latest(&self) -> usize {
        self.versions.len()
    }

    pub fn macros(&self) -> Vec<String> {
        sections_of(self.file.contents)
            .iter()
            .filter_map(Section::macro_name)
            .collect()
    }

    pub fn version_of(&self, contents: &str) -> Option<usize> {
        let mark = mark_of(contents, &(self.settings)());

        self.versions
            .iter()
            .position(|version| *version == mark)
            .map(|index| index + 1)
    }

    pub fn values_in(&self, contents: &str) -> Values {
        let sections = sections_of(contents);
        let ours = self.macros();
        let is_ours = |section: &&Section| {
            section
                .macro_name()
                .is_some_and(|name| ours.contains(&name))
        };

        (self.settings)()
            .iter()
            .filter_map(|setting| {
                let value = sections
                    .iter()
                    .filter(is_ours)
                    .find_map(|section| section.variable(setting.variable))?;

                Some((setting.variable, setting.read(&value)?))
            })
            .collect::<Vec<(&'static str, Value)>>()
            .into_iter()
            .collect()
    }
}

pub fn sections_of(contents: &str) -> Vec<Section> {
    ConfigText::read(contents)
        .items
        .into_iter()
        .filter_map(|item| match item {
            Item::Section(section) => Some(section),
            Item::Include { .. } => None,
        })
        .collect()
}

fn mark_of(contents: &str, settings: &[Setting]) -> String {
    let is_setting = |name: &str| settings.iter().any(|setting| setting.variable == name);

    let lines = lines_of(contents)
        .map(|line| match variable_on(line.text) {
            Some((name, _)) if is_setting(name) => name,
            _ => line.text.trim_end(),
        })
        .collect::<Vec<_>>();

    in_hex(&Sha256::digest(lines.join("\n").trim_end()))
}

pub fn in_hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");

        text
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_version_known_is_the_file_shipped_so_a_changed_file_adds_its_own_below() {
        for shipped in SHIPPED {
            let mark = mark_of(shipped.file.contents, &(shipped.settings)());

            assert_eq!(
                shipped.versions.last(),
                Some(&mark.as_str()),
                "{} is not the newest of its versions",
                shipped.name()
            );
        }
    }

    #[test]
    fn a_copy_is_known_by_what_it_does_and_not_by_its_settings_or_line_endings() {
        let [purge, ..] = SHIPPED;
        let set = purge
            .file
            .contents
            .replace("variable_length_mm: 30.0", "variable_length_mm = 45")
            .replace('\n', "\r\n");
        let edited = purge
            .file
            .contents
            .replace("set hop = 2.0", "set hop = 3.0");

        assert_eq!(purge.version_of(&set), Some(purge.latest()));
        assert_eq!(purge.values_in(&set)["length_mm"], Value::Number(45.0));
        assert_eq!(purge.version_of(&edited), None);
    }
}
