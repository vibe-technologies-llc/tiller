mod controls;

use std::{
    fs::{File, OpenOptions},
    io,
    os::unix::fs::OpenOptionsExt as _,
    path::Path,
};

use rustix::{
    fs::OFlags,
    ioctl::{Opcode, Updater, ioctl, opcode},
};
use tiller_protocol::calls::{
    cameras::{self, CameraFormat, CameraSize, InputFormat},
    machine::V4l2Mode,
};

use self::controls::{
    Control, MenuEntry, NEXT_CHOICE, NEXT_CONTROL, READ_CONTROL, Reading, SET_CONTROL, Setting,
};
pub use self::controls::{controls, set_control};
use super::Camera;

const GROUP: u8 = b'V';
const MOST_ENTRIES: u32 = 128;
const VIDEO_CAPTURE: u32 = 1;
const DISCRETE: u32 = 1;
const USUAL_SIZES: [(u32, u32); 6] = [
    (640, 480),
    (800, 600),
    (1024, 768),
    (1280, 720),
    (1920, 1080),
    (3840, 2160),
];
const FORMATS_WE_READ: [(&[u8; 4], InputFormat); 7] = [
    (b"MJPG", InputFormat::Mjpeg),
    (b"JPEG", InputFormat::Mjpeg),
    (b"H264", InputFormat::H264),
    (b"NV12", InputFormat::Nv12),
    (b"YUYV", InputFormat::Yuyv),
    (b"UYVY", InputFormat::Uyvy),
    (b"YU12", InputFormat::Yuv420),
];
const TELLS_OF_THE_DEVICE: u32 = 1 << 31;
const FLAGS: [(u32, &str); 2] = [(1, "COMPRESSED"), (2, "EMULATED")];

#[repr(C)]
#[derive(Default)]
struct Capability {
    driver: [u8; 16],
    card: [u8; 32],
    bus: [u8; 32],
    version: u32,
    capabilities: u32,
    device_capabilities: u32,
    reserved: [u32; 3],
}

#[repr(C)]
#[derive(Default)]
struct Format {
    index: u32,
    buffer: u32,
    flags: u32,
    description: [u8; 32],
    four_letters: [u8; 4],
    bus_code: u32,
    reserved: [u32; 3],
}

#[repr(C)]
#[derive(Default)]
struct FrameSize {
    index: u32,
    four_letters: [u8; 4],
    kind: u32,
    width: u32,
    height: u32,
    rest: [u32; 4],
    reserved: [u32; 2],
}

#[repr(C)]
#[derive(Default)]
struct FrameInterval {
    index: u32,
    four_letters: [u8; 4],
    width: u32,
    height: u32,
    kind: u32,
    seconds: u32,
    in_parts_of: u32,
    rest: [u32; 4],
    reserved: [u32; 2],
}

const ASK_CAPABILITY: Opcode = opcode::read::<Capability>(GROUP, 0);
const NEXT_FORMAT: Opcode = opcode::read_write::<Format>(GROUP, 2);
const NEXT_FRAME_SIZE: Opcode = opcode::read_write::<FrameSize>(GROUP, 74);
const NEXT_FRAME_INTERVAL: Opcode = opcode::read_write::<FrameInterval>(GROUP, 75);

trait Question: Sized {
    fn ask(&mut self, device: &File) -> io::Result<()>;
}

macro_rules! questions {
    ($($question:ident: $opcode:ident,)*) => {
        $(
            impl Question for $question {
                #[allow(unsafe_code)]
                fn ask(&mut self, device: &File) -> io::Result<()> {
                    let question = unsafe { Updater::<$opcode, Self>::new(self) };

                    Ok(unsafe { ioctl(device, question) }?)
                }
            }
        )*
    };
}

questions! {
    Capability: ASK_CAPABILITY,
    Format: NEXT_FORMAT,
    FrameSize: NEXT_FRAME_SIZE,
    FrameInterval: NEXT_FRAME_INTERVAL,
    Control: NEXT_CONTROL,
    MenuEntry: NEXT_CHOICE,
    Reading: READ_CONTROL,
    Setting: SET_CONTROL,
}

fn opened(device: &Path) -> io::Result<File> {
    let without_waiting = i32::try_from(OFlags::NONBLOCK.bits()).unwrap_or_default();

    OpenOptions::new()
        .read(true)
        .custom_flags(without_waiting)
        .open(device)
}

pub fn camera(device: &Path) -> io::Result<Camera> {
    let device = opened(device)?;
    let mut told = Capability::default();

    told.ask(&device)?;

    let [_, major, minor, patch] = told.version.to_be_bytes();

    Ok(Camera {
        name: text(&told.card),
        driver: text(&told.driver),
        bus: text(&told.bus),
        version: format!("{major}.{minor}.{patch}"),
        capabilities: if told.capabilities & TELLS_OF_THE_DEVICE == 0 {
            told.capabilities
        } else {
            told.device_capabilities
        },
        modes: modes(&device),
        formats: formats_we_read(&device),
    })
}

fn formats(device: &File) -> impl Iterator<Item = Format> {
    (0..MOST_ENTRIES).map_while(|index| {
        let mut format = Format {
            index,
            buffer: VIDEO_CAPTURE,
            ..Format::default()
        };

        format.ask(device).ok()?;

        Some(format)
    })
}

