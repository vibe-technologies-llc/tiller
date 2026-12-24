use tiller_client::{
    Action, CameraDeed, CameraFeed, CameraPlace, CamerasBlank, NetworkCameraForm, OfferedCamera,
    Onlooker, ShownCamera,
};

use super::common::ShownBlank;
use crate::{ShownButton, ShownTone, connection::View};

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownCameras {
    pub blank: Option<ShownBlank>,
    pub cameras: Vec<ShownCameraCard>,
    pub offered: Vec<ShownOfferedCamera>,
    pub test_picture: Option<ShownOfferedCamera>,
    pub network_camera: Option<ShownNetworkCameraOffer>,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownNetworkCameraOffer {
    pub label: String,
    pub refused: Option<String>,
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownCameraCard {
    pub id: String,
    pub name: String,
    pub is_on: bool,
    pub state: String,
    pub tone: ShownTone,
    pub trouble: Option<String>,
    pub width: u32,
    pub height: u32,
    pub rotation_degrees: u16,
    pub is_mirrored_across: bool,
    pub is_mirrored_down: bool,
    pub feed: ShownCameraFeed,
    pub snapshot: Option<ShownAddress>,
    pub switch: Option<ShownButton>,
    pub remove: Option<ShownButton>,
    pub spoken: String,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownAddress {
    pub address: String,
    pub is_at_the_printer: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ShownCameraFeed {
    Pictures {
        stream: ShownAddress,
    },
    Stills {
        still: ShownAddress,
        every_milliseconds: u64,
    },
    Unseen {
        words: String,
        link: Option<String>,
    },
    Video {
        path: String,
    },
    Played {
        address: ShownAddress,
    },
}

#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ShownOfferedCamera {
    pub name: String,
    pub words: String,
    pub button: ShownButton,
}

impl ShownCameras {
    pub(crate) fn of(view: &View) -> Self {
        let Some(onlooker) = view.wishes.cameras.as_ref() else {
            return Self {
                blank: None,
                cameras: Vec::new(),
                offered: Vec::new(),
                test_picture: None,
                network_camera: None,
            };
        };
        let session = view.session;

        Self {
            blank: CamerasBlank::of(session)
                .map(|blank| ShownBlank::new(blank.title, blank.words, blank.can_try_again)),
            cameras: ShownCamera::all(session, onlooker)
                .into_iter()
                .map(|camera| ShownCameraCard::of(view, camera))
                .collect(),
            offered: OfferedCamera::all(session)
                .into_iter()
                .map(|offered| ShownOfferedCamera::of(view, offered))
                .collect(),
            test_picture: OfferedCamera::can_be_added(session)
                .then(|| ShownOfferedCamera::of(view, OfferedCamera::test_picture())),
            network_camera: OfferedCamera::can_be_added(session).then(|| ShownNetworkCameraOffer {
                label: NetworkCameraForm::OPEN.to_owned(),
                refused: OfferedCamera::missing_program(session),
            }),
        }
    }
}

impl ShownOfferedCamera {
    fn of(view: &View, offered: OfferedCamera) -> Self {
        Self {
            button: view.labelled(&offered.in_words(), offered.action.clone()),
            name: offered.name,
            words: offered.words.to_owned(),
        }
    }
}

impl ShownCameraCard {
    fn of(view: &View, camera: ShownCamera) -> Self {
        let spoken = camera.in_words();
        let is_ours = camera.is_ours;
        let switch = is_ours.then(|| {
            view.button(Action::Camera(CameraDeed::Switch {
                uid: camera.uid.clone(),
                is_on: !camera.is_on,
            }))
        });
        let remove = is_ours.then(|| {
            view.button(Action::Camera(CameraDeed::Remove {
                uid: camera.uid.clone(),
                name: camera.name.clone(),
            }))
        });
        let (width, height) = camera.shape;

        Self {
            id: camera.uid,
            name: camera.name,
            is_on: camera.is_on,
            state: camera.state,
            tone: camera.tone.into(),
            trouble: camera.trouble,
            width,
            height,
            rotation_degrees: camera.turn.degrees(),
            is_mirrored_across: camera.turn.is_mirrored_across,
            is_mirrored_down: camera.turn.is_mirrored_down,
            feed: camera.feed.into(),
            snapshot: camera.snapshot.map(Into::into),
            switch,
            remove,
            spoken,
        }
    }
}

impl From<CameraPlace> for ShownAddress {
    fn from(place: CameraPlace) -> Self {
        Self {
            is_at_the_printer: place.is_at_the_server(),
            address: place.address().to_owned(),
        }
    }
}

impl From<CameraFeed> for ShownCameraFeed {
    fn from(feed: CameraFeed) -> Self {
        match feed {
            CameraFeed::Video { path } => Self::Video { path },

            CameraFeed::Pictures { stream, .. } => Self::Pictures {
                stream: stream.into(),
            },

            CameraFeed::Stills { still, every } => Self::Stills {
                still: still.into(),
                every_milliseconds: u64::try_from(every.as_millis()).unwrap_or(u64::MAX),
            },

            CameraFeed::Played { address } => Self::Played {
                address: address.into(),
            },

            CameraFeed::WebRtc { address, .. } => Self::Unseen {
                words: Onlooker::UNKNOWN_VIDEO.to_owned(),
                link: Some(address.address().to_owned()),
            },

            CameraFeed::Unseen { words, link } => Self::Unseen { words, link },
        }
    }
}
