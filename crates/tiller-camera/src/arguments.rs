use std::{ffi::OsString, fmt::Display, path::Path};

use tiller_protocol::calls::{
    cameras::{
        Encoder, FrameSize, InputFormat, NetworkCamera, PictureQuality, Preset, Profile, Scheme,
        VideoQuality,
    },
    webcams::Rotation,
};

use crate::{
    Film, Turned,
    plan::{Encoding, Input, Pictures, Plan, Rate, Video},
};

const FRAMES_OF_A_TRIAL: u32 = 10;
const SAME_RATE_WITHIN: f32 = 1.05;
const DECODING_THREADS: u32 = 2;

const COLOURS_OF_A_BROWSER: &str = "out_color_matrix=bt709:out_range=tv";
const FRAMES_SAY_THEIR_COLOURS: &str =
    "setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709";

const ALWAYS: [&str; 6] = [
    "-hide_banner",
    "-nostdin",
    "-nostats",
    "-loglevel",
    "error",
    "-filter_threads",
];
const NAMED_COLOURS_OF_A_BROWSER: [&str; 8] = [
    "-colorspace",
    "bt709",
    "-color_primaries",
    "bt709",
    "-color_trc",
    "bt709",
    "-color_range",
    "tv",
];
const SECONDS_BETWEEN_KEYFRAMES_OF_A_FILM: u32 = 2;
const PIXELS_PER_KILOBIT: u64 = 8_000;
const USUAL_COARSENESS: u64 = 23;
const FINEST_AT_A_BITRATE: u64 = 10;
const LEAST_KILOBITS: u64 = 200;
const MOST_KILOBITS: u64 = 25_000;
const PLAYS_WHILE_IT_ARRIVES: &str = "+frag_every_frame+delay_moov+default_base_moof+skip_trailer";

#[derive(Default)]
struct Arguments(Vec<OsString>);

impl Arguments {
    fn add<T: Into<OsString>>(&mut self, arguments: impl IntoIterator<Item = T>) -> &mut Self {
        self.0.extend(arguments.into_iter().map(Into::into));
        self
    }

    fn set(&mut self, name: &str, value: impl Display) -> &mut Self {
        self.add([name.to_owned(), value.to_string()])
    }
}

pub fn to_stream(plan: &Plan, pictures: Option<&str>, video: Option<&str>) -> Vec<OsString> {
    let mut arguments = Arguments::default();

    arguments.add(ALWAYS).add(["1"]);

    if let Some(Video::Encoded(encoding)) = &plan.video {
        open_the_device_of(encoding, &mut arguments);
    }

    read(plan, &mut arguments);

    if let Some((how, outlet)) = plan.pictures.zip(pictures) {
        write_pictures(plan, how, outlet, &mut arguments);
    }

    if let Some((how, outlet)) = plan.video.as_ref().zip(video) {
        write_video(plan, how, &mut arguments);
        arguments.add([outlet]);
    }

    arguments.0
}

pub fn to_try(encoding: &Encoding, size: FrameSize) -> Vec<OsString> {
    let plan = Plan {
        input: Input::TestPicture {
            size,
            frame_rate: encoding.frame_rate,
        },
        input_format: None,
        input_size: Some(size),
        frame_rate: encoding.frame_rate,
        pictures: None,
        video: None,
    };
    let mut arguments = Arguments::default();

    arguments.add(ALWAYS).add(["1"]);
    open_the_device_of(encoding, &mut arguments);
    arguments.add([
        "-f",
        "lavfi",
        "-i",
        &test_picture(size, encoding.frame_rate),
    ]);
    arguments.set("-frames:v", FRAMES_OF_A_TRIAL);
    write_video(&plan, &Video::Encoded(encoding.clone()), &mut arguments);
    arguments.add(["pipe:1"]);
    arguments.0
}

