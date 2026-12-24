use tiller_protocol::calls::{
    cameras::{
        Bitrate, Camera, CameraName, CameraOptions, CameraSettings, CameraSource, ControlKind,
        DeviceControl, Encoder, EncoderOffer, FrameRate, FrameSize, InputFormat, KeyframeDistance,
        PictureQuality, Preset, Profile, Range, RateKind, RunningCamera, ShownAs, Threads,
        VideoQuality, VideoRate,
    },
    webcams::Rotation,
};

use super::{
    CameraChange, CameraDeed, CamerasBlank, network_form::name_problem, shown::size_in_words,
    store::Options,
};
use crate::{Action, Scale, Session, format, readable::readable};

const A_SECOND: &str = "a second";
const AUTOMATIC: &str = "Automatic";
const SET_BY_ITSELF: &str = "The camera sets this by itself at the moment";
const LONGEST_NAME: usize = 64;
const USUAL_SIZES: [(u32, u32); 5] = [
    (640, 480),
    (854, 480),
    (1280, 720),
    (1920, 1080),
    (3840, 2160),
];

const ROTATIONS: [(&str, Rotation); 4] = [
    ("Upright", Rotation::Upright),
    ("90°", Rotation::Clockwise),
    ("180°", Rotation::UpsideDown),
    ("270°", Rotation::CounterClockwise),
];

const WAYS: [(&str, ShownAs); 3] = [
    (AUTOMATIC, ShownAs::Automatic),
    ("Pictures", ShownAs::Pictures),
    ("Video", ShownAs::Video),
];

const PRESETS: [(&str, Preset); 5] = [
    ("Least work", Preset::Fastest),
    ("Little work", Preset::Faster),
    ("Balanced", Preset::Balanced),
    ("More care", Preset::Better),
    ("Most care", Preset::Best),
];

const PROFILES: [(&str, Profile); 3] = [
    ("Baseline, for very old devices", Profile::Baseline),
    ("Main", Profile::Main),
    ("High", Profile::High),
];