fn formats_we_read(device: &File) -> Vec<CameraFormat> {
    formats(device)
        .filter_map(|told| {
            let (_, format) = FORMATS_WE_READ
                .into_iter()
                .find(|(four_letters, _)| **four_letters == told.four_letters)?;
            let sizes = sizes(device, told.four_letters);

            (!sizes.is_empty()).then(|| CameraFormat {
                format,
                description: text(&told.description),
                sizes,
            })
        })
        .collect()
}

fn sizes(device: &File, four_letters: [u8; 4]) -> Vec<CameraSize> {
    let mut sizes = Vec::new();

    for index in 0..MOST_ENTRIES {
        let mut told = FrameSize {
            index,
            four_letters,
            ..FrameSize::default()
        };

        if told.ask(device).is_err() {
            break;
        }

        if told.kind == DISCRETE {
            sizes.push((told.width, told.height));
        } else {
            sizes.extend(usual_sizes_in(&told));
            break;
        }
    }

    sizes
        .into_iter()
        .filter_map(|(width, height)| cameras::FrameSize::new(width, height).ok())
        .map(|size| CameraSize {
            size,
            frame_rates: frame_rates(device, four_letters, size),
        })
        .collect()
}

fn usual_sizes_in(told: &FrameSize) -> impl Iterator<Item = (u32, u32)> {
    let widths = told.width..=told.height;
    let heights = told.rest[1]..=told.rest[2];
    let steps = (told.rest[0].max(1), told.rest[3].max(1));

    USUAL_SIZES.into_iter().filter(move |(width, height)| {
        widths.contains(width)
            && heights.contains(height)
            && (width - widths.start()).is_multiple_of(steps.0)
            && (height - heights.start()).is_multiple_of(steps.1)
    })
}

fn frame_rates(device: &File, four_letters: [u8; 4], size: cameras::FrameSize) -> Vec<f32> {
    let mut rates = (0..MOST_ENTRIES)
        .map_while(|index| {
            let mut told = FrameInterval {
                index,
                four_letters,
                width: size.width(),
                height: size.height(),
                ..FrameInterval::default()
            };

            told.ask(device).ok()?;

            (told.kind == DISCRETE && told.seconds > 0)
                .then(|| rounded(told.in_parts_of, told.seconds))
        })
        .collect::<Vec<_>>();

    rates.sort_by(f32::total_cmp);
    rates
}

#[allow(clippy::cast_possible_truncation)]
fn rounded(frames: u32, seconds: u32) -> f32 {
    ((f64::from(frames) / f64::from(seconds) * 100.0).round() / 100.0) as f32
}

fn modes(device: &File) -> Vec<V4l2Mode> {
    formats(device)
        .filter_map(|format| {
            let resolutions = resolutions(device, format.four_letters);

            (!resolutions.is_empty()).then(|| V4l2Mode {
                format: text(&format.four_letters),
                description: text(&format.description),
                flags: FLAGS
                    .iter()
                    .filter(|(flag, _)| format.flags & flag != 0)
                    .map(|(_, name)| (*name).to_owned())
                    .collect(),
                resolutions,
            })
        })
        .collect()
}

fn resolutions(device: &File, four_letters: [u8; 4]) -> Vec<String> {
    (0..MOST_ENTRIES)
        .map_while(|index| {
            let mut size = FrameSize {
                index,
                four_letters,
                ..FrameSize::default()
            };

            size.ask(device).ok()?;

            (size.kind == DISCRETE).then(|| format!("{}x{}", size.width, size.height))
        })
        .collect()
}

fn text(bytes: &[u8]) -> String {
    let ends = bytes.iter().position(|byte| *byte == 0);

    String::from_utf8_lossy(&bytes[..ends.unwrap_or(bytes.len())]).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_questions_have_the_numbers_of_the_kernels_headers() {
        assert_eq!(ASK_CAPABILITY, 0x8068_5600);
        assert_eq!(NEXT_FORMAT, 0xc040_5602);
        assert_eq!(NEXT_FRAME_SIZE, 0xc02c_564a);
        assert_eq!(NEXT_FRAME_INTERVAL, 0xc034_564b);
        assert_eq!(NEXT_CONTROL, 0xc044_5624);
        assert_eq!(NEXT_CHOICE, 0xc02c_5625);
        assert_eq!(READ_CONTROL, 0xc008_561b);
        assert_eq!(SET_CONTROL, 0xc008_561c);
    }

    #[test]
    fn a_camera_of_any_size_offers_the_usual_ones() {
        let told = FrameSize {
            width: 32,
            height: 1920,
            rest: [2, 32, 1080, 2],
            ..FrameSize::default()
        };

        assert_eq!(
            usual_sizes_in(&told).collect::<Vec<_>>(),
            [
                (640, 480),
                (800, 600),
                (1024, 768),
                (1280, 720),
                (1920, 1080)
            ]
        );
    }

    #[test]
    fn a_control_is_named_as_v4l2_ctl_names_it() {
        assert_eq!(
            controls::key_of("White Balance Temperature, Auto"),
            "white_balance_temperature_auto"
        );
        assert_eq!(
            controls::key_of("Exposure, Dynamic Framerate"),
            "exposure_dynamic_framerate"
        );
    }

    #[test]
    fn what_is_no_camera_is_refused() {
        assert!(camera(Path::new("/dev/null")).is_err());
        assert!(camera(Path::new("/nonexistent/video0")).is_err());
        assert_eq!(controls(Path::new("/dev/null")).unwrap(), []);
        assert!(set_control(Path::new("/dev/null"), "focus", 1).is_err());
    }
}