pub fn to_film(film: &Film, into: &Path) -> Vec<OsString> {
    let mut arguments = Arguments::default();
    let size = film.size;

    let filters = turned_by(film.turned)
        .into_iter()
        .map(str::to_owned)
        .chain([
            format!(
                "scale=w={}:h={}:force_original_aspect_ratio=decrease:{COLOURS_OF_A_BROWSER}",
                size.width(),
                size.height()
            ),
            format!("pad=w={}:h={}:x=-1:y=-1", size.width(), size.height()),
            "setsar=1".to_owned(),
            FRAMES_SAY_THEIR_COLOURS.to_owned(),
            handed_over_to(film.encoder).to_owned(),
        ])
        .collect::<Vec<_>>();

    arguments.add(ALWAYS).add(["1"]);
    open_the_device(film.encoder, film.device.as_ref(), &mut arguments);
    read_pictures_out_of_a_pipe(&mut arguments);
    arguments.set("-framerate", film.frame_rate);
    arguments.add(["-i", "pipe:0", "-an", "-vf", &filters.join(",")]);
    arguments.add(["-c:v", name_in_ffmpeg(film.encoder)]);
    arguments.set("-g", film.frame_rate * SECONDS_BETWEEN_KEYFRAMES_OF_A_FILM);
    arguments.add(NAMED_COLOURS_OF_A_BROWSER);
    keep_to_the_coarseness(film, &mut arguments);

    if !film.encoder.is_hardware() {
        arguments.set("-threads:v", film.threads);
    }

    arguments.add(["-movflags", "+faststart", "-f", "mp4", "-y"]);
    arguments.add([into]);
    arguments.0
}

pub fn to_turn(turned: Turned) -> Vec<OsString> {
    let mut arguments = Arguments::default();
    let filters = turned_by(turned).join(",");

    arguments.add(ALWAYS).add(["1"]);
    read_pictures_out_of_a_pipe(&mut arguments);
    arguments.add(["-i", "pipe:0", "-an"]);

    if !filters.is_empty() {
        arguments.add(["-vf", &filters]);
    }

    arguments.add(["-frames:v", "1", "-c:v", "mjpeg", "-q:v", "3"]);
    arguments.add(["-f", "image2pipe", "pipe:1"]);
    arguments.0
}

fn read_pictures_out_of_a_pipe(arguments: &mut Arguments) {
    arguments.set("-threads", DECODING_THREADS);
    arguments.add(["-protocol_whitelist", "pipe"]);
    arguments.add(["-f", "image2pipe", "-c:v", "mjpeg"]);
}

fn turned_by(turned: Turned) -> Vec<&'static str> {
    let rotated: &[&str] = match turned.rotation {
        Rotation::Upright => &[],
        Rotation::Clockwise => &["transpose=clock"],
        Rotation::UpsideDown => &["hflip", "vflip"],
        Rotation::CounterClockwise => &["transpose=cclock"],
    };

    rotated
        .iter()
        .copied()
        .chain(turned.flip_horizontal.then_some("hflip"))
        .chain(turned.flip_vertical.then_some("vflip"))
        .collect()
}

fn keep_to_the_coarseness(film: &Film, arguments: &mut Arguments) {
    let coarseness = film.coarseness.to_string();

    match film.encoder {
        Encoder::X264 => arguments.add(["-preset", "veryfast", "-crf", &coarseness]),
        Encoder::Vaapi => arguments.add(["-rc_mode", "CQP", "-qp", &coarseness]),
        Encoder::QuickSync => arguments.add(["-global_quality", &coarseness]),
        Encoder::Nvenc => arguments.add(["-rc", "vbr", "-cq", &coarseness, "-b:v", "0"]),

        Encoder::V4l2 | Encoder::OpenH264 => {
            arguments.add(["-b:v", &format!("{}k", kilobits_like(film))])
        }
    };
}

