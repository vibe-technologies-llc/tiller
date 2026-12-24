use tiller_protocol::calls::cameras::{CameraName, DeviceName, EncoderDevice, FrameRate};

use super::*;
use crate::arguments::to_stream;

const VIDEO: Wanted = Wanted {
    pictures: false,
    snapshots: false,
    video: true,
};
const PICTURES: Wanted = Wanted {
    pictures: true,
    snapshots: false,
    video: false,
};
const FIRST: &str = "-hide_banner -nostdin -nostats -loglevel error -filter_threads 1";
const READ: &str = "-fflags nobuffer -threads 2";
const TAGGED: &str = "setparams=range=tv:color_primaries=bt709:color_trc=bt709:colorspace=bt709";
const TO_FIVE: &str = "-an -flush_packets 1 -f mp4 -movflags \
                       +frag_every_frame+delay_moov+default_base_moof+skip_trailer pipe:5";

fn settings(source: CameraSource) -> CameraSettings {
    CameraSettings::new(CameraName::nearest("Bed"), source)
}

fn a_device() -> CameraSource {
    let name: DeviceName = "/dev/v4l/by-id/bed".to_owned().try_into().unwrap();

    CameraSource::Device(name)
}

fn network(address: &str) -> CameraSource {
    serde_json::from_value(serde_json::json!({"network": {"address": address}})).unwrap()
}

fn offered(format: InputFormat, sizes: &[(u32, u32)]) -> CameraFormat {
    CameraFormat {
        format,
        description: String::new(),
        sizes: sizes
            .iter()
            .map(|size| CameraSize {
                size: size_of(*size),
                frame_rates: vec![30.0, 15.0, 5.0],
            })
            .collect(),
    }
}

fn plugged_in(formats: Vec<CameraFormat>) -> Located {
    Located::Device(Device {
        path: "/dev/video7".into(),
        formats,
    })
}

fn working(encoder: Encoder) -> EncoderOffer {
    EncoderOffer {
        works: true,
        ..offer_of(encoder)
    }
}

fn question<'a>(
    settings: &'a CameraSettings,
    camera: &'a Located,
    wanted: Wanted,
    encoders: &'a [EncoderOffer],
) -> Question<'a> {
    Question {
        settings,
        camera,
        wanted,
        is_printing: false,
        encoders: Some(encoders),
        cores: 4,
    }
}

