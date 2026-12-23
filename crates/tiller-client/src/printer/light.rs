use std::fmt;

use tiller_protocol::{
    StatusTree,
    objects::{self, LightSettings},
};

use super::names;
use crate::Action;

const PWM_LED: &str = "led";
const NEOPIXEL: &str = "neopixel";
const DOTSTAR: &str = "dotstar";
const LIGHT_KINDS: [&str; 5] = [PWM_LED, NEOPIXEL, DOTSTAR, "pca9533", "pca9632"];
const USUAL_NEOPIXEL_ORDER: &str = "GRB";

#[derive(Clone, Debug, PartialEq)]
pub struct Light {
    pub object: String,
    pub name: String,
    pub leds: Vec<Led>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Led {
    pub color: LightColor,
    pub channels: Channels,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LightColor {
    pub red: f64,
    pub green: f64,
    pub blue: f64,
    pub white: f64,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Channel {
    Red,
    Green,
    Blue,
    White,
}

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub struct Channels([bool; Channel::ALL.len()]);

impl Light {
    pub fn is_on(&self) -> bool {
        self.leds.iter().any(|led| led.color.is_on())
    }

    pub fn channels(&self) -> Channels {
        Channel::ALL
            .into_iter()
            .filter(|channel| self.leds.iter().any(|led| led.channels.has(*channel)))
            .collect()
    }

    pub fn switch(&self) -> Action {
        let brightness = if self.is_on() { 0.0 } else { 1.0 };

        Action::SetLight {
            object: self.object.clone(),
            led: None,
            color: LightColor::shown([brightness; 4], self.channels()),
        }
    }

    pub(super) fn is_one(object: &str) -> bool {
        LIGHT_KINDS.contains(&names::kind(object))
    }

    pub(super) fn read(status: &StatusTree, object: &str) -> Option<Self> {
        let strip: objects::LightStrip = status.read(object)?;
        let settings: LightSettings = status.setting(object).unwrap_or_default();
        let kind = names::kind(object);

        let leds = strip
            .color_data
            .into_iter()
            .enumerate()
            .map(|(index, brightness)| {
                let channels = Channels::of_led(kind, &settings, index);

                Led {
                    color: LightColor::shown(brightness, channels),
                    channels,
                }
            })
            .collect();

        Some(Self {
            object: object.to_owned(),
            name: names::display_name(object),
            leds,
        })
    }
}

impl LightColor {
    pub fn is_on(self) -> bool {
        Channel::ALL
            .into_iter()
            .any(|channel| self.of(channel) > 0.0)
    }

    pub fn of(self, channel: Channel) -> f64 {
        match channel {
            Channel::Red => self.red,
            Channel::Green => self.green,
            Channel::Blue => self.blue,
            Channel::White => self.white,
        }
    }

    fn shown([red, green, blue, white]: [f64; 4], channels: Channels) -> Self {
        let lit = |channel, brightness| {
            if channels.has(channel) {
                brightness
            } else {
                0.0
            }
        };

        Self {
            red: lit(Channel::Red, red),
            green: lit(Channel::Green, green),
            blue: lit(Channel::Blue, blue),
            white: lit(Channel::White, white),
        }
    }
}

impl Channel {
    pub const ALL: [Self; 4] = [Self::Red, Self::Green, Self::Blue, Self::White];

    pub(crate) fn parameter(self) -> &'static str {
        match self {
            Self::Red => "RED",
            Self::Green => "GREEN",
            Self::Blue => "BLUE",
            Self::White => "WHITE",
        }
    }

    fn letter(self) -> char {
        match self {
            Self::Red => 'R',
            Self::Green => 'G',
            Self::Blue => 'B',
            Self::White => 'W',
        }
    }

    fn index(self) -> usize {
        match self {
            Self::Red => 0,
            Self::Green => 1,
            Self::Blue => 2,
            Self::White => 3,
        }
    }
}

impl fmt::Display for Channel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Red => "red",
            Self::Green => "green",
            Self::Blue => "blue",
            Self::White => "white",
        })
    }
}