fn kilobits_like(film: &Film) -> u64 {
    let usual = u64::from(film.size.area()) * u64::from(film.frame_rate) / PIXELS_PER_KILOBIT;
    let coarser = u64::from(film.coarseness).max(FINEST_AT_A_BITRATE);

    (usual * USUAL_COARSENESS / coarser).clamp(LEAST_KILOBITS, MOST_KILOBITS)
}

pub fn to_look_at(camera: &NetworkCamera) -> Vec<OsString> {
    let mut arguments = Arguments::default();

    arguments.add(["-hide_banner", "-loglevel", "error"]);
    reach(camera, &mut arguments);
    arguments.add([
        "-select_streams",
        "v:0",
        "-show_entries",
        "stream=codec_name,width,height,avg_frame_rate",
        "-of",
        "json",
        "-i",
        &camera.with_credentials(),
    ]);
    arguments.0
}

fn test_picture(size: FrameSize, frame_rate: u32) -> String {
    format!(
        "testsrc2=size={}x{}:rate={frame_rate}",
        size.width(),
        size.height()
    )
}

fn reach(camera: &NetworkCamera, arguments: &mut Arguments) {
    let protocols = match camera.address.scheme() {
        Scheme::Http => "http,tcp",
        Scheme::Https => "https,tls,tcp",
        Scheme::Rtsp => "rtsp,rtp,udp,tcp",
        Scheme::Rtsps => "rtsps,tls,rtp,udp,tcp",
    };

    arguments.add(["-protocol_whitelist", protocols]);

    if matches!(camera.address.scheme(), Scheme::Rtsp | Scheme::Rtsps) {
        arguments.add(["-rtsp_transport", "tcp"]);
    }
}

fn read(plan: &Plan, arguments: &mut Arguments) {
    arguments.add(["-fflags", "nobuffer"]);
    arguments.set("-threads", DECODING_THREADS);

    let has_only_keyframes_decoded = matches!(
        plan.pictures,
        Some(Pictures::Made {
            only_keyframes: true,
            ..
        })
    );

    if has_only_keyframes_decoded {
        arguments.add(["-skip_frame", "nokey"]);
    }

    match &plan.input {
        Input::Device {
            path,
            format,
            size,
            frame_rate,
        } => {
            arguments.add([
                "-f",
                "v4l2",
                "-input_format",
                name_of(*format),
                "-video_size",
                &format!("{}x{}", size.width(), size.height()),
                "-framerate",
                &frame_rate.to_string(),
                "-i",
            ]);
            arguments.add([path]);
        }

        Input::Network(camera) => {
            reach(camera, arguments);

            if plan.input_format == Some(InputFormat::Mjpeg) {
                arguments.add(["-use_wallclock_as_timestamps", "1"]);
            }

            arguments.add(["-i", &camera.with_credentials()]);
        }

        Input::RaspberryPi {
            size, frame_rate, ..
        } => {
            arguments.add([
                "-f",
                "rawvideo",
                "-pixel_format",
                "yuv420p",
                "-video_size",
                &format!("{}x{}", size.width(), size.height()),
                "-framerate",
                &frame_rate.to_string(),
                "-use_wallclock_as_timestamps",
                "1",
                "-i",
                "pipe:0",
            ]);
        }

        Input::TestPicture { size, frame_rate } => {
            arguments.add([
                "-re",
                "-f",
                "lavfi",
                "-i",
                &test_picture(*size, *frame_rate),
            ]);
        }
    }
}

fn name_of(format: InputFormat) -> &'static str {
    match format {
        InputFormat::Mjpeg => "mjpeg",
        InputFormat::H264 => "h264",
        InputFormat::Nv12 => "nv12",
        InputFormat::Yuyv => "yuyv422",
        InputFormat::Uyvy => "uyvy422",
        InputFormat::Yuv420 => "yuv420p",
    }
}

