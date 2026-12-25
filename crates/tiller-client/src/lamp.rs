use std::iter;

use crate::{
    Action, Channel, Channels, Light, LightColor, Scale, Session, shared_reason,
    tell_apart::{Named, tell_apart},
};

const PERCENT: f64 = 100.0;
const FULL_BYTE: f64 = 255.0;
const SWITCH_AND_BRIGHTNESS: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub struct Lamp {
    pub object: String,
    pub name: String,
    pub leds: usize,
    channels: Channels,
    channels_of_each: Vec<Channels>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShownLight {
    pub is_on: bool,
    pub is_even: bool,
    pub is_old: bool,
    pub brightness: f64,
    pub shares: [f64; 4],
    pub glow: Option<[u8; 3]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    White,
    Warm,
    Red,
    Orange,
    Green,
    Cyan,
    Blue,
    Purple,
}

impl Lamp {
    pub const SCALE: Scale = Scale {
        lowest: 0.0,
        highest: PERCENT,
        step: 1.0,
        decimals: 0,
    };
    pub const UNIT: &str = "%";
    pub const WHICH: &str = "What to set";
    pub const PARTS: [&str; 2] = ["All LEDs", "One LED"];
    pub const ONE: &str = "LED";
    pub const UNEVEN: &str =
        "The LEDs shine in different colours. What is set here is set for all.";

    pub fn all(session: &Session) -> Vec<Self> {
        let mut all: Vec<_> = session
            .known()
            .printer
            .lights()
            .iter()
            .filter(|light| !light.leds.is_empty())
            .map(Self::from)
            .collect();

        tell_apart(&mut all);
        all
    }

    pub fn channels(&self, led: Option<usize>) -> Vec<Channel> {
        led.and_then(|led| self.channels_of_each.get(led))
            .unwrap_or(&self.channels)
            .all()
    }

    pub fn has_colours(&self) -> bool {
        self.channels.all().len() > 1
    }

    pub fn has_more_to_set(&self) -> bool {
        self.has_colours() || self.leds > 1
    }

    pub fn more(&self) -> &'static str {
        if self.has_colours() {
            "Colour"
        } else {
            "Single LEDs"
        }
    }

    pub fn tints(&self, led: Option<usize>) -> Vec<Tint> {
        let channels = self.channels(led);
        let mixes_every_colour = [Channel::Red, Channel::Green, Channel::Blue]
            .iter()
            .all(|channel| channels.contains(channel));

        if mixes_every_colour {
            Tint::ALL.into()
        } else {
            Vec::new()
        }
    }

    pub fn numbered(&self) -> Scale {
        let count = u32::try_from(self.leds).unwrap_or(u32::MAX);

        Scale {
            lowest: 1.0,
            highest: f64::from(count),
            step: 1.0,
            decimals: 0,
        }
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn led_numbered(&self, number: f64) -> usize {
        (number.round().max(1.0) as usize - 1).min(self.leds.saturating_sub(1))
    }

    pub fn brightness_label(led: Option<usize>) -> String {
        led.map_or_else(
            || "Brightness".to_owned(),
            |led| format!("Brightness of LED {}", led + 1),
        )
    }

    pub fn shared_refusal(session: &Session) -> Option<String> {
        shared_reason(
            Self::all(session)
                .iter()
                .flat_map(|lamp| iter::repeat_n(lamp.refusal(session), SWITCH_AND_BRIGHTNESS)),
        )
    }

    pub fn refusal(&self, session: &Session) -> Option<String> {
        session
            .offer(&self.lit(None, LightColor::default()))
            .reason()
            .map(ToString::to_string)
    }

    pub fn switched(&self, session: &Session, is_on: bool) -> Action {
        match session.light_as_asked(&self.object) {
            Some(light) => light.switched(is_on),
            None => self.lit(None, LightColor::default()),
        }
    }

    pub fn dimmed_to(&self, session: &Session, led: Option<usize>, percent: f64) -> Action {
        let color = self.when_on(session, led);

        self.lit(led, color.at(percent / PERCENT))
    }

    pub fn with(
        &self,
        session: &Session,
        led: Option<usize>,
        channel: Channel,
        percent: f64,
    ) -> Action {
        let color = session
            .light_as_asked(&self.object)
            .map_or_default(|light| light.color(led));

        self.lit(led, color.with(channel, percent / PERCENT))
    }

    pub fn tinted(&self, session: &Session, led: Option<usize>, tint: Tint) -> Action {
        let brightness = self.when_on(session, led).brightness();
        let has_white = self.channels(led).contains(&Channel::White);

        self.lit(led, tint.color(has_white).at(brightness))
    }

    fn when_on(&self, session: &Session, led: Option<usize>) -> LightColor {
        session
            .light_as_asked(&self.object)
            .map_or_default(|light| light.color_when_on(led))
    }

    fn lit(&self, led: Option<usize>, color: LightColor) -> Action {
        Action::SetLight {
            object: self.object.clone(),
            led,
            color,
        }
    }
}

impl From<&Light> for Lamp {
    fn from(light: &Light) -> Self {
        Self {
            object: light.object.clone(),
            name: light.name.clone(),
            leds: light.leds.len(),
            channels: light.channels(),
            channels_of_each: light.leds.iter().map(|led| led.channels).collect(),
        }
    }
}

impl Named for Lamp {
    fn object(&self) -> &str {
        &self.object
    }

    fn name(&mut self) -> &mut String {
        &mut self.name
    }
}

impl ShownLight {
    pub fn of(session: &Session, object: &str, led: Option<usize>) -> Self {
        let known = session.known();
        let is_old = known.old_since.is_some();

        let Some(light) = known.printer.light(object) else {
            return Self {
                is_old,
                ..Self::default()
            };
        };
        let color = light.color(led);

        Self {
            is_on: light.is_on(),
            is_even: light.is_even(),
            is_old,
            brightness: color.brightness() * PERCENT,
            shares: Channel::ALL.map(|channel| color.of(channel) * PERCENT),
            glow: color.glow(),
        }
    }

    pub fn share_of(&self, channel: Channel) -> f64 {
        self.shares[channel.index()]
    }
}

impl Tint {
    pub const ALL: [Self; 8] = [
        Self::White,
        Self::Warm,
        Self::Red,
        Self::Orange,
        Self::Green,
        Self::Cyan,
        Self::Blue,
        Self::Purple,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::White => "White",
            Self::Warm => "Warm",
            Self::Red => "Red",
            Self::Orange => "Orange",
            Self::Green => "Green",
            Self::Cyan => "Cyan",
            Self::Blue => "Blue",
            Self::Purple => "Purple",
        }
    }

    pub fn glow(self) -> [u8; 3] {
        self.color(false).glow().unwrap_or_default()
    }

    pub(crate) fn color(self, has_white: bool) -> LightColor {
        LightColor::from(match self {
            Self::White if has_white => [0.0, 0.0, 0.0, 1.0],
            Self::White => [1.0, 1.0, 1.0, 0.0],
            Self::Warm => [1.0, 0.6, 0.25, 0.0],
            Self::Red => [1.0, 0.0, 0.0, 0.0],
            Self::Orange => [1.0, 0.4, 0.0, 0.0],
            Self::Green => [0.0, 1.0, 0.0, 0.0],
            Self::Cyan => [0.0, 1.0, 1.0, 0.0],
            Self::Blue => [0.0, 0.0, 1.0, 0.0],
            Self::Purple => [0.6, 0.0, 1.0, 0.0],
        })
    }
}

impl LightColor {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn glow(self) -> Option<[u8; 3]> {
        let mixed = [self.red, self.green, self.blue].map(|share| share + self.white);
        let full = mixed.into_iter().fold(0.0, f64::max);

        (full > 0.0).then(|| mixed.map(|share| (share / full * FULL_BYTE).round() as u8))
    }
}
