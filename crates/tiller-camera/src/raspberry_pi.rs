use std::{ffi::OsString, time::Duration};

use crate::{Programs, plan::Input, programs::RPICAM_VID, words::Secrets};

const LONGEST_LISTING: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Module {
    pub index: u8,
    pub sensor: String,
}

pub async fn modules(programs: &Programs) -> Vec<Module> {
    let Some(hello) = programs.rpicam_hello() else {
        return Vec::new();
    };

    let listing = programs
        .ask(
            RPICAM_VID,
            &hello,
            vec!["--list-cameras".into()],
            LONGEST_LISTING,
            Secrets::default(),
        )
        .await;

    listing.map_or_default(|listing| listed_in(listing.text()))
}

fn listed_in(listing: &str) -> Vec<Module> {
    listing
        .lines()
        .filter_map(|line| {
            let (index, about) = line.split_once(" : ")?;
            let sensor = about.split_ascii_whitespace().next()?;

            Some(Module {
                index: index.trim().parse().ok()?,
                sensor: sensor.to_owned(),
            })
        })
        .collect()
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

    #[test]
    fn the_modules_are_read_out_of_what_rpicam_lists() {
        let listing = "Available cameras\n-----------------\n\
                       0 : imx708 [4608x2592 10-bit RGGB] (/base/axi/pcie@120000/rp1/i2c@88000)\n    \
                       Modes: 'SRGGB10_CSI2P' : 1536x864 [120.13 fps - (768, 432)/3072x1728 crop]\n\
                       1 : ov5647 [2592x1944] (/base/soc/i2c0mux/i2c@1/ov5647@36)\n";

        let module = |index, sensor: &str| Module {
            index,
            sensor: sensor.to_owned(),
        };

        assert_eq!(
            listed_in(listing),
            [module(0, "imx708"), module(1, "ov5647")]
        );
        assert_eq!(listed_in("No cameras available!\n"), []);
    }
}