fn told(question: &Question<'_>) -> String {
    let plan = answer(question).unwrap();

    to_stream(&plan, Some("pipe:4"), Some("pipe:5"))
        .into_iter()
        .map(|argument| argument.into_string().unwrap())
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn the_pictures_of_a_usb_camera_are_passed_on_untouched() {
    let settings = settings(a_device());
    let camera = plugged_in(vec![
        offered(InputFormat::Yuyv, &[(1280, 720)]),
        offered(InputFormat::Mjpeg, &[(1920, 1080), (1280, 720), (640, 480)]),
    ]);

    assert_eq!(
        told(&question(&settings, &camera, PICTURES, &[])),
        format!(
            "{FIRST} {READ} -f v4l2 -input_format mjpeg -video_size 1280x720 -framerate 15 \
             -i /dev/video7 -map 0:v:0 -c:v copy -flush_packets 1 -f mpjpeg pipe:4"
        )
    );
}

#[test]
fn a_camera_is_opened_as_asked_or_as_near_as_it_can() {
    let mut settings = settings(a_device());
    let camera = plugged_in(vec![
        offered(InputFormat::Yuyv, &[(640, 480), (320, 240)]),
        offered(InputFormat::Mjpeg, &[(1920, 1080), (640, 480)]),
    ]);
    let opened = |settings: &CameraSettings| {
        let plan = answer(&question(settings, &camera, PICTURES, &[])).unwrap();

        match plan.input {
            Input::Device {
                format,
                size,
                frame_rate,
                ..
            } => (format, size, frame_rate),
            other => panic!("{other:?}"),
        }
    };

    assert_eq!(
        opened(&settings),
        (InputFormat::Mjpeg, size_of((640, 480)), 15.0)
    );

    settings.format = Some(InputFormat::Yuyv);
    settings.size = Some(size_of((320, 240)));
    settings.frame_rate = FrameRate::nearest(20);

    assert_eq!(
        opened(&settings),
        (InputFormat::Yuyv, size_of((320, 240)), 30.0)
    );
    assert!(matches!(
        answer(&question(&settings, &plugged_in(Vec::new()), PICTURES, &[])),
        Err(CameraError::NoFormat)
    ));
}

#[test]
fn each_encoder_is_told_the_same_in_its_own_words() {
    let mut settings = settings(CameraSource::TestPicture);

    let mut encoded_by = |encoder: Encoder, device: Option<&str>, rate: VideoRate| {
        settings.video.encoder = Some(encoder);
        settings.video.rate = rate;

        let devices = device.map(|path| EncoderDevice {
            path: path.to_owned(),
            name: "AMD".to_owned(),
            works: true,
            why_not: None,
        });
        let offers = [EncoderOffer {
            devices: devices.into_iter().collect(),
            ..working(encoder)
        }];
        let told = told(&question(&settings, &Located::TestPicture, VIDEO, &offers));

        told.split_once("pipe:4 -map 0:v:0 ")
            .map(|(_, video)| video.to_owned())
            .unwrap()
    };

    let kilobits = VideoRate::Bitrate(Bitrate::nearest(3000));
    let quality = VideoRate::Quality(tiller_protocol::calls::cameras::VideoQuality::nearest(60));
    let limited = "-b:v 3000k -maxrate 3000k -bufsize 3000k";

    assert_eq!(
        encoded_by(Encoder::Vaapi, Some("/dev/dri/renderD128"), kilobits),
        format!(
            "-vf scale=out_color_matrix=bt709:out_range=tv,{TAGGED},format=nv12,hwupload -c:v h264_vaapi -g 30 -bf 0 \
             -async_depth 1 {limited} {TO_FIVE}"
        )
    );
    assert_eq!(
        encoded_by(Encoder::QuickSync, None, quality),
        format!(
            "-vf scale=out_color_matrix=bt709:out_range=tv,{TAGGED},format=nv12 -c:v h264_qsv -g 30 -bf 0 -async_depth 1 \
             -look_ahead 0 -global_quality 25 {TO_FIVE}"
        )
    );
    assert_eq!(
        encoded_by(Encoder::Nvenc, None, quality),
        format!(
            "-vf scale=out_color_matrix=bt709:out_range=tv,{TAGGED},format=nv12 -c:v h264_nvenc -g 30 -bf 0 -tune ull \
             -zerolatency 1 -rc vbr -cq 25 -b:v 0 {TO_FIVE}"
        )
    );
    assert_eq!(
        encoded_by(Encoder::V4l2, None, kilobits),
        format!(
            "-vf scale=out_color_matrix=bt709:out_range=tv,{TAGGED},format=yuv420p -c:v h264_v4l2m2m -g 30 -b:v 3000k {TO_FIVE}"
        )
    );
    assert_eq!(
        encoded_by(Encoder::X264, None, quality),
        format!(
            "-vf scale=out_color_matrix=bt709:out_range=tv,{TAGGED},format=yuv420p -c:v libx264 -g 30 -tune zerolatency -crf 25 \
             -preset superfast -threads:v 2 {TO_FIVE}"
        )
    );
    assert_eq!(
        encoded_by(Encoder::OpenH264, None, quality),
        format!(
            "-vf scale=out_color_matrix=bt709:out_range=tv,{TAGGED},format=yuv420p -c:v libopenh264 -g 30 -b:v 1382k \
             -maxrate 1382k -bufsize 1382k -threads:v 2 {TO_FIVE}"
        )
    );
}

#[test]
fn a_network_camera_that_sends_h264_is_passed_on_with_its_password_and_few_pictures() {
    let settings = settings(network("rtsp://me:secret@10.0.0.9/live"));
    let CameraSource::Network(camera) = &settings.source else {
        unreachable!()
    };
    let located = Located::Network(
        camera.clone(),
        NetworkStream {
            format: Some(InputFormat::H264),
            size: Some(size_of((1920, 1080))),
            frame_rate: Some(25.0),
        },
    );

    let told = told(&question(&settings, &located, VIDEO, &[]));

    assert_eq!(
        told,
        format!(
            "{FIRST} {READ} -skip_frame nokey -protocol_whitelist rtsp,rtp,udp,tcp \
             -rtsp_transport tcp -i rtsp://me:secret@10.0.0.9/live -map 0:v:0 \
             -vf scale=out_range=pc,format=yuvj420p -c:v mjpeg -q:v 7 -threads:v 1 \
             -flush_packets 1 -f mpjpeg pipe:4 -map 0:v:0 -c:v copy {TO_FIVE}"
        )
    );
}

#[test]
fn hardware_goes_before_software_and_software_stays_small_on_a_weak_host() {
    let settings = settings(a_device());
    let camera = plugged_in(vec![offered(InputFormat::Yuyv, &[(1280, 720)])]);

    let encoded =
        |encoders: &[EncoderOffer]| match answer(&question(&settings, &camera, VIDEO, encoders))
            .unwrap()
            .video
        {
            Some(Video::Encoded(encoding)) => (encoding.encoder, encoding.size),
            other => panic!("{other:?}"),
        };

    assert_eq!(
        encoded(&[working(Encoder::X264), working(Encoder::V4l2)]),
        (Encoder::V4l2, None)
    );
    assert_eq!(
        encoded(&[working(Encoder::X264), offer_of(Encoder::V4l2)]),
        (Encoder::X264, FrameSize::new(852, 480).ok())
    );
    assert!(matches!(
        answer(&question(
            &settings,
            &camera,
            VIDEO,
            &[offer_of(Encoder::X264)]
        )),
        Err(CameraError::NoEncoder)
    ));
}

#[test]
fn a_print_and_no_print_have_a_frame_rate_each() {
    let mut settings = settings(CameraSource::TestPicture);

    settings.idle_frame_rate = Some(FrameRate::nearest(5));

    let resting = question(&settings, &Located::TestPicture, PICTURES, &[]);
    let printing = Question {
        is_printing: true,
        ..resting
    };

    assert_eq!(answer(&resting).unwrap().frame_rate, 5);
    assert_eq!(answer(&printing).unwrap().frame_rate, 15);
}

#[test]
fn a_pis_own_camera_comes_from_its_own_program() {
    let settings = settings(CameraSource::RaspberryPi(1));
    let camera = Located::RaspberryPi(1);

    let question = question(&settings, &camera, PICTURES, &[]);

    let plan = answer(&question).unwrap();
    let rpicam = crate::raspberry_pi::arguments(&plan.input)
        .unwrap()
        .into_iter()
        .map(|argument| argument.into_string().unwrap())
        .collect::<Vec<_>>()
        .join(" ");

    assert!(
        rpicam.starts_with("--camera 1 --width 1280 --height 720 --framerate 15 --codec yuv420"),
        "{rpicam}"
    );
    assert!(told(&question).contains(
        "-f rawvideo -pixel_format yuv420p -video_size 1280x720 -framerate 15 \
             -use_wallclock_as_timestamps 1 -i pipe:0"
    ));
}
