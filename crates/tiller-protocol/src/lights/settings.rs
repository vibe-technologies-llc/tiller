use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::{Look, StageLooks};

pub const MOST_PARTS: usize = 16;
pub const MOST_SCENES: usize = 32;

const MOST_LOOKS_IN_A_SCENE: usize = 64;
const LONGEST_NAME: usize = 48;
const LONGEST_UNTIL_IT_GOES_OUT: u32 = 7 * 24 * 60;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum LightsError {
    #[error("a part and a scene need a name")]
    NameMissing,
    #[error("the name \"{0}\" is too long")]
    NameTooLong(String),
    #[error("there are two parts named \"{0}\"")]
    NameTaken(String),
    #[error("\"{0}\" has to begin at light 1 or later and end no earlier than it begins")]
    UnfitRange(String),
    #[error("\"{one}\" and \"{other}\" both have light {light}")]
    Overlap {
        one: String,
        other: String,
        light: u32,
    },
    #[error("the brightness is from 1 to 100, not {0}")]
    UnfitBrightness(u8),
    #[error("a strip has {MOST_PARTS} parts at most")]
    TooManyParts,
    #[error("there are {MOST_SCENES} scenes at most")]
    TooManyScenes,
    #[error("a scene has {MOST_LOOKS_IN_A_SCENE} looks at most")]
    TooManyLooks,
    #[error("a scene needs at least one look")]
    EmptyScene,
    #[error("lights go out after {LONGEST_UNTIL_IT_GOES_OUT} minutes at most, or never with 0")]
    GoesOutTooLate,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct LightPart {
    pub name: String,
    pub first: u32,
    pub last: u32,
    #[serde(default)]
    pub is_reversed: bool,
    #[serde(default = "full")]
    pub brightness: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub always: Option<Look>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looks: Option<StageLooks>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct StripSettings {
    pub is_used: bool,
    pub is_reversed: bool,
    pub brightness: u8,
    pub parts: Vec<LightPart>,
}

const fn full() -> u8 {
    100
}

impl Default for StripSettings {
    fn default() -> Self {
        Self {
            is_used: false,
            is_reversed: false,
            brightness: full(),
            parts: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct SceneLook {
    pub strip: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct LightScene {
    pub name: String,
    pub looks: Vec<SceneLook>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(default)]
pub struct LightsSettings {
    pub strips: BTreeMap<String, StripSettings>,
    pub looks: StageLooks,
    pub goes_out_after_minutes: u32,
    pub scenes: Vec<LightScene>,
}

impl Default for LightsSettings {
    fn default() -> Self {
        Self {
            strips: BTreeMap::new(),
            looks: StageLooks::default(),
            goes_out_after_minutes: 10,
            scenes: Vec::new(),
        }
    }
}

impl LightPart {
    pub fn has(&self, light: u32) -> bool {
        (self.first..=self.last).contains(&light)
    }
}

impl StripSettings {
    pub fn part(&self, name: &str) -> Option<&LightPart> {
        self.parts.iter().find(|part| part.name == name)
    }

    pub fn beyond(&self, leds: u32) -> impl Iterator<Item = &LightPart> {
        self.parts.iter().filter(move |part| part.last > leds)
    }

    pub fn refuse_what_is_unfit(&self) -> Result<(), LightsError> {
        refuse_brightness(self.brightness)?;

        if self.parts.len() > MOST_PARTS {
            return Err(LightsError::TooManyParts);
        }

        let mut names = BTreeSet::new();

        for part in &self.parts {
            refuse_name(&part.name)?;
            refuse_brightness(part.brightness)?;

            if part.first == 0 || part.last < part.first {
                return Err(LightsError::UnfitRange(part.name.clone()));
            }

            if !names.insert(part.name.as_str()) {
                return Err(LightsError::NameTaken(part.name.clone()));
            }
        }

        let mut along = self.parts.iter().collect::<Vec<_>>();

        along.sort_by_key(|part| part.first);

        match along.windows(2).find(|pair| pair[0].has(pair[1].first)) {
            None => Ok(()),

            Some(pair) => Err(LightsError::Overlap {
                one: pair[0].name.clone(),
                other: pair[1].name.clone(),
                light: pair[1].first,
            }),
        }
    }
}

impl LightScene {
    pub fn refuse_what_is_unfit(&self) -> Result<(), LightsError> {
        refuse_name(&self.name)?;

        match self.looks.len() {
            0 => Err(LightsError::EmptyScene),
            1..=MOST_LOOKS_IN_A_SCENE => Ok(()),
            _ => Err(LightsError::TooManyLooks),
        }
    }
}

impl LightsSettings {
    pub fn goes_out_after(&self) -> Option<Duration> {
        (self.goes_out_after_minutes > 0)
            .then(|| Duration::from_mins(self.goes_out_after_minutes.into()))
    }

    pub fn refuse_what_is_unfit(&self) -> Result<(), LightsError> {
        if self.goes_out_after_minutes > LONGEST_UNTIL_IT_GOES_OUT {
            return Err(LightsError::GoesOutTooLate);
        }

        if self.scenes.len() > MOST_SCENES {
            return Err(LightsError::TooManyScenes);
        }

        self.strips
            .values()
            .try_for_each(StripSettings::refuse_what_is_unfit)?;
        self.scenes
            .iter()
            .try_for_each(LightScene::refuse_what_is_unfit)
    }
}

fn refuse_name(name: &str) -> Result<(), LightsError> {
    if name.trim().is_empty() {
        return Err(LightsError::NameMissing);
    }

    if name.chars().count() > LONGEST_NAME {
        return Err(LightsError::NameTooLong(name.to_owned()));
    }

    Ok(())
}

fn refuse_brightness(brightness: u8) -> Result<(), LightsError> {
    if (1..=100).contains(&brightness) {
        Ok(())
    } else {
        Err(LightsError::UnfitBrightness(brightness))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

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

    fn strip_of(parts: Vec<LightPart>) -> StripSettings {
        StripSettings {
            parts,
            ..StripSettings::default()
        }
    }

    #[test]
    fn parts_side_by_side_are_fine_and_ones_that_overlap_are_named() {
        let beside = strip_of(vec![part("logo", 6, 10), part("chamber", 1, 5)]);
        let overlapping = strip_of(vec![part("logo", 5, 10), part("chamber", 1, 5)]);

        assert_eq!(beside.refuse_what_is_unfit(), Ok(()));
        assert_eq!(
            overlapping.refuse_what_is_unfit(),
            Err(LightsError::Overlap {
                one: "chamber".to_owned(),
                other: "logo".to_owned(),
                light: 5,
            })
        );
    }

    #[test]
    fn a_part_needs_a_name_of_its_own_and_a_range() {
        let refused = |parts| strip_of(parts).refuse_what_is_unfit().unwrap_err();

        assert_eq!(refused(vec![part(" ", 1, 1)]), LightsError::NameMissing);
        assert_eq!(
            refused(vec![part("a", 0, 1)]),
            LightsError::UnfitRange("a".to_owned())
        );
        assert_eq!(
            refused(vec![part("a", 3, 2)]),
            LightsError::UnfitRange("a".to_owned())
        );
        assert_eq!(
            refused(vec![part("a", 1, 1), part("a", 2, 2)]),
            LightsError::NameTaken("a".to_owned())
        );
        assert_eq!(
            refused(
                (1..=17)
                    .map(|light| part(&light.to_string(), light, light))
                    .collect()
            ),
            LightsError::TooManyParts
        );
    }

    #[test]
    fn a_part_beyond_the_end_is_found() {
        let strip = strip_of(vec![part("chamber", 1, 5), part("logo", 6, 10)]);

        assert_eq!(strip.beyond(10).count(), 0);
        assert_eq!(strip.beyond(9).next().unwrap().name, "logo");
    }

    #[test]
    fn what_a_later_or_an_earlier_version_wrote_is_read_with_the_defaults() {
        let read: LightsSettings = serde_json::from_value(json!({
            "strips": {"neopixel case": {"is_used": true, "parts": [
                {"name": "logo", "first": 1, "last": 2, "of_a_later_version": 1}
            ]}},
            "looks": {"done": {"shows": "still", "color": "#ffffff"}}
        }))
        .unwrap();

        let strip = &read.strips["neopixel case"];

        assert!(strip.is_used);
        assert_eq!(strip.brightness, 100);
        assert_eq!(strip.parts, [part("logo", 1, 2)]);
        assert_eq!(read.looks.heating, StageLooks::default().heating);
        assert_eq!(read.goes_out_after_minutes, 10);
    }
}
