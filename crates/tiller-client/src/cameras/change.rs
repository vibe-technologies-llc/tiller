use std::mem;

use tiller_protocol::calls::{
    cameras::{
        CameraName, CameraSettings, Encoder, FrameRate, FrameSize, InputFormat, KeyframeDistance,
        PictureQuality, Preset, Profile, ShownAs, Threads, VideoRate, VideoSettings,
    },
    webcams::Rotation,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CameraChange {
    Name(CameraName),
    Size(Option<FrameSize>),
    FrameRate(FrameRate),
    IdleFrameRate(Option<FrameRate>),
    Format(Option<InputFormat>),
    ShownAs(ShownAs),
    PictureQuality(PictureQuality),
    Rotation(Rotation),
    MirrorAcross(bool),
    MirrorDown(bool),
    Encoder(Option<Encoder>),
    EncoderDevice(Option<String>),
    Rate(VideoRate),
    KeyframeEvery(KeyframeDistance),
    Preset(Option<Preset>),
    Profile(Option<Profile>),
    Threads(Option<Threads>),
    Control { key: String, value: i32 },
    ControlsAsTheyCame,
}

impl CameraChange {
    pub(super) fn apply(&self, settings: &mut CameraSettings) {
        let video = &mut settings.video;

        match self {
            Self::Name(name) => settings.name = name.clone(),
            Self::Size(size) => settings.size = *size,
            Self::FrameRate(rate) => settings.frame_rate = *rate,
            Self::IdleFrameRate(rate) => settings.idle_frame_rate = *rate,
            Self::Format(format) => settings.format = *format,
            Self::ShownAs(shown_as) => settings.shown_as = *shown_as,
            Self::PictureQuality(quality) => settings.picture_quality = *quality,
            Self::Rotation(rotation) => settings.rotation = *rotation,
            Self::MirrorAcross(is_on) => settings.flip_horizontal = *is_on,
            Self::MirrorDown(is_on) => settings.flip_vertical = *is_on,

            Self::Encoder(encoder) => {
                *video = VideoSettings {
                    encoder: *encoder,
                    rate: video.rate,
                    keyframe_every: video.keyframe_every,
                    ..VideoSettings::default()
                };
            }

            Self::EncoderDevice(device) => video.device.clone_from(device),
            Self::Rate(rate) => video.rate = *rate,
            Self::KeyframeEvery(distance) => video.keyframe_every = *distance,
            Self::Preset(preset) => video.preset = *preset,
            Self::Profile(profile) => video.profile = *profile,
            Self::Threads(threads) => video.threads = *threads,

            Self::Control { key, value } => {
                settings.controls.insert(key.clone(), *value);
            }

            Self::ControlsAsTheyCame => settings.controls.clear(),
        }
    }

    pub(super) fn is_of_the_device(&self) -> bool {
        matches!(self, Self::Control { .. } | Self::ControlsAsTheyCame)
    }

    pub(super) fn label(&self) -> &'static str {
        match self {
            Self::Name(_) => "Name",
            Self::Size(_) => "Size of the picture",
            Self::FrameRate(_) | Self::IdleFrameRate(_) => "Pictures a second",
            Self::Format(_) => "What the camera sends",
            Self::ShownAs(_) => "Shown as",
            Self::PictureQuality(_) => "Quality of the pictures",
            Self::Rotation(_) => "Turned by",
            Self::MirrorAcross(_) | Self::MirrorDown(_) => "Mirrored",
            Self::Encoder(_) | Self::EncoderDevice(_) => "Encoder",
            Self::Rate(_) => "Quality of the video",
            Self::KeyframeEvery(_) => "Whole picture every",
            Self::Preset(_) => "Care",
            Self::Profile(_) => "Profile",
            Self::Threads(_) => "Threads",
            Self::Control { .. } | Self::ControlsAsTheyCame => "Light, focus and exposure",
        }
    }

    fn undoes(&self, earlier: &Self) -> bool {
        match (self, earlier) {
            (Self::Control { key, .. }, Self::Control { key: before, .. }) => key == before,
            (Self::ControlsAsTheyCame, Self::Control { .. }) => true,

            (Self::Encoder(_), _) => matches!(
                earlier,
                Self::Encoder(_)
                    | Self::EncoderDevice(_)
                    | Self::Preset(_)
                    | Self::Profile(_)
                    | Self::Threads(_)
            ),

            _ => mem::discriminant(self) == mem::discriminant(earlier),
        }
    }
}

pub(super) fn add(changes: &mut Vec<CameraChange>, change: CameraChange) {
    changes.retain(|earlier| !change.undoes(earlier));
    changes.push(change);
}

#[cfg(test)]
mod tests {
    use tiller_protocol::calls::cameras::CameraSource;

    use super::*;

    fn settings() -> CameraSettings {
        CameraSettings::new(CameraName::nearest("Nozzle"), CameraSource::TestPicture)
    }

    #[test]
    fn another_encoder_forgets_what_was_chosen_for_the_one_before() {
        let mut settings = settings();

        for change in [
            CameraChange::Encoder(Some(Encoder::Vaapi)),
            CameraChange::EncoderDevice(Some("/dev/dri/renderD128".to_owned())),
            CameraChange::Preset(Some(Preset::Best)),
            CameraChange::KeyframeEvery(KeyframeDistance::nearest(5)),
            CameraChange::Encoder(Some(Encoder::X264)),
        ] {
            change.apply(&mut settings);
        }

        assert_eq!(settings.video.encoder, Some(Encoder::X264));
        assert_eq!(settings.video.device, None);
        assert_eq!(settings.video.preset, None);
        assert_eq!(settings.video.keyframe_every.get(), 5);
    }

    #[test]
    fn only_the_last_of_the_same_change_is_kept() {
        let mut changes = Vec::new();
        let control = |key: &str, value| CameraChange::Control {
            key: key.to_owned(),
            value,
        };

        add(&mut changes, control("focus", 1));
        add(&mut changes, control("gain", 1));
        add(&mut changes, control("focus", 2));

        assert_eq!(changes, [control("gain", 1), control("focus", 2)]);

        add(&mut changes, CameraChange::MirrorAcross(true));
        add(&mut changes, CameraChange::ControlsAsTheyCame);
        add(&mut changes, control("focus", 3));

        assert_eq!(
            changes,
            [
                CameraChange::MirrorAcross(true),
                CameraChange::ControlsAsTheyCame,
                control("focus", 3)
            ]
        );
    }
}