fn thinned_to(plan: &Plan, frame_rate: u32) -> Option<String> {
    #[allow(clippy::cast_precision_loss)]
    let wanted = frame_rate as f32;

    let comes_at_that_rate = match &plan.input {
        Input::Device { frame_rate, .. } => *frame_rate <= wanted * SAME_RATE_WITHIN,

        Input::RaspberryPi { frame_rate: at, .. } | Input::TestPicture { frame_rate: at, .. } => {
            *at <= frame_rate
        }

        Input::Network(_) => false,
    };

    (!comes_at_that_rate).then(|| format!("fps={frame_rate}"))
}

fn write_pictures(plan: &Plan, how: Pictures, outlet: &str, arguments: &mut Arguments) {
    arguments.add(["-map", "0:v:0"]);

    match how {
        Pictures::Untouched => {
            arguments.add(["-c:v", "copy"]);
        }

        Pictures::Made {
            frame_rate,
            quality,
            only_keyframes,
        } => {
            let filters = thinned_to(plan, frame_rate)
                .filter(|_| !only_keyframes)
                .into_iter()
                .chain([
                    "scale=out_range=pc".to_owned(),
                    "format=yuvj420p".to_owned(),
                ])
                .collect::<Vec<_>>();

            arguments.add(["-vf", &filters.join(","), "-c:v", "mjpeg"]);
            arguments.set("-q:v", coarseness_of(quality));
            arguments.add(["-threads:v", "1"]);
        }
    }

    arguments.add(["-flush_packets", "1", "-f", "mpjpeg", outlet]);
}

fn coarseness_of(quality: PictureQuality) -> u32 {
    2 + (100 - quality.get()) * 29 / 99
}

fn write_video(plan: &Plan, how: &Video, arguments: &mut Arguments) {
    arguments.add(["-map", "0:v:0"]);

    match how {
        Video::Untouched => {
            arguments.add(["-c:v", "copy"]);
        }

        Video::Encoded(encoding) => encode(plan, encoding, arguments),
    }

    arguments.add([
        "-an",
        "-flush_packets",
        "1",
        "-f",
        "mp4",
        "-movflags",
        PLAYS_WHILE_IT_ARRIVES,
    ]);
}

fn open_the_device_of(encoding: &Encoding, arguments: &mut Arguments) {
    open_the_device(encoding.encoder, encoding.device.as_ref(), arguments);
}

fn open_the_device(encoder: Encoder, device: Option<&String>, arguments: &mut Arguments) {
    if let (Encoder::Vaapi, Some(device)) = (encoder, device) {
        arguments.add(["-vaapi_device", device]);
    }
}

fn encode(plan: &Plan, encoding: &Encoding, arguments: &mut Arguments) {
    let resized = match encoding.size {
        Some(size) => format!(
            "scale=w={}:h={}:{COLOURS_OF_A_BROWSER}",
            size.width(),
            size.height()
        ),
        None => format!("scale={COLOURS_OF_A_BROWSER}"),
    };

    let filters = thinned_to(plan, encoding.frame_rate)
        .into_iter()
        .chain([
            resized,
            FRAMES_SAY_THEIR_COLOURS.to_owned(),
            handed_over_to(encoding.encoder).to_owned(),
        ])
        .collect::<Vec<_>>();

    arguments.add(["-vf", &filters.join(",")]);
    arguments.add(["-c:v", name_in_ffmpeg(encoding.encoder)]);
    arguments.set("-g", encoding.frames_between_keyframes);
    keep_the_delay_short(encoding.encoder, arguments);
    limit_the_rate(encoding, arguments);

    if let Some(preset) = encoding
        .preset
        .and_then(|preset| name_of_preset(encoding.encoder, preset))
    {
        arguments.add(["-preset", preset]);
    }

    if let Some(profile) = encoding
        .profile
        .and_then(|profile| name_of_profile(encoding.encoder, profile))
    {
        arguments.add(["-profile:v", profile]);
    }

    if !encoding.encoder.is_hardware() {
        arguments.set("-threads:v", encoding.threads);
    }
}

