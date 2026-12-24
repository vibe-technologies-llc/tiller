use tiller_protocol::calls::cameras::{
    Bitrate, CameraFormat, CameraSettings, CameraSize, CameraSource, Encoder, EncoderOffer,
    FrameSize, InputFormat, NetworkCamera, Preset, Profile, RateKind, Scheme, ShownAs, Threads,
    VideoRate, VideoSettings,
};

use crate::{
    CameraError, Device, NetworkStream,
    arguments::{name_of_preset, name_of_profile},
    demand::Wanted,
    plan::{Encoding, Input, Pictures, Plan, Rate, Video},
};

const USUAL_SIZE: (u32, u32) = (1280, 720);
const SIZE_FOR_A_WEAK_HOST: (u32, u32) = (854, 480);
const CORES_OF_A_WEAK_HOST: usize = 4;
const MOST_USUAL_THREADS: usize = 2;
const PICTURES_BESIDE_A_VIDEO: u32 = 2;
const PIXELS_PER_BIT: u64 = 10;

const FORMATS_FROM_THE_BEST: [InputFormat; 6] = [
    InputFormat::Mjpeg,
    InputFormat::Nv12,
    InputFormat::Yuyv,
    InputFormat::Uyvy,
    InputFormat::Yuv420,
    InputFormat::H264,
];

#[derive(Clone, Debug, PartialEq)]
pub enum Located {
    Device(Device),
    Network(NetworkCamera, NetworkStream),
    RaspberryPi(u8),
    TestPicture,
}

#[derive(Clone, Copy, Debug)]
pub struct Question<'a> {
    pub settings: &'a CameraSettings,
    pub camera: &'a Located,
    pub wanted: Wanted,
    pub is_printing: bool,
    pub encoders: Option<&'a [EncoderOffer]>,
    pub cores: usize,
}

struct Source {
    input: Input,
    format: Option<InputFormat>,
    size: Option<FrameSize>,
}

pub fn size_of((width, height): (u32, u32)) -> FrameSize {
    FrameSize::new(width, height).expect("the usual sizes are sizes")
}

pub fn answer(question: &Question<'_>) -> Result<Plan, CameraError> {
    let settings = question.settings;
    let frame_rate = if question.is_printing {
        settings.frame_rate
    } else {
        settings.idle_frame_rate.unwrap_or(settings.frame_rate)
    }
    .get();

    let source = source(question, frame_rate)?;
    let video = question
        .wanted
        .video
        .then(|| video(question, &source, frame_rate))
        .transpose()?;

    Ok(Plan {
        pictures: Some(pictures(question, &source, video.as_ref(), frame_rate)),
        input: source.input,
        input_format: source.format,
        input_size: source.size,
        frame_rate,
        video,
    })
}

fn source(question: &Question<'_>, frame_rate: u32) -> Result<Source, CameraError> {
    let settings = question.settings;
    let wanted = settings.size.unwrap_or(size_of(USUAL_SIZE));

    Ok(match question.camera {
        Located::Device(device) => {
            let (format, offered) = mode(&device.formats, settings.format, wanted)?;

            Source {
                input: Input::Device {
                    path: device.path.clone(),
                    format,
                    size: offered.size,
                    frame_rate: rate_offered(&offered.frame_rates, frame_rate),
                },
                format: Some(format),
                size: Some(offered.size),
            }
        }

        Located::Network(camera, stream) => Source {
            input: Input::Network(camera.clone()),
            format: stream.format,
            size: stream.size,
        },

        Located::RaspberryPi(index) => Source {
            input: Input::RaspberryPi {
                index: *index,
                size: wanted,
                frame_rate,
            },
            format: None,
            size: Some(wanted),
        },

        Located::TestPicture => Source {
            input: Input::TestPicture {
                size: wanted,
                frame_rate,
            },
            format: None,
            size: Some(wanted),
        },
    })
}

fn mode(
    formats: &[CameraFormat],
    asked: Option<InputFormat>,
    wanted: FrameSize,
) -> Result<(InputFormat, &CameraSize), CameraError> {
    let offered = |format: InputFormat| {
        formats
            .iter()
            .filter(move |offered| offered.format == format)
            .flat_map(|offered| &offered.sizes)
            .min_by_key(|offered| {
                (
                    offered.size != wanted,
                    offered.size.area() > wanted.area(),
                    offered.size.area().abs_diff(wanted.area()),
                )
            })
            .map(|size| (format, size))
    };

    asked
        .and_then(offered)
        .or_else(|| FORMATS_FROM_THE_BEST.into_iter().find_map(offered))
        .ok_or(CameraError::NoFormat)
}

