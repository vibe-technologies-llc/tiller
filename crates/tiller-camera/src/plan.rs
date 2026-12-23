use std::path::PathBuf;

use tiller_protocol::calls::cameras::{
    Encoder, FrameSize, InputFormat, Making, NetworkCamera, PictureQuality, Preset, Profile,
    RunningCamera, VideoQuality,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Input {
    Device {
        path: PathBuf,
        format: InputFormat,
        size: FrameSize,
        frame_rate: f32,
    },
    Network(NetworkCamera),
    RaspberryPi {
        index: u8,
        size: FrameSize,
        frame_rate: u32,
    },
    TestPicture {
        size: FrameSize,
        frame_rate: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pictures {
    Untouched,
    Made {
        frame_rate: u32,
        quality: PictureQuality,
        only_keyframes: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rate {
    Kilobits(u32),
    Quality(VideoQuality),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Encoding {
    pub encoder: Encoder,
    pub device: Option<String>,
    pub size: Option<FrameSize>,
    pub frame_rate: u32,
    pub rate: Rate,
    pub frames_between_keyframes: u32,
    pub preset: Option<Preset>,
    pub profile: Option<Profile>,
    pub threads: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Video {
    Untouched,
    Encoded(Encoding),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub input: Input,
    pub input_format: Option<InputFormat>,
    pub input_size: Option<FrameSize>,
    pub frame_rate: u32,
    pub pictures: Option<Pictures>,
    pub video: Option<Video>,
}

impl Plan {
    pub fn described(&self) -> RunningCamera {
        let encoding = match &self.video {
            Some(Video::Encoded(encoding)) => Some(encoding),
            Some(Video::Untouched) | None => None,
        };

        #[allow(clippy::cast_precision_loss)]
        let frame_rate = self.frame_rate as f32;

        RunningCamera {
            format: self.input_format,
            size: self.input_size,
            frame_rate,
            pictures: self.pictures.map(|pictures| match pictures {
                Pictures::Untouched => Making::Untouched,
                Pictures::Made { .. } => Making::Made,
            }),
            video: self.video.as_ref().map(|video| match video {
                Video::Untouched => Making::Untouched,
                Video::Encoded(_) => Making::Made,
            }),
            encoder: encoding.map(|encoding| encoding.encoder),
            encoder_device: encoding.and_then(|encoding| encoding.device.clone()),
        }
    }
}