impl Channels {
    const EVERY: Self = Self([true; Channel::ALL.len()]);

    pub fn has(self, channel: Channel) -> bool {
        self.0[channel.index()]
    }

    fn of_led(kind: &str, settings: &LightSettings, index: usize) -> Self {
        match kind {
            PWM_LED => Self::wired(settings),
            DOTSTAR => Self::spelled("RGB"),

            NEOPIXEL => {
                let orders = &settings.color_order;
                let order = orders.get(index).or_else(|| orders.first());

                Self::spelled(order.map_or(USUAL_NEOPIXEL_ORDER, String::as_str))
            }

            _ => Self::EVERY,
        }
    }

    fn wired(settings: &LightSettings) -> Self {
        let wired = Self([
            settings.red_pin.is_some(),
            settings.green_pin.is_some(),
            settings.blue_pin.is_some(),
            settings.white_pin.is_some(),
        ]);

        if wired == Self::default() {
            Self::EVERY
        } else {
            wired
        }
    }

    fn spelled(order: &str) -> Self {
        Channel::ALL
            .into_iter()
            .filter(|channel| order.contains(channel.letter()))
            .collect()
    }
}

impl FromIterator<Channel> for Channels {
    fn from_iter<I: IntoIterator<Item = Channel>>(channels: I) -> Self {
        let mut known = Self::default();

        for channel in channels {
            known.0[channel.index()] = true;
        }

        known
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    fn read(object: &str, section: &Value, color_data: &Value) -> Light {
        let mut status = StatusTree::default();

        status.insert("configfile", json!({"settings": {object: section}}));
        status.insert(object, json!({"color_data": color_data}));

        Light::read(&status, object).unwrap()
    }

    fn channels(light: &Light) -> Vec<String> {
        light
            .leds
            .iter()
            .map(|led| {
                Channel::ALL
                    .into_iter()
                    .filter(|channel| led.channels.has(*channel))
                    .map(Channel::letter)
                    .collect()
            })
            .collect()
    }

    #[test]
    fn a_led_has_the_channels_it_is_configured_with() {
        let dark = json!([[0, 0, 0, 0]]);
        let two = json!([[0, 0, 0, 0], [0, 0, 0, 0]]);

        let read_as = [
            ("led a", json!({"white_pin": "PA1"}), &dark, vec!["W"]),
            ("led a", json!({}), &dark, vec!["RGBW"]),
            ("neopixel a", json!({}), &two, vec!["RGB", "RGB"]),
            (
                "neopixel a",
                json!({"color_order": ["GRBW"]}),
                &two,
                vec!["RGBW", "RGBW"],
            ),
            (
                "neopixel a",
                json!({"color_order": ["GRB", "GRBW"]}),
                &two,
                vec!["RGB", "RGBW"],
            ),
            ("dotstar a", json!({}), &dark, vec!["RGB"]),
            ("pca9533 a", json!({}), &dark, vec!["RGBW"]),
            (
                "pca9632 a",
                json!({"color_order": "WBGR"}),
                &dark,
                vec!["RGBW"],
            ),
        ];

        for (object, section, color_data, expected) in read_as {
            let light = read(object, &section, color_data);

            assert_eq!(channels(&light), expected, "{object}");
        }
    }

    #[test]
    fn a_switch_lights_every_channel_there_is_and_puts_a_lit_one_out() {
        let switched = |color_data| match read("dotstar a", &json!({}), &color_data).switch() {
            Action::SetLight { color, .. } => Channel::ALL.map(|channel| color.of(channel) > 0.0),
            other => panic!("a light was expected, not {other:?}"),
        };

        assert_eq!(
            switched(json!([[0.0, 0.0, 0.0, 0.0]])),
            [true, true, true, false]
        );
        assert_eq!(switched(json!([[0.0, 0.3, 0.0, 0.0]])), [false; 4]);
    }

    #[test]
    fn a_channel_a_led_lacks_does_not_light_it() {
        let light = read("dotstar a", &json!({}), &json!([[0.0, 0.0, 0.0, 1.0]]));

        assert!(!light.is_on());
    }
}
