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
use tiller_protocol::calls::machine::V4l2Mode;

use super::Camera;

const GROUP: u8 = b'V';
const MOST_ENTRIES: u32 = 128;
const VIDEO_CAPTURE: u32 = 1;
const DISCRETE: u32 = 1;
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

const ASK_CAPABILITY: Opcode = opcode::read::<Capability>(GROUP, 0);
const NEXT_FORMAT: Opcode = opcode::read_write::<Format>(GROUP, 2);
const NEXT_FRAME_SIZE: Opcode = opcode::read_write::<FrameSize>(GROUP, 74);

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
}

pub fn camera(device: &Path) -> io::Result<Camera> {
    let without_waiting = i32::try_from(OFlags::NONBLOCK.bits()).unwrap_or_default();
    let device = OpenOptions::new()
        .read(true)
        .custom_flags(without_waiting)
        .open(device)?;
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
    })
}

fn modes(device: &File) -> Vec<V4l2Mode> {
    (0..MOST_ENTRIES)
        .map_while(|index| {
            let mut format = Format {
                index,
                buffer: VIDEO_CAPTURE,
                ..Format::default()
            };

            format.ask(device).ok()?;

            Some(format)
        })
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
    }

    #[test]
    fn what_is_no_camera_is_refused() {
        assert!(camera(Path::new("/dev/null")).is_err());
        assert!(camera(Path::new("/nonexistent/video0")).is_err());
    }
}
