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
    pub lit_last: Option<LightColor>,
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

    pub fn is_even(&self) -> bool {
        let brightest = self.color(None);

        self.leds.iter().all(|led| led.color == brightest)
    }

    pub fn color(&self, led: Option<usize>) -> LightColor {
        match led {
            Some(led) => self.leds.get(led).map_or_default(|led| led.color),

            None => self
                .leds
                .iter()
                .map(|led| led.color)
                .reduce(|brightest, color| {
                    if color.brightness() > brightest.brightness() {
                        color
                    } else {
                        brightest
                    }
                })
                .unwrap_or_default(),
        }
    }

    pub fn color_when_on(&self, led: Option<usize>) -> LightColor {
        let color = self.color(led);

        if color.is_on() {
            return color;
        }

        let lit_last = match led {
            Some(led) => self.leds.get(led).and_then(|led| led.lit_last),
            None => self.leds.iter().find_map(|led| led.lit_last),
        };

        lit_last.unwrap_or_else(|| LightColor::shown([1.0; 4], self.channels_of(led)))
    }

    pub fn channels_of(&self, led: Option<usize>) -> Channels {
        match led {
            Some(led) => self.leds.get(led).map_or_default(|led| led.channels),

            None => self.channels(),
        }
    }

    pub fn switch(&self) -> Action {
        self.switched(!self.is_on())
    }

    pub fn switched(&self, is_on: bool) -> Action {
        Action::SetLight {
            object: self.object.clone(),
            led: None,
            color: if is_on {
                self.color_when_on(None)
            } else {
                LightColor::default()
            },
        }
    }

    pub(crate) fn set_to(mut self, led: Option<usize>, color: LightColor) -> Self {
        for (index, known) in self.leds.iter_mut().enumerate() {
            if led.is_none_or(|led| led == index) {
                *known = Led::lit(
                    color.fitted_to(known.channels),
                    known.channels,
                    known.lit_last,
                );
            }
        }

        self
    }

    pub(super) fn is_one(object: &str) -> bool {
        LIGHT_KINDS.contains(&names::kind(object))
    }

    pub(super) fn read(status: &StatusTree, object: &str, before: &[Self]) -> Option<Self> {
        let before = before.iter().find(|light| light.object == object);
        let strip: objects::LightStrip = status.read(object)?;
        let settings: LightSettings = status.setting(object).unwrap_or_default();
        let kind = names::kind(object);

        let leds = strip
            .color_data
            .into_iter()
            .enumerate()
            .map(|(index, brightness)| {
                let channels = Channels::of_led(kind, &settings, index);
                let lit_last = before
                    .and_then(|light| light.leds.get(index))
                    .and_then(|led| led.lit_last);

                Led::lit(LightColor::shown(brightness, channels), channels, lit_last)
            })
            .collect();

        Some(Self {
            object: object.to_owned(),
            name: names::display_name(object),
            leds,
        })
    }
}

impl Led {
    fn lit(color: LightColor, channels: Channels, lit_last: Option<LightColor>) -> Self {
        Self {
            color,
            channels,
            lit_last: Some(color).filter(|color| color.is_on()).or(lit_last),
        }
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

    pub fn brightness(self) -> f64 {
        Channel::ALL
            .into_iter()
            .map(|channel| self.of(channel))
            .fold(0.0, f64::max)
    }

    pub(crate) fn at(self, brightness: f64) -> Self {
        let full = self.brightness();

        if full <= 0.0 {
            return Self::default();
        }

        Self::from(Channel::ALL.map(|channel| self.of(channel) / full * brightness))
    }

    pub(crate) fn with(self, channel: Channel, brightness: f64) -> Self {
        let mut all = Channel::ALL.map(|channel| self.of(channel));

        all[channel.index()] = brightness;
        Self::from(all)
    }

    pub(crate) fn fitted_to(self, channels: Channels) -> Self {
        Self::shown(Channel::ALL.map(|channel| self.of(channel)), channels)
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

impl From<[f64; 4]> for LightColor {
    fn from(all: [f64; 4]) -> Self {
        let [red, green, blue, white] = all.map(|brightness| brightness.clamp(0.0, 1.0));

        Self {
            red,
            green,
            blue,
            white,
        }
    }
}

impl Channel {
    pub const ALL: [Self; 4] = [Self::Red, Self::Green, Self::Blue, Self::White];

    pub fn label(self) -> &'static str {
        match self {
            Self::Red => "Red",
            Self::Green => "Green",
            Self::Blue => "Blue",
            Self::White => "White",
        }
    }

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

    pub fn index(self) -> usize {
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

    pub fn all(self) -> Vec<Channel> {
        Channel::ALL
            .into_iter()
            .filter(|channel| self.has(*channel))
            .collect()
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

        Light::read(&status, object, &[]).unwrap()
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
    fn a_light_put_out_comes_back_as_it_was() {
        let color = LightColor::from([0.5, 0.25, 0.0, 0.0]);
        let light = read("dotstar a", &json!({}), &json!([[0.5, 0.25, 0.0, 0.0]]));

        let out = light.set_to(None, LightColor::default());

        assert!(!out.is_on());
        assert_eq!(out.color_when_on(None), color);
        assert_eq!(
            out.switch(),
            Action::SetLight {
                object: "dotstar a".to_owned(),
                led: None,
                color
            }
        );
    }

    #[test]
    fn a_channel_a_led_lacks_does_not_light_it() {
        let light = read("dotstar a", &json!({}), &json!([[0.0, 0.0, 0.0, 1.0]]));

        assert!(!light.is_on());
    }
}
