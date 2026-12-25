use std::{ffi::OsString, time::Duration};

use tiller_protocol::calls::cameras::{CameraFormat, CameraSize, FrameSize, InputFormat};

use crate::{Programs, plan::Input, programs::RPICAM_HELLO_NAME, words::Secrets};

const LONGEST_LISTING: Duration = Duration::from_secs(5);
const WHAT_RPICAM_VID_SENDS: InputFormat = InputFormat::Yuv420;
const WHAT_RPICAM_VID_SENDS_IN_WORDS: &str = "YUV 4:2:0";

#[derive(Clone, Debug, PartialEq)]
pub struct RaspberryPiModule {
    pub index: u8,
    pub sensor: String,
    modes: Vec<Mode>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Mode {
    width: u32,
    height: u32,
    frame_rate: f32,
}

impl Mode {
    fn covers(self, size: FrameSize) -> bool {
        self.width >= size.width() && self.height >= size.height()
    }
}

impl RaspberryPiModule {
    pub fn formats(&self) -> Vec<CameraFormat> {
        let sizes = self.sizes();

        if sizes.is_empty() {
            return Vec::new();
        }

        vec![CameraFormat {
            format: WHAT_RPICAM_VID_SENDS,
            description: WHAT_RPICAM_VID_SENDS_IN_WORDS.to_owned(),
            sizes,
        }]
    }

    fn sizes(&self) -> Vec<CameraSize> {
        let of_the_modes = self
            .modes
            .iter()
            .filter_map(|mode| FrameSize::new(mode.width, mode.height).ok());
        let mut sizes: Vec<_> = of_the_modes.chain(FrameSize::usual()).collect();

        sizes.sort_by_key(|size| (size.area(), size.width()));
        sizes.dedup();

        sizes
            .into_iter()
            .filter_map(|size| {
                Some(CameraSize {
                    size,
                    frame_rates: vec![self.fastest_covering(size)?],
                })
            })
            .collect()
    }

    fn fastest_covering(&self, size: FrameSize) -> Option<f32> {
        self.modes
            .iter()
            .filter(|mode| mode.covers(size))
            .map(|mode| mode.frame_rate)
            .max_by(f32::total_cmp)
    }
}

pub async fn modules(programs: &Programs) -> Vec<RaspberryPiModule> {
    let Some(hello) = programs.rpicam_hello() else {
        return Vec::new();
    };

    let listing = programs
        .ask(
            RPICAM_HELLO_NAME,
            &hello,
            vec!["--list-cameras".into()],
            LONGEST_LISTING,
            Secrets::default(),
        )
        .await;

    listing.map_or_default(|listing| listed_in(listing.text()))
}

fn listed_in(listing: &str) -> Vec<RaspberryPiModule> {
    let mut modules = Vec::<RaspberryPiModule>::new();

    for line in listing.lines() {
        if let Some(module) = headed_by(line) {
            modules.push(module);
        } else if let Some((module, mode)) = modules.last_mut().zip(mode_in(line)) {
            module.modes.push(mode);
        }
    }

    modules
}

fn headed_by(line: &str) -> Option<RaspberryPiModule> {
    let (index, about) = line.split_once(" : ")?;
    let sensor = about.split_ascii_whitespace().next()?;

    Some(RaspberryPiModule {
        index: index.trim().parse().ok()?,
        sensor: sensor.to_owned(),
        modes: Vec::new(),
    })
}

fn mode_in(line: &str) -> Option<Mode> {
    let (before, after) = line.split_once(" [")?;
    let (width, height) = before
        .split_ascii_whitespace()
        .next_back()?
        .split_once('x')?;
    let (frame_rate, _) = after.split_once(" fps")?;

    Some(Mode {
        width: width.parse().ok()?,
        height: height.parse().ok()?,
        frame_rate: frame_rate.parse().ok()?,
    })
}

pub fn arguments(input: &Input) -> Option<Vec<OsString>> {
    let Input::RaspberryPi {
        index,
        size,
        frame_rate,
    } = input
    else {
        return None;
    };

    let arguments = [
        "--camera",
        &index.to_string(),
        "--width",
        &size.width().to_string(),
        "--height",
        &size.height().to_string(),
        "--framerate",
        &frame_rate.to_string(),
        "--codec",
        "yuv420",
        "--timeout",
        "0",
        "--nopreview",
        "--flush",
        "--verbose",
        "0",
        "--output",
        "-",
    ];

    Some(arguments.map(OsString::from).to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LISTING: &str = "Available cameras\n-----------------\n\
        0 : imx708 [4608x2592 10-bit RGGB] (/base/axi/pcie@120000/rp1/i2c@88000)\n    \
        Modes: 'SRGGB10_CSI2P' : 1536x864 [120.13 fps - (768, 432)/3072x1728 crop]\n                             \
        2304x1296 [56.03 fps - (0, 0)/4608x2592 crop]\n                             \
        4608x2592 [14.35 fps - (0, 0)/4608x2592 crop]\n           \
        'SRGGB8' : 1536x864 [150.00 fps - (768, 432)/3072x1728 crop]\n\n\
        1 : ov5647 [2592x1944] (/base/soc/i2c0mux/i2c@1/ov5647@36)\n";

    fn offered(module: &RaspberryPiModule) -> Vec<(u32, u32, Vec<f32>)> {
        module
            .sizes()
            .into_iter()
            .map(|offered| {
                (
                    offered.size.width(),
                    offered.size.height(),
                    offered.frame_rates,
                )
            })
            .collect()
    }

    #[test]
    fn the_modules_are_read_out_of_what_rpicam_lists() {
        let modules = listed_in(LISTING);
        let named: Vec<_> = modules
            .iter()
            .map(|module| (module.index, module.sensor.as_str()))
            .collect();

        assert_eq!(named, [(0, "imx708"), (1, "ov5647")]);
        assert_eq!(modules[1].formats(), []);
        assert_eq!(listed_in("No cameras available!\n"), []);
    }

    #[test]
    fn the_usual_sizes_stand_beside_the_modes_at_the_fastest_rate_that_covers_them() {
        let modules = listed_in(LISTING);

        assert_eq!(
            offered(&modules[0]),
            [
                (640, 480, vec![150.0]),
                (854, 480, vec![150.0]),
                (1280, 720, vec![150.0]),
                (1536, 864, vec![150.0]),
                (1920, 1080, vec![56.03]),
                (2304, 1296, vec![56.03]),
                (3840, 2160, vec![14.35]),
            ]
        );
    }
}
