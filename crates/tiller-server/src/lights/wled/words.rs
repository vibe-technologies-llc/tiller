use serde::Deserialize;
use serde_json::{Map, Value, json};
use tiller_protocol::lights::{Rgbw, ShownPart, Shows};

const MOST_LIGHTS: u32 = 8192;
const HAS_WHITE: u64 = 0b010;
const FULL: u8 = 255;
const RUNS_IN_ONE_REQUEST: usize = 100;

const KEPT_OF_A_SEGMENT: [&str; 18] = [
    "id", "start", "stop", "grp", "spc", "of", "on", "frz", "bri", "col", "fx", "sx", "ix", "pal",
    "sel", "rev", "mi", "cct",
];

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct Answer {
    pub state: WledState,
    pub info: WledInfo,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct WledState {
    pub on: bool,
    pub bri: i64,
    #[serde(default = "none")]
    pub ps: i64,
    #[serde(default = "none")]
    pub pl: i64,
    pub seg: Vec<Map<String, Value>>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct WledInfo {
    pub leds: WledLeds,
    #[serde(default)]
    pub uptime: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
pub struct WledLeds {
    pub count: u32,
    #[serde(default)]
    pub rgbw: bool,
    #[serde(default)]
    pub lc: u64,
}

const fn none() -> i64 {
    -1
}

impl WledLeds {
    pub fn usable(&self) -> u32 {
        self.count.min(MOST_LIGHTS)
    }

    pub fn has_white(&self) -> bool {
        self.rgbw || self.lc & HAS_WHITE != 0
    }
}

impl WledState {
    pub fn fingerprint(&self) -> Value {
        let segments = self.segments();

        json!([self.on, self.bri, self.ps, self.pl, segments])
    }

    pub fn as_a_request(&self) -> Value {
        if self.ps > 0 || self.pl > 0 {
            let preset = if self.pl > 0 { self.pl } else { self.ps };

            return json!({"on": self.on, "bri": self.bri.max(1), "tt": 0, "ps": preset});
        }

        json!({"on": self.on, "bri": self.bri.max(1), "tt": 0, "seg": self.segments()})
    }

    pub fn of_the_first_segment(&self, setting: &str) -> Option<i64> {
        self.seg.first()?.get(setting)?.as_i64()
    }

    pub fn pixels(&self, leds: u32) -> Vec<Rgbw> {
        let mut pixels = vec![Rgbw::DARK; leds as usize];

        if !self.on {
            return pixels;
        }

        for segment in &self.seg {
            let number = |key: &str| segment.get(key).and_then(Value::as_u64);
            let is_on = segment.get("on").and_then(Value::as_bool).unwrap_or(true);

            let (Some(start), Some(stop)) = (number("start"), number("stop")) else {
                continue;
            };
            let colour = segment
                .get("col")
                .and_then(|colours| colours.get(0))
                .map_or_default(colour_in);
            let brightness = number("bri").unwrap_or(FULL.into()).min(FULL.into());
            let level = f64::from(u8::try_from(brightness).unwrap_or(FULL)) / f64::from(FULL);

            for pixel in pixels
                .iter_mut()
                .take(usize::try_from(stop).unwrap_or(usize::MAX))
                .skip(usize::try_from(start).unwrap_or(usize::MAX))
                .filter(|_| is_on)
            {
                *pixel = colour.dimmed_to(level);
            }
        }

        pixels
    }

    fn segments(&self) -> Vec<Value> {
        self.seg
            .iter()
            .map(|segment| {
                segment
                    .iter()
                    .filter(|(key, _)| KEPT_OF_A_SEGMENT.contains(&key.as_str()))
                    .map(|(key, value)| (key.clone(), value.clone()))
                    .collect::<Map<_, _>>()
                    .into()
            })
            .collect()
    }

    fn after(&self, used: usize) -> impl Iterator<Item = Value> {
        self.seg
            .iter()
            .enumerate()
            .map(|(at, segment)| {
                segment
                    .get("id")
                    .and_then(Value::as_u64)
                    .and_then(|id| usize::try_from(id).ok())
                    .unwrap_or(at)
            })
            .filter(move |id| *id >= used)
            .map(|id| json!({"id": id, "stop": 0}))
    }
}

fn colour_in(channels: &Value) -> Rgbw {
    let channel = |at: usize| {
        channels
            .get(at)
            .and_then(Value::as_u64)
            .and_then(|channel| u8::try_from(channel).ok())
            .unwrap_or_default()
    };

    Rgbw::from([channel(0), channel(1), channel(2), channel(3)])
}

pub fn dark() -> Value {
    json!({"on": false, "tt": 0})
}

pub fn picture(parts: &[ShownPart], has_white: bool, known: &WledState) -> Value {
    if parts.iter().all(ShownPart::is_dark) {
        return dark();
    }

    let segments = parts
        .iter()
        .enumerate()
        .map(|(id, part)| segment(id, part, has_white))
        .chain(known.after(parts.len()))
        .collect::<Vec<_>>();

    json!({"on": true, "bri": FULL, "tt": 0, "mainseg": 0, "seg": segments})
}

struct Effect {
    id: u8,
    speed: u8,
    intensity: u8,
}

fn effect_of(part: &ShownPart) -> Effect {
    let (id, speed, intensity) = match part.look.shows {
        Shows::Dark | Shows::Still => (0, 128, 128),
        Shows::Blink => (1, 128, 128),
        Shows::Breathe => (2, 96, 128),
        Shows::Rainbow => (9, 96, 128),
        Shows::Chase => (13, 128, 0),
        Shows::Bar => (98, 128, hundredths(part.progress)),
    };

    Effect {
        id,
        speed,
        intensity,
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn hundredths(progress: f64) -> u8 {
    (progress.clamp(0.0, 1.0) * 100.0 + 1e-9).floor() as u8
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn brightness_of(level: f64) -> u8 {
    (level * f64::from(FULL))
        .round()
        .clamp(1.0, f64::from(FULL)) as u8
}

fn segment(id: usize, part: &ShownPart, has_white: bool) -> Value {
    let Effect {
        id: effect,
        speed,
        intensity,
    } = effect_of(part);
    let channels = |colour: Rgbw| {
        if has_white {
            colour.channels()
        } else {
            colour.on_a_strip_without_white().channels()
        }
    };

    json!({
        "id": id,
        "start": part.first,
        "stop": part.first + part.count,
        "grp": 1,
        "spc": 0,
        "of": 0,
        "on": !part.is_dark(),
        "frz": false,
        "bri": brightness_of(part.brightness),
        "col": [channels(part.look.color), channels(part.look.background), [0, 0, 0, 0]],
        "fx": effect,
        "sx": speed,
        "ix": intensity,
        "pal": 0,
        "sel": id == 0,
        "rev": part.is_reversed,
        "mi": false,
    })
}

pub fn one_segment(leds: u32, colour: Rgbw, known: &WledState) -> Value {
    let whole = json!({
        "id": 0,
        "start": 0,
        "stop": leds,
        "grp": 1,
        "spc": 0,
        "of": 0,
        "on": true,
        "frz": false,
        "bri": FULL,
        "col": [colour.channels(), [0, 0, 0, 0], [0, 0, 0, 0]],
        "fx": 0,
        "pal": 0,
        "sel": true,
        "rev": false,
        "mi": false,
    });
    let segments = [whole]
        .into_iter()
        .chain(known.after(1))
        .collect::<Vec<_>>();

    json!({"on": true, "bri": FULL, "tt": 0, "mainseg": 0, "seg": segments})
}

pub fn light_by_light(colours: &[Rgbw]) -> Vec<Value> {
    let mut runs = Vec::<(usize, usize, Rgbw)>::new();

    for (light, colour) in colours.iter().enumerate() {
        match runs.last_mut() {
            Some((_, stop, last)) if last == colour => *stop = light + 1,
            _ => runs.push((light, light + 1, *colour)),
        }
    }

    runs.chunks(RUNS_IN_ONE_REQUEST)
        .map(|runs| {
            let lights = runs
                .iter()
                .flat_map(|(start, stop, colour)| {
                    let [red, green, blue, white] = colour.channels();

                    [
                        json!(start),
                        json!(stop),
                        json!(format!("{red:02X}{green:02X}{blue:02X}{white:02X}")),
                    ]
                })
                .collect::<Vec<_>>();

            json!({"tt": 0, "seg": {"id": 0, "i": lights}})
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use tiller_protocol::lights::Look;

    use super::*;

    const RED: Rgbw = Rgbw::rgb(255, 0, 0);

    fn part(first: usize, count: usize, look: Look) -> ShownPart {
        ShownPart {
            name: None,
            first,
            count,
            is_reversed: false,
            brightness: 0.5,
            look,
            progress: 0.425,
        }
    }

    fn state_with(segments: &Value) -> WledState {
        serde_json::from_value(json!({"on": true, "bri": 128, "ps": -1, "pl": -1, "seg": segments}))
            .unwrap()
    }

    #[test]
    fn parts_become_segments_and_the_segments_left_over_go() {
        let known = state_with(&json!([{"id": 0}, {"id": 1}, {"id": 5}]));
        let bar = Look {
            shows: Shows::Bar,
            color: RED,
            background: Rgbw::rgb(1, 2, 3),
        };

        let asked = picture(&[part(0, 4, bar), part(4, 2, Look::DARK)], false, &known);
        let segments = asked["seg"].as_array().unwrap();

        assert_eq!(asked["on"], true);
        assert_eq!(segments.len(), 3);
        assert_eq!(segments[0]["fx"], 98);
        assert_eq!(segments[0]["ix"], 42);
        assert_eq!(segments[0]["bri"], 128);
        assert_eq!(segments[0]["stop"], 4);
        assert_eq!(
            segments[0]["col"],
            json!([[255, 0, 0, 0], [1, 2, 3, 0], [0, 0, 0, 0]])
        );
        assert_eq!(segments[1]["start"], 4);
        assert_eq!(segments[1]["on"], false);
        assert_eq!(segments[2], json!({"id": 5, "stop": 0}));
    }

    #[test]
    fn a_strip_with_nothing_to_show_is_turned_off() {
        let known = WledState::default();

        assert_eq!(picture(&[part(0, 4, Look::DARK)], true, &known), dark());
        assert_eq!(picture(&[], true, &known), dark());
    }

    #[test]
    fn what_was_there_is_asked_for_again_as_it_was() {
        let of_segments = state_with(&json!([{"id": 0, "start": 0, "stop": 3, "fx": 4, "len": 3}]));
        let of_a_preset = WledState {
            ps: 7,
            ..of_segments.clone()
        };

        assert_eq!(
            of_segments.as_a_request()["seg"],
            json!([{"id": 0, "start": 0, "stop": 3, "fx": 4}])
        );
        assert_eq!(of_a_preset.as_a_request()["ps"], 7);
        assert_eq!(of_a_preset.as_a_request().get("seg"), None);
    }

    #[test]
    fn lights_of_one_colour_go_as_one_run_and_many_runs_in_several_requests() {
        let few = light_by_light(&[RED, RED, Rgbw::DARK]);
        let many = (0..=255)
            .map(|level| Rgbw::rgb(level, 0, 0))
            .collect::<Vec<_>>();

        assert_eq!(
            few,
            [json!({"tt": 0, "seg": {"id": 0, "i": [0, 2, "FF000000", 2, 3, "00000000"]}})]
        );
        assert_eq!(light_by_light(&many).len(), 3);
    }

    #[test]
    fn pixels_are_told_from_the_segments() {
        let state = state_with(&json!([
            {"id": 0, "start": 0, "stop": 2, "on": true, "bri": 255, "col": [[255, 0, 0]]},
            {"id": 1, "start": 2, "stop": 9, "on": false, "bri": 255, "col": [[255, 0, 0]]}
        ]));

        assert_eq!(state.pixels(3), [RED, RED, Rgbw::DARK]);
    }
}