#[allow(clippy::cast_precision_loss)]
fn rate_offered(offered: &[f32], wanted: u32) -> f32 {
    let wanted = wanted as f32;
    let fast_enough = offered
        .iter()
        .copied()
        .filter(|rate| *rate >= wanted * 0.98)
        .min_by(f32::total_cmp);

    fast_enough
        .or_else(|| offered.iter().copied().max_by(f32::total_cmp))
        .unwrap_or(wanted)
}

fn pictures(
    question: &Question<'_>,
    source: &Source,
    video: Option<&Video>,
    frame_rate: u32,
) -> Pictures {
    let quality = question.settings.picture_quality;

    if source.format == Some(InputFormat::Mjpeg) {
        return Pictures::Untouched;
    }

    match video {
        Some(video) if !question.wanted.pictures => Pictures::Made {
            frame_rate: PICTURES_BESIDE_A_VIDEO.min(frame_rate),
            quality,
            only_keyframes: *video == Video::Untouched,
        },
        _ => Pictures::Made {
            frame_rate,
            quality,
            only_keyframes: false,
        },
    }
}

fn video(question: &Question<'_>, source: &Source, frame_rate: u32) -> Result<Video, CameraError> {
    let settings = &question.settings.video;

    if settings.encoder.is_none() && source.format == Some(InputFormat::H264) {
        return Ok(Video::Untouched);
    }

    let (encoder, device) = encoder(question)?;
    let is_chosen_by_us = settings.encoder.is_none();

    let size = resized(question, source, encoder, is_chosen_by_us);

    let pixels = size.or(source.size).unwrap_or(size_of(USUAL_SIZE)).area();
    let has_quality = offer_of(encoder).rates.contains(&RateKind::Quality);

    let rate = match settings.rate {
        VideoRate::Bitrate(rate) => Rate::Kilobits(rate.get()),
        VideoRate::Quality(quality) if has_quality => Rate::Quality(quality),

        VideoRate::Automatic | VideoRate::Quality(_) => {
            Rate::Kilobits(usual_bitrate(pixels, frame_rate).get())
        }
    };

    Ok(Video::Encoded(Encoding {
        encoder,
        device,
        size,
        frame_rate,
        rate,
        frames_between_keyframes: settings.keyframe_every.get() * frame_rate,
        preset: settings
            .preset
            .or((encoder == Encoder::X264).then_some(Preset::Faster)),
        profile: settings.profile,
        threads: settings
            .threads
            .map_or_else(|| usual_threads(question.cores), Threads::get),
    }))
}

fn resized(
    question: &Question<'_>,
    source: &Source,
    encoder: Encoder,
    is_chosen_by_us: bool,
) -> Option<FrameSize> {
    let comes = source.size?;

    let wanted = match question.camera {
        Located::Network(..) => question
            .settings
            .size
            .map_or(comes, |largest| comes.within(largest)),
        _ => comes,
    };

    let allowed = if is_chosen_by_us && !encoder.is_hardware() {
        wanted.within(size_of(if question.cores <= CORES_OF_A_WEAK_HOST {
            SIZE_FOR_A_WEAK_HOST
        } else {
            USUAL_SIZE
        }))
    } else {
        wanted
    };

    (allowed != comes).then_some(allowed)
}

pub fn usual_threads(cores: usize) -> u32 {
    u32::try_from((cores / 2).clamp(1, MOST_USUAL_THREADS)).unwrap_or(1)
}

fn usual_bitrate(pixels: u32, frame_rate: u32) -> Bitrate {
    let bits = u64::from(pixels) * u64::from(frame_rate) / PIXELS_PER_BIT;

    Bitrate::nearest(u32::try_from(bits / 1000).unwrap_or(u32::MAX))
}