#[derive(Clone, Debug, PartialEq)]
pub struct CameraSetup {
    pub title: String,
    pub is_changed: bool,
    pub news: String,
    pub first: Vec<CameraSetting>,
    pub folds: Vec<CameraFold>,
    pub switch: Action,
    pub remove: Action,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CameraFold {
    pub title: &'static str,
    pub words: Vec<String>,
    pub settings: Vec<CameraSetting>,
    pub deed: Option<(&'static str, Action)>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CameraSetting {
    pub key: String,
    pub label: String,
    pub help: Option<String>,
    pub knob: CameraKnob,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CameraKnob {
    Text(String),
    Switch(bool),
    Number {
        value: f64,
        scale: Scale,
        unit: &'static str,
    },
    Slider {
        value: f64,
        scale: Scale,
        unit: &'static str,
    },
    Choice(Vec<CameraOption>),
    Menu(Vec<CameraOption>),
    List(Vec<CameraOption>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct CameraOption {
    pub label: String,
    pub note: Option<String>,
    pub refused: Option<String>,
    pub is_chosen: bool,
    pub(super) change: CameraChange,
}

struct Settings<'a> {
    now: &'a CameraSettings,
    options: Option<&'a CameraOptions>,
    running: Option<&'a RunningCamera>,
    best_shown_as: ShownAs,
}

impl CameraSetup {
    pub const PICTURE: &str = "What it sees";
    pub const SETTINGS: &str = "Settings";
    pub const KEEP: &str = "Keep";
    pub const TAKE_BACK: &str = "Take back";
    pub const BACK: &str = "All cameras";
    pub const TRY_ENCODERS: &str = "Try the encoders again";

    pub fn of(session: &Session) -> Option<Self> {
        let cameras = session.cameras();
        let camera = cameras.ours_called(cameras.set_up()?)?;

        let now = cameras.settings_as_changed(camera);
        let is_changed = now != camera.settings;
        let (options, trouble) = match cameras.options() {
            Options::Unread => (None, None),
            Options::Read(options) => (Some(options.as_ref()), None),
            Options::Failed(words) => (None, Some(words.as_str())),
        };

        let settings = Settings {
            now: &now,
            options,
            running: camera.standing.running.as_ref(),
            best_shown_as: camera.best_shown_as,
        };

        let news = if cameras.is_being_kept() {
            "Keeping it"
        } else if is_changed {
            "You see the changes. They are kept once you say so, and taken back when you leave."
        } else if cameras.changes_were_lost() {
            "The connection was lost for a moment, so the changes were taken back."
        } else {
            "Change something and see at once what it does. Nothing is kept until you say so."
        };

        Some(Self {
            title: camera.settings.name.as_str().to_owned(),
            is_changed,
            news: news.to_owned(),
            first: settings.what_matters(),
            folds: vec![
                settings.of_the_camera(trouble),
                settings.of_the_video(trouble),
                settings.of_the_pictures(),
            ],
            switch: switch(camera),
            remove: CameraDeed::Remove {
                uid: camera.uid.clone(),
                name: camera.settings.name.as_str().to_owned(),
            }
            .into(),
        })
    }

    pub fn blank(session: &Session) -> CamerasBlank {
        if session.cameras().is_known() {
            CamerasBlank::gone()
        } else {
            CamerasBlank::before_they_are_known(session)
        }
    }

    pub fn keep() -> Action {
        CameraDeed::Keep.into()
    }

    pub fn take_back() -> Action {
        CameraDeed::TakeBack.into()
    }
}

impl CameraFold {
    pub fn can_try_the_encoders_again(&self) -> bool {
        self.settings.iter().any(|setting| setting.key == ENCODER)
    }
}

impl CameraSetting {
    fn new(key: &str, label: &str, knob: CameraKnob) -> Self {
        Self {
            key: key.to_owned(),
            label: label.to_owned(),
            help: None,
            knob,
            refused: None,
        }
    }

    fn with_help(self, help: Option<String>) -> Self {
        Self { help, ..self }
    }

    pub fn options(&self) -> &[CameraOption] {
        match &self.knob {
            CameraKnob::Choice(options) | CameraKnob::Menu(options) | CameraKnob::List(options) => {
                options
            }

            CameraKnob::Text(_)
            | CameraKnob::Switch(_)
            | CameraKnob::Number { .. }
            | CameraKnob::Slider { .. } => &[],
        }
    }

    pub fn chosen(&self) -> Option<usize> {
        self.options().iter().position(|option| option.is_chosen)
    }

    pub fn is_on(&self) -> bool {
        matches!(self.knob, CameraKnob::Switch(true))
    }

    pub fn choosing(&self, option: usize) -> Option<Action> {
        self.options()
            .get(option)
            .filter(|option| option.refused.is_none())
            .map(|option| changing(option.change.clone()))
    }

    pub fn turned(&self, is_on: bool) -> Option<Action> {
        Some(changing(match self.key.as_str() {
            "mirror_across" => CameraChange::MirrorAcross(is_on),
            "mirror_down" => CameraChange::MirrorDown(is_on),

            "fewer_when_idle" => {
                CameraChange::IdleFrameRate(is_on.then(|| FrameRate::nearest(FEW_PICTURES)))
            }

            key => CameraChange::Control {
                key: control_in(key)?.to_owned(),
                value: is_on.into(),
            },
        }))
    }

    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn at(&self, value: f64) -> Option<Action> {
        let count = value.round().max(0.0) as u32;

        Some(changing(match self.key.as_str() {
            "frame_rate" => CameraChange::FrameRate(FrameRate::nearest(count)),
            "idle_frame_rate" => CameraChange::IdleFrameRate(Some(FrameRate::nearest(count))),
            "picture_quality" => CameraChange::PictureQuality(PictureQuality::nearest(count)),
            "bitrate" => CameraChange::Rate(VideoRate::Bitrate(Bitrate::nearest(count))),
            "quality" => CameraChange::Rate(VideoRate::Quality(VideoQuality::nearest(count))),
            "keyframe_every" => CameraChange::KeyframeEvery(KeyframeDistance::nearest(count)),
            "threads" => CameraChange::Threads(Some(Threads::nearest(count))),

            key => CameraChange::Control {
                key: control_in(key)?.to_owned(),
                value: value.round() as i32,
            },
        }))
    }

    pub fn typed(&self, text: &str) -> Result<Action, String> {
        CameraName::try_from(text.to_owned())
            .map(|name| changing(CameraChange::Name(name)))
            .map_err(|_| name_problem(text).unwrap_or_else(|| "It needs a name".to_owned()))
    }
}

const FEW_PICTURES: u32 = 5;
const ENCODER: &str = "encoder";
const CONTROL: &str = "control ";

impl Settings<'_> {
    fn what_matters(&self) -> Vec<CameraSetting> {
        let way = match (self.now.shown_as, self.best_shown_as) {
            (ShownAs::Automatic, ShownAs::Video) => "Automatic is video here.",
            (ShownAs::Automatic, _) => "Automatic is pictures here.",
            (ShownAs::Pictures, _) => "Works everywhere, and takes more of the network.",
            (ShownAs::Video, _) => "Takes little of the network. The computer has to make it.",
        };

        vec![
            CameraSetting::new(
                "name",
                "Name",
                CameraKnob::Text(self.now.name.as_str().to_owned()),
            ),
            self.size(),
            self.frame_rate(),
            CameraSetting::new(
                "rotation",
                "Turned by",
                CameraKnob::Choice(options(
                    &ROTATIONS,
                    self.now.rotation,
                    CameraChange::Rotation,
                )),
            ),
            CameraSetting::new(
                "mirror_across",
                "Swap left and right",
                CameraKnob::Switch(self.now.flip_horizontal),
            ),
            CameraSetting::new(
                "mirror_down",
                "Swap top and bottom",
                CameraKnob::Switch(self.now.flip_vertical),
            ),
            CameraSetting::new(
                "shown_as",
                "Shown as",
                CameraKnob::Choice(options(&WAYS, self.now.shown_as, CameraChange::ShownAs)),
            )
            .with_help(Some(way.to_owned())),
        ]
    }

    fn sizes(&self) -> Vec<FrameSize> {
        let formats = self
            .options
            .map_or_default(|options| options.formats.as_slice());
        let mut sizes: Vec<_> = formats
            .iter()
            .filter(|offered| {
                self.now
                    .format
                    .is_none_or(|format| offered.format == format)
            })
            .flat_map(|offered| offered.sizes.iter().map(|size| size.size))
            .collect();

        let has_its_own = matches!(self.now.source, CameraSource::Device(_));

        if sizes.is_empty() && !has_its_own {
            sizes = USUAL_SIZES
                .iter()
                .filter_map(|(width, height)| FrameSize::new(*width, *height).ok())
                .collect();
        }

        sizes.extend(self.now.size);
        sizes.sort_by_key(|size| (size.area(), size.width()));
        sizes.dedup();
        sizes
    }

    fn size(&self) -> CameraSetting {
        let automatic =
            CameraOption::new(AUTOMATIC, self.now.size.is_none(), CameraChange::Size(None));
        let sizes = self.sizes().into_iter().map(|size| {
            CameraOption::new(
                &size_in_words(size),
                self.now.size == Some(size),
                CameraChange::Size(Some(size)),
            )
        });

        let help = if self.now.size.is_none() {
            self.running
                .and_then(|running| running.size)
                .map(|size| format!("Automatic is {} here.", size_in_words(size)))
        } else {
            matches!(self.now.source, CameraSource::Network(_)).then(|| {
                "The camera decides what it sends. Its video is made no larger than this."
                    .to_owned()
            })
        };

        CameraSetting::new(
            "size",
            "Size of the picture",
            CameraKnob::Menu(std::iter::once(automatic).chain(sizes).collect()),
        )
        .with_help(help)
    }

    fn fastest(&self) -> Option<u32> {
        let size = self
            .now
            .size
            .or_else(|| self.running.and_then(|running| running.size))?;

        self.options?
            .formats
            .iter()
            .filter(|offered| {
                self.now
                    .format
                    .is_none_or(|format| offered.format == format)
            })
            .flat_map(|offered| &offered.sizes)
            .filter(|offered| offered.size == size)
            .flat_map(|offered| &offered.frame_rates)
            .copied()
            .max_by(f32::total_cmp)
            .map(whole)
    }

    fn frame_rate(&self) -> CameraSetting {
        let fastest = self.fastest();
        let range = Range {
            highest: fastest.map_or(FrameRate::RANGE.highest, |fastest| {
                fastest.max(self.now.frame_rate.get())
            }),
            ..FrameRate::RANGE
        };

        CameraSetting::new(
            "frame_rate",
            "Pictures",
            number(self.now.frame_rate.get(), range, 5.0, A_SECOND),
        )
        .with_help(
            fastest
                .map(|fastest| format!("The camera makes up to {fastest} a second at this size.")),
        )
    }

    fn of_the_camera(&self, trouble: Option<&str>) -> CameraFold {
        let controls = self
            .options
            .map_or_default(|options| options.controls.as_slice());

        let words = if !controls.is_empty() {
            Vec::new()
        } else if !matches!(self.now.source, CameraSource::Device(_)) {
            vec!["Only a USB camera lets them be set from here.".to_owned()]
        } else if let Some(options) = self.options {
            vec![options.trouble.as_deref().map_or_else(
                || "This camera lets none of them be set.".to_owned(),
                format::sentence,
            )]
        } else {
            vec![trouble.map_or_else(|| "Asking the camera.".to_owned(), format::sentence)]
        };

        CameraFold {
            title: "Light, focus and exposure",
            words,
            settings: controls
                .iter()
                .map(|control| self.control(control))
                .collect(),
            deed: (!self.now.controls.is_empty()).then(|| {
                (
                    "All as the camera has them",
                    changing(CameraChange::ControlsAsTheyCame),
                )
            }),
        }
    }

    fn control(&self, control: &DeviceControl) -> CameraSetting {
        let value = self
            .now
            .controls
            .get(&control.key)
            .copied()
            .unwrap_or(control.value);

        let knob = match control.kind {
            ControlKind::Switch => CameraKnob::Switch(value != 0),

            ControlKind::Number => CameraKnob::Slider {
                value: value.into(),
                scale: Scale {
                    lowest: control.lowest.into(),
                    highest: control.highest.into(),
                    step: control.step.max(1).into(),
                    decimals: 0,
                },
                unit: "",
            },

            ControlKind::Choice => CameraKnob::Menu(
                control
                    .choices
                    .iter()
                    .map(|choice| {
                        CameraOption::new(
                            &readable(&choice.name, LONGEST_NAME),
                            choice.value == value,
                            CameraChange::Control {
                                key: control.key.clone(),
                                value: choice.value,
                            },
                        )
                    })
                    .collect(),
            ),
        };

        CameraSetting {
            refused: control.is_inactive.then(|| SET_BY_ITSELF.to_owned()),
            ..CameraSetting::new(
                &format!("{CONTROL}{}", control.key),
                &readable(&control.name, LONGEST_NAME),
                knob,
            )
        }
    }

    fn is_video(&self) -> bool {
        match self.now.shown_as {
            ShownAs::Automatic => self.best_shown_as == ShownAs::Video,
            ShownAs::Pictures => false,
            ShownAs::Video => true,
        }
    }

    fn of_the_video(&self, trouble: Option<&str>) -> CameraFold {
        const TITLE: &str = "How the video is made";

        let mut words = Vec::new();

        if !self.is_video() {
            words.push(
                "The camera is shown as pictures, so nothing of this is seen until it is shown as \
                 video."
                    .to_owned(),
            );
        }

        let Some(options) = self.options else {
            words.push(trouble.map_or_else(
                || "Trying which encoders work here. That takes a few seconds.".to_owned(),
                format::sentence,
            ));

            return CameraFold {
                title: TITLE,
                words,
                settings: Vec::new(),
                deed: None,
            };
        };

        words.extend(
            options
                .trouble
                .as_deref()
                .filter(|_| options.encoders.is_empty())
                .map(format::sentence),
        );

        let used = self
            .now
            .video
            .encoder
            .or(options.automatic_encoder)
            .and_then(|used| options.encoders.iter().find(|offer| offer.encoder == used));

        let mut settings = vec![self.encoder(options)];

        settings.extend(used.and_then(|used| self.encoder_device(used)));
        settings.extend(self.rate(used));
        settings.push(CameraSetting::new(
            "keyframe_every",
            "A whole picture every",
            number(
                self.now.video.keyframe_every.get(),
                KeyframeDistance::RANGE,
                1.0,
                "s",
            ),
        ));

        if let Some(used) = used {
            settings.extend(self.preset(used));
            settings.extend(self.profile(used));
            settings.extend(self.threads(used));
        }

        CameraFold {
            title: TITLE,
            words,
            settings,
            deed: None,
        }
    }

    fn encoder(&self, options: &CameraOptions) -> CameraSetting {
        let chosen = self.now.video.encoder;
        let automatic = CameraOption {
            note: Some(options.automatic_encoder.map_or_else(
                || "None works here".to_owned(),
                |encoder| format!("{} here", encoder_in_words(encoder)),
            )),
            ..CameraOption::new(AUTOMATIC, chosen.is_none(), CameraChange::Encoder(None))
        };

        let encoders = options.encoders.iter().map(|offer| CameraOption {
            note: Some(
                if offer.encoder.is_hardware() {
                    "On a chip made for it, so the processor stays free"
                } else {
                    "On the processor"
                }
                .to_owned(),
            ),
            refused: (!offer.works).then(|| {
                offer
                    .why_not
                    .as_deref()
                    .map_or_else(|| "It does not work here.".to_owned(), format::sentence)
            }),
            ..CameraOption::new(
                encoder_in_words(offer.encoder),
                chosen == Some(offer.encoder),
                CameraChange::Encoder(Some(offer.encoder)),
            )
        });

        CameraSetting::new(
            ENCODER,
            "Encoder",
            CameraKnob::List(std::iter::once(automatic).chain(encoders).collect()),
        )
    }

    fn encoder_device(&self, used: &EncoderOffer) -> Option<CameraSetting> {
        let chosen = self.now.video.device.as_deref();

        (used.devices.len() > 1 && self.now.video.encoder.is_some()).then(|| {
            let automatic = CameraOption::new(
                AUTOMATIC,
                chosen.is_none(),
                CameraChange::EncoderDevice(None),
            );
            let devices = used.devices.iter().map(|device| CameraOption {
                refused: (!device.works).then(|| {
                    device
                        .why_not
                        .as_deref()
                        .map_or_else(|| "It does not work here.".to_owned(), format::sentence)
                }),
                ..CameraOption::new(
                    &readable(&device.name, LONGEST_NAME),
                    chosen == Some(device.path.as_str()),
                    CameraChange::EncoderDevice(Some(device.path.clone())),
                )
            });

            CameraSetting::new(
                "encoder_device",
                "Graphics chip",
                CameraKnob::Menu(std::iter::once(automatic).chain(devices).collect()),
            )
        })
    }

    fn rate(&self, used: Option<&EncoderOffer>) -> Vec<CameraSetting> {
        let rate = self.now.video.rate;
        let has_quality = used.is_none_or(|used| used.rates.contains(&RateKind::Quality));

        let choice = CameraSetting::new(
            "rate",
            "Quality of the video",
            CameraKnob::Choice(vec![
                CameraOption::new(
                    AUTOMATIC,
                    rate == VideoRate::Automatic,
                    CameraChange::Rate(VideoRate::Automatic),
                ),
                CameraOption::new(
                    "By size",
                    matches!(rate, VideoRate::Bitrate(_)),
                    CameraChange::Rate(VideoRate::Bitrate(Bitrate::default())),
                ),
                CameraOption {
                    refused: (!has_quality)
                        .then(|| "This encoder cannot aim at a quality.".to_owned()),
                    ..CameraOption::new(
                        "By quality",
                        matches!(rate, VideoRate::Quality(_)),
                        CameraChange::Rate(VideoRate::Quality(VideoQuality::default())),
                    )
                },
            ]),
        )
        .with_help(Some(
            match rate {
                VideoRate::Automatic => "It goes by the size and the pictures a second.",
                VideoRate::Bitrate(_) => "It always takes about as much of the network.",
                VideoRate::Quality(_) => "It always looks about as good, whatever that takes.",
            }
            .to_owned(),
        ));

        let how_much = match rate {
            VideoRate::Automatic => None,
            VideoRate::Bitrate(rate) => Some(CameraSetting::new(
                "bitrate",
                "It may take",
                number(rate.get(), Bitrate::RANGE, 500.0, "kbit/s"),
            )),
            VideoRate::Quality(quality) => Some(CameraSetting::new(
                "quality",
                "How good",
                slider(quality.get(), VideoQuality::RANGE, "of 100"),
            )),
        };

        std::iter::once(choice).chain(how_much).collect()
    }

    fn preset(&self, used: &EncoderOffer) -> Option<CameraSetting> {
        let chosen = self.now.video.preset;

        (!used.presets.is_empty()).then(|| {
            CameraSetting::new(
                "preset",
                "Care taken with it",
                CameraKnob::Menu(offered(
                    &PRESETS,
                    &used.presets,
                    chosen,
                    CameraChange::Preset,
                )),
            )
        })
    }

    fn profile(&self, used: &EncoderOffer) -> Option<CameraSetting> {
        let chosen = self.now.video.profile;

        (!used.profiles.is_empty()).then(|| {
            CameraSetting::new(
                "profile",
                "Profile",
                CameraKnob::Menu(offered(
                    &PROFILES,
                    &used.profiles,
                    chosen,
                    CameraChange::Profile,
                )),
            )
        })
    }

    fn threads(&self, used: &EncoderOffer) -> Option<CameraSetting> {
        used.has_threads.then(|| {
            let threads = self.now.video.threads;

            CameraSetting::new(
                "threads",
                "Threads of the processor",
                number(threads.unwrap_or_default().get(), Threads::RANGE, 1.0, ""),
            )
            .with_help(threads.is_none().then(|| {
                "Nothing is chosen, so it takes one or two, whatever leaves room for the print."
                    .to_owned()
            }))
        })
    }

    fn of_the_pictures(&self) -> CameraFold {
        let idle = self.now.idle_frame_rate;
        let mut settings = vec![CameraSetting::new(
            "fewer_when_idle",
            "Fewer pictures while nothing prints",
            CameraKnob::Switch(idle.is_some()),
        )];

        settings.extend(idle.map(|idle| {
            CameraSetting::new(
                "idle_frame_rate",
                "Pictures then",
                number(idle.get(), FrameRate::RANGE, 1.0, A_SECOND),
            )
        }));
        settings.push(
            CameraSetting::new(
                "picture_quality",
                "Quality of the pictures",
                slider(
                    self.now.picture_quality.get(),
                    PictureQuality::RANGE,
                    "of 100",
                ),
            )
            .with_help(self.sends_pictures().then(|| {
                "The camera sends its pictures ready made, so this changes nothing now.".to_owned()
            })),
        );
        settings.extend(self.format());

        CameraFold {
            title: "Pictures and what the camera sends",
            words: Vec::new(),
            settings,
            deed: None,
        }
    }

    fn sends_pictures(&self) -> bool {
        self.running.and_then(|running| running.format) == Some(InputFormat::Mjpeg)
    }

    fn format(&self) -> Option<CameraSetting> {
        let offered = &self.options?.formats;
        let chosen = self.now.format;

        (offered.len() > 1).then(|| {
            let automatic =
                CameraOption::new(AUTOMATIC, chosen.is_none(), CameraChange::Format(None));
            let formats = offered.iter().map(|offered| CameraOption {
                note: Some(readable(&offered.description, LONGEST_NAME)),
                ..CameraOption::new(
                    format_in_words(offered.format),
                    chosen == Some(offered.format),
                    CameraChange::Format(Some(offered.format)),
                )
            });

            CameraSetting::new(
                "format",
                "What the camera sends",
                CameraKnob::Menu(std::iter::once(automatic).chain(formats).collect()),
            )
        })
    }
}

impl CameraOption {
    pub(super) fn new(label: &str, is_chosen: bool, change: CameraChange) -> Self {
        Self {
            label: label.to_owned(),
            note: None,
            refused: None,
            is_chosen,
            change,
        }
    }
}

fn changing(change: CameraChange) -> Action {
    CameraDeed::Change(change).into()
}

fn switch(camera: &Camera) -> Action {
    CameraDeed::Switch {
        uid: camera.uid.clone(),
        is_on: !camera.settings.enabled,
    }
    .into()
}

fn control_in(key: &str) -> Option<&str> {
    key.strip_prefix(CONTROL)
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn whole(rate: f32) -> u32 {
    rate.round().max(1.0) as u32
}

pub(super) fn number(value: u32, range: Range, step: f64, unit: &'static str) -> CameraKnob {
    CameraKnob::Number {
        value: value.into(),
        scale: Scale {
            lowest: range.lowest.into(),
            highest: range.highest.into(),
            step,
            decimals: 0,
        },
        unit,
    }
}

pub(super) fn slider(value: u32, range: Range, unit: &'static str) -> CameraKnob {
    CameraKnob::Slider {
        value: value.into(),
        scale: Scale {
            lowest: range.lowest.into(),
            highest: range.highest.into(),
            step: 1.0,
            decimals: 0,
        },
        unit,
    }
}

fn options<T: Copy + PartialEq>(
    all: &[(&str, T)],
    chosen: T,
    change: impl Fn(T) -> CameraChange,
) -> Vec<CameraOption> {
    all.iter()
        .map(|(label, value)| CameraOption::new(label, *value == chosen, change(*value)))
        .collect()
}

fn offered<T: Copy + PartialEq>(
    all: &[(&str, T)],
    offered: &[T],
    chosen: Option<T>,
    change: impl Fn(Option<T>) -> CameraChange,
) -> Vec<CameraOption> {
    let automatic = CameraOption::new(AUTOMATIC, chosen.is_none(), change(None));
    let others = all
        .iter()
        .filter(|(_, value)| offered.contains(value))
        .map(|(label, value)| {
            CameraOption::new(label, chosen == Some(*value), change(Some(*value)))
        });

    std::iter::once(automatic).chain(others).collect()
}

fn encoder_in_words(encoder: Encoder) -> &'static str {
    match encoder {
        Encoder::Vaapi => "VAAPI (AMD, Intel)",
        Encoder::QuickSync => "Quick Sync (Intel)",
        Encoder::Nvenc => "NVENC (NVIDIA)",
        Encoder::V4l2 => "V4L2 (the board's own)",
        Encoder::X264 => "x264",
        Encoder::OpenH264 => "OpenH264",
    }
}

fn format_in_words(format: InputFormat) -> &'static str {
    match format {
        InputFormat::Mjpeg => "Pictures (MJPEG)",
        InputFormat::H264 => "Video (H.264)",
        InputFormat::Nv12 => "Raw (NV12)",
        InputFormat::Yuyv => "Raw (YUYV)",
        InputFormat::Uyvy => "Raw (UYVY)",
        InputFormat::Yuv420 => "Raw (YUV 4:2:0)",
    }
}