fn handed_over_to(encoder: Encoder) -> &'static str {
    match encoder {
        Encoder::Vaapi => "format=nv12,hwupload",
        Encoder::QuickSync | Encoder::Nvenc => "format=nv12",
        Encoder::V4l2 | Encoder::X264 | Encoder::OpenH264 => "format=yuv420p",
    }
}

pub fn name_in_ffmpeg(encoder: Encoder) -> &'static str {
    match encoder {
        Encoder::Vaapi => "h264_vaapi",
        Encoder::QuickSync => "h264_qsv",
        Encoder::Nvenc => "h264_nvenc",
        Encoder::V4l2 => "h264_v4l2m2m",
        Encoder::X264 => "libx264",
        Encoder::OpenH264 => "libopenh264",
    }
}

fn keep_the_delay_short(encoder: Encoder, arguments: &mut Arguments) {
    match encoder {
        Encoder::Vaapi => arguments.add(["-bf", "0", "-async_depth", "1"]),
        Encoder::QuickSync => arguments.add(["-bf", "0", "-async_depth", "1", "-look_ahead", "0"]),
        Encoder::Nvenc => arguments.add(["-bf", "0", "-tune", "ull", "-zerolatency", "1"]),
        Encoder::X264 => arguments.add(["-tune", "zerolatency"]),
        Encoder::V4l2 | Encoder::OpenH264 => arguments,
    };
}

fn limit_the_rate(encoding: &Encoding, arguments: &mut Arguments) {
    match encoding.rate {
        Rate::Kilobits(rate) => {
            let written = format!("{rate}k");

            arguments.add(["-b:v", &written]);

            if !matches!(encoding.encoder, Encoder::V4l2) {
                arguments.add(["-maxrate", &written, "-bufsize", &written]);
            }
        }

        Rate::Quality(quality) => {
            let coarseness = quantiser_of(quality).to_string();

            match encoding.encoder {
                Encoder::Vaapi => {
                    arguments.add(["-rc_mode", "CQP", "-qp", &coarseness]);
                }

                Encoder::QuickSync => {
                    arguments.add(["-global_quality", &coarseness]);
                }

                Encoder::Nvenc => {
                    arguments.add(["-rc", "vbr", "-cq", &coarseness, "-b:v", "0"]);
                }

                Encoder::X264 => {
                    arguments.add(["-crf", &coarseness]);
                }

                Encoder::V4l2 | Encoder::OpenH264 => {}
            }
        }
    }
}

fn quantiser_of(quality: VideoQuality) -> u32 {
    40 - quality.get() * 25 / 100
}

pub fn name_of_preset(encoder: Encoder, preset: Preset) -> Option<&'static str> {
    let names = match encoder {
        Encoder::X264 => ["ultrafast", "superfast", "veryfast", "faster", "medium"],
        Encoder::QuickSync => ["veryfast", "faster", "fast", "medium", "slow"],
        Encoder::Nvenc => ["p1", "p2", "p4", "p5", "p7"],
        Encoder::Vaapi | Encoder::V4l2 | Encoder::OpenH264 => return None,
    };

    Some(match preset {
        Preset::Fastest => names[0],
        Preset::Faster => names[1],
        Preset::Balanced => names[2],
        Preset::Better => names[3],
        Preset::Best => names[4],
    })
}

pub fn name_of_profile(encoder: Encoder, profile: Profile) -> Option<&'static str> {
    let baseline = match encoder {
        Encoder::Vaapi | Encoder::OpenH264 => "constrained_baseline",
        Encoder::QuickSync | Encoder::Nvenc | Encoder::X264 => "baseline",
        Encoder::V4l2 => return None,
    };

    Some(match profile {
        Profile::Baseline => baseline,
        Profile::Main => "main",
        Profile::High => "high",
    })
}
