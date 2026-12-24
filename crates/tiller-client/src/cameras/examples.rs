use std::time::Duration;

use tiller_protocol::calls::{
    cameras::{Encoder, FrameRate},
    webcams::Rotation,
};

use super::{
    CameraChange, CameraFeed, CameraKnob, CameraOption, CameraPlace, CameraSetting, CameraTurn,
    ShownCamera,
    setup::{number, slider},
};
use crate::Tone;

impl ShownCamera {
    pub fn examples() -> Vec<Self> {
        let unseen = |words: &str, link: Option<&str>| CameraFeed::Unseen {
            words: words.to_owned(),
            link: link.map(str::to_owned),
        };
        let camera = |name: &str, feed, state: &str, tone| Self {
            uid: name.to_owned(),
            name: name.to_owned(),
            is_ours: true,
            is_on: true,
            feed,
            shape: (16, 9),
            turn: CameraTurn::default(),
            state: state.to_owned(),
            tone,
            trouble: None,
            is_without_video: false,
            snapshot: None,
        };
        let nowhere = || CameraPlace::AtTheServer("/nowhere".to_owned());

        vec![
            Self {
                snapshot: Some(nowhere()),
                ..camera(
                    "Nozzle",
                    CameraFeed::Pictures {
                        stream: nowhere(),
                        still: None,
                    },
                    "Live, 1280 × 720, 15 a second",
                    Tone::Good,
                )
            },
            Self {
                trouble: Some("The camera is not plugged in.".to_owned()),
                turn: CameraTurn {
                    rotation: Rotation::Clockwise,
                    ..CameraTurn::default()
                },
                ..camera(
                    "A camera with a rather long name beside the spools",
                    CameraFeed::Stills {
                        still: nowhere(),
                        every: Duration::from_secs(1),
                    },
                    "Trying again",
                    Tone::Warning,
                )
            },
            Self {
                is_on: false,
                ..camera(
                    "Chamber",
                    unseen("It is switched off.", None),
                    "Switched off",
                    Tone::Quiet,
                )
            },
            Self {
                is_ours: false,
                ..camera(
                    "Door",
                    unseen(
                        "It speaks WebRTC only, which is not shown here yet.",
                        Some("http://camera.lan:8889/door"),
                    ),
                    "Not shown here",
                    Tone::Quiet,
                )
            },
        ]
    }
}

impl CameraSetting {
    pub fn examples() -> Vec<Self> {
        let setting = |key: &str, label: &str, knob| Self {
            key: key.to_owned(),
            label: label.to_owned(),
            help: None,
            knob,
            refused: None,
        };
        let option = |label: &str, is_chosen| {
            CameraOption::new(label, is_chosen, CameraChange::Encoder(None))
        };

        vec![
            setting("name", "Name", CameraKnob::Text("Nozzle".to_owned())),
            Self {
                help: Some("The camera makes up to 30 a second at this size.".to_owned()),
                ..setting(
                    "frame_rate",
                    "Pictures",
                    number(15, FrameRate::RANGE, 5.0, "a second"),
                )
            },
            setting(
                "mirror_across",
                "Swap left and right",
                CameraKnob::Switch(true),
            ),
            Self {
                refused: Some("The camera sets this by itself at the moment".to_owned()),
                ..setting(
                    "control focus",
                    "Focus, Absolute",
                    slider(40, FrameRate::RANGE, ""),
                )
            },
            setting(
                "rate",
                "Quality of the video",
                CameraKnob::Choice(vec![option("Automatic", true), option("By size", false)]),
            ),
            setting(
                "size",
                "Size of the picture",
                CameraKnob::Menu(vec![option("Automatic", false), option("1280 × 720", true)]),
            ),
            setting(
                "encoder",
                "Encoder",
                CameraKnob::List(vec![
                    CameraOption {
                        note: Some("VAAPI (AMD, Intel) here".to_owned()),
                        ..option("Automatic", true)
                    },
                    CameraOption {
                        note: Some("On the processor".to_owned()),
                        ..CameraOption::new(
                            "x264",
                            false,
                            CameraChange::Encoder(Some(Encoder::X264)),
                        )
                    },
                    CameraOption {
                        refused: Some("This ffmpeg was built without it.".to_owned()),
                        ..option("NVENC (NVIDIA)", false)
                    },
                ]),
            ),
        ]
    }
}