fn encoder(question: &Question<'_>) -> Result<(Encoder, Option<String>), CameraError> {
    let settings = &question.settings.video;

    let Some(tried) = question.encoders else {
        return Ok((
            settings.encoder.unwrap_or(Encoder::X264),
            settings.device.clone(),
        ));
    };

    let Some(asked) = settings.encoder else {
        return automatic(tried).ok_or(CameraError::NoEncoder);
    };

    let refused = |why: Option<&String>| CameraError::EncoderDoesNotWork {
        encoder: asked,
        why: why.cloned().unwrap_or_default(),
    };
    let offer = tried
        .iter()
        .find(|offer| offer.encoder == asked)
        .ok_or_else(|| refused(None))?;

    if !offer.works {
        return Err(refused(offer.why_not.as_ref()));
    }

    match &settings.device {
        Some(wanted) if !offer.devices.is_empty() => {
            let device = offer
                .devices
                .iter()
                .find(|device| device.path == *wanted)
                .ok_or_else(|| refused(Some(&format!("there is no {wanted}"))))?;

            if device.works {
                Ok((asked, Some(device.path.clone())))
            } else {
                Err(refused(device.why_not.as_ref()))
            }
        }

        _ => Ok((asked, first_device_of(offer))),
    }
}

pub fn chosen_among(tried: &[EncoderOffer]) -> Option<Encoder> {
    automatic(tried).map(|(encoder, _)| encoder)
}

pub fn encoders_for_a_film(
    asked: Option<&VideoSettings>,
    tried: &[EncoderOffer],
) -> Vec<(Encoder, Option<String>)> {
    let device_of = |offer: &EncoderOffer| {
        asked
            .and_then(|video| video.device.as_ref())
            .filter(|wanted| {
                offer
                    .devices
                    .iter()
                    .any(|device| device.works && device.path == **wanted)
            })
            .cloned()
            .or_else(|| first_device_of(offer))
    };
    let the_one_asked_for = asked
        .and_then(|video| video.encoder)
        .and_then(|encoder| {
            tried
                .iter()
                .find(|offer| offer.works && offer.encoder == encoder)
        })
        .map(|offer| (offer.encoder, device_of(offer)));
    let in_software = tried
        .iter()
        .find(|offer| offer.works && !offer.encoder.is_hardware())
        .map(|offer| (offer.encoder, None));

    let mut encoders = Vec::new();

    for encoder in the_one_asked_for
        .or_else(|| automatic(tried))
        .into_iter()
        .chain(in_software)
    {
        if !encoders.contains(&encoder) {
            encoders.push(encoder);
        }
    }

    encoders
}

fn automatic(tried: &[EncoderOffer]) -> Option<(Encoder, Option<String>)> {
    tried
        .iter()
        .filter(|offer| offer.works)
        .min_by_key(|offer| {
            Encoder::ALL
                .into_iter()
                .position(|encoder| encoder == offer.encoder)
        })
        .map(|offer| (offer.encoder, first_device_of(offer)))
}

fn first_device_of(offer: &EncoderOffer) -> Option<String> {
    offer
        .devices
        .iter()
        .find(|device| device.works)
        .map(|device| device.path.clone())
}

pub fn offer_of(encoder: Encoder) -> EncoderOffer {
    let has_quality = !matches!(encoder, Encoder::V4l2 | Encoder::OpenH264);
    let rates = if has_quality {
        vec![RateKind::Bitrate, RateKind::Quality]
    } else {
        vec![RateKind::Bitrate]
    };

    EncoderOffer {
        encoder,
        works: false,
        why_not: None,
        devices: Vec::new(),
        rates,
        presets: [
            Preset::Fastest,
            Preset::Faster,
            Preset::Balanced,
            Preset::Better,
            Preset::Best,
        ]
        .into_iter()
        .filter(|preset| name_of_preset(encoder, *preset).is_some())
        .collect(),
        profiles: [Profile::Baseline, Profile::Main, Profile::High]
            .into_iter()
            .filter(|profile| name_of_profile(encoder, *profile).is_some())
            .collect(),
        has_threads: !encoder.is_hardware(),
    }
}

pub fn best_shown_as(settings: &CameraSettings, encoders: Option<&[EncoderOffer]>) -> ShownAs {
    if settings.shown_as != ShownAs::Automatic {
        return settings.shown_as;
    }

    let is_encoded_by_hardware = encoders
        .and_then(automatic)
        .is_some_and(|(encoder, _)| encoder.is_hardware());

    let is_better_as_video = match (&settings.source, settings.format) {
        (CameraSource::Network(camera), _) => {
            matches!(camera.address.scheme(), Scheme::Rtsp | Scheme::Rtsps)
        }

        (CameraSource::Device(_), Some(InputFormat::H264)) => true,
        (CameraSource::Device(_), None | Some(InputFormat::Mjpeg)) => false,
        _ => is_encoded_by_hardware,
    };

    if is_better_as_video {
        ShownAs::Video
    } else {
        ShownAs::Pictures
    }
}

#[cfg(test)]
mod tests;
