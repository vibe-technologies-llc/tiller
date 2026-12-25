use tiller_client::{Channel, Fan, FilamentSensor, Lamp, Light, Output, Pin};

use crate::{PrinterControl, ShownButton, ShownDial, ShownScale, ShownTone, connection::View};

const PERCENT: f64 = 100.0;

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownOutputs {
    pub is_old: bool,
    pub refused: Option<String>,
    pub fans: Vec<ShownFan>,
    pub pins: Vec<ShownPin>,
    pub lights: Vec<ShownLight>,
    pub filament_sensors: Vec<ShownFilamentSensor>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownFan {
    pub id: String,
    pub name: String,
    pub is_settable: bool,
    pub dial: ShownDial,
    pub turns: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownPin {
    pub id: String,
    pub name: String,
    pub is_on: bool,
    pub switch: ShownButton,
    pub dial: Option<ShownDial>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLight {
    pub id: String,
    pub name: String,
    pub is_on: bool,
    pub switch: ShownButton,
    pub channels: Vec<ShownLightChannel>,
    pub leds: Vec<Option<String>>,
    pub colours_label: String,
    pub uneven: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownLightChannel {
    pub channel: ShownChannel,
    pub label: String,
    pub value: f64,
    pub shown: String,
    pub scale: ShownScale,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, uniffi::Enum)]
pub enum ShownChannel {
    Red,
    Green,
    Blue,
    White,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownFilamentSensor {
    pub id: String,
    pub name: String,
    pub tone: ShownTone,
    pub words: String,
}

impl ShownOutputs {
    pub(crate) fn of(view: &View) -> Self {
        let printer = view.printer();

        Self {
            is_old: view.is_old(),
            refused: Output::shared_refusal(view.session),
            fans: printer
                .fans()
                .iter()
                .map(|fan| ShownFan::of(view, fan))
                .collect(),
            pins: printer
                .pins()
                .iter()
                .map(|pin| ShownPin::of(view, pin))
                .collect(),
            lights: printer
                .lights()
                .iter()
                .map(|light| ShownLight::of(view, light))
                .collect(),
            filament_sensors: printer.filament_sensors().iter().map(Into::into).collect(),
        }
    }
}

impl ShownFan {
    fn of(view: &View, fan: &Fan) -> Self {
        let control = PrinterControl::Fan {
            id: fan.object.clone(),
        };

        Self {
            id: fan.object.clone(),
            name: fan.name.clone(),
            is_settable: fan.is_settable(),
            dial: view.dial(control, &fan.dial()),
            turns: fan.turns(),
        }
    }
}

impl ShownPin {
    fn of(view: &View, pin: &Pin) -> Self {
        let control = PrinterControl::Pin {
            id: pin.object.clone(),
        };

        Self {
            id: pin.object.clone(),
            name: pin.name.clone(),
            is_on: pin.is_on(),
            switch: view.button(pin.switch()),
            dial: pin.dial().map(|dial| view.dial(control, &dial)),
        }
    }
}

impl ShownLight {
    fn of(view: &View, light: &Light) -> Self {
        let channels = light.channels();
        let asked = view.session.light_as_asked(&light.object);
        let set = asked.unwrap_or(light).color(None);
        let lamp = Lamp::from(light);

        Self {
            id: light.object.clone(),
            name: light.name.clone(),
            is_on: light.is_on(),
            switch: view.button(light.switch()),
            channels: Channel::ALL
                .into_iter()
                .filter(|channel| channels.has(*channel))
                .map(|channel| ShownLightChannel::of(channel, set.of(channel) * PERCENT))
                .collect(),
            leds: light.leds.iter().map(|led| hex(led.color.glow())).collect(),
            colours_label: lamp.more().to_owned(),
            uneven: (!light.is_even()).then(|| Lamp::UNEVEN.to_owned()),
        }
    }
}

impl ShownLightChannel {
    fn of(channel: Channel, percent: f64) -> Self {
        let scale = ShownScale::from_parts(Lamp::SCALE, Lamp::UNIT);

        Self {
            channel: channel.into(),
            label: channel.label().to_owned(),
            value: percent,
            shown: scale.show(percent, Lamp::SCALE),
            scale,
        }
    }
}

fn hex(glow: Option<[u8; 3]>) -> Option<String> {
    glow.map(|[red, green, blue]| format!("#{red:02x}{green:02x}{blue:02x}"))
}

impl From<ShownChannel> for Channel {
    fn from(channel: ShownChannel) -> Self {
        match channel {
            ShownChannel::Red => Self::Red,
            ShownChannel::Green => Self::Green,
            ShownChannel::Blue => Self::Blue,
            ShownChannel::White => Self::White,
        }
    }
}

impl From<Channel> for ShownChannel {
    fn from(channel: Channel) -> Self {
        match channel {
            Channel::Red => Self::Red,
            Channel::Green => Self::Green,
            Channel::Blue => Self::Blue,
            Channel::White => Self::White,
        }
    }
}

impl From<&FilamentSensor> for ShownFilamentSensor {
    fn from(sensor: &FilamentSensor) -> Self {
        Self {
            id: sensor.object.clone(),
            name: sensor.name.clone(),
            tone: sensor.tone().into(),
            words: sensor.words().to_owned(),
        }
    }
}
