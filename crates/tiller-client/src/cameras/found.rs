use tiller_protocol::calls::cameras::CameraSource;

use super::CameraDeed;
use crate::{Action, Session, readable::readable};

const LONGEST_NAME: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct OfferedCamera {
    pub name: String,
    pub words: &'static str,
    pub action: Action,
}

impl OfferedCamera {
    pub const TITLE: &str = "Put a camera on";
    pub const NONE: &str = "Nothing more is plugged in. A USB camera is offered here once it is.";
    pub const LOOK_AGAIN: &str = "Look again";

    pub fn all(session: &Session) -> Vec<Self> {
        let cameras = session.cameras();

        cameras
            .found()
            .iter()
            .filter(|found| {
                cameras
                    .ours()
                    .iter()
                    .all(|camera| !camera.settings.source.is_the_same_camera_as(&found.source))
            })
            .map(|found| Self {
                name: readable(&found.name, LONGEST_NAME),
                words: match found.source {
                    CameraSource::RaspberryPi(_) => "On the Raspberry Pi's own connector",
                    _ => "Plugged into the printer's computer",
                },
                action: put_on(found.source.clone()),
            })
            .collect()
    }

    pub fn in_words(&self) -> String {
        format!("Put on {}", self.name)
    }

    pub fn test_picture() -> Self {
        Self {
            name: "Test picture".to_owned(),
            words: "A moving picture without any camera, to try things out",
            action: put_on(CameraSource::TestPicture),
        }
    }

    pub fn can_be_added(session: &Session) -> bool {
        session.cameras().is_known() && session.cameras().serves_its_own()
    }

    pub fn missing_program(session: &Session) -> Option<String> {
        session
            .cameras()
            .missing_program()
            .map(crate::format::sentence)
    }
}

fn put_on(source: CameraSource) -> Action {
    CameraDeed::PutOn { source, name: None }.into()
}
