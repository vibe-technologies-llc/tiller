use tiller_protocol::calls::cameras::{
    AddressError, CameraName, CameraPassword, CameraSource, NameError, NetworkCamera,
};

use super::CameraDeed;
use crate::{Action, Session};

#[derive(Clone, Default, PartialEq, Eq)]
pub struct NetworkCameraForm {
    address: String,
    name: String,
    user: String,
    password: String,
    was_entered: bool,
}

impl NetworkCameraForm {
    pub const TITLE: &str = "A camera on the network";
    pub const OPEN: &str = "Network camera";
    pub const ABOUT: &str = "Its address is in its manual or its own settings.";
    pub const ADDRESS: &str = "Address";
    pub const ADDRESS_EXAMPLE: &str = "Like rtsp://192.168.1.30/live";
    pub const NAME: &str = "Name";
    pub const NAME_EXAMPLE: &str = "Network camera";
    pub const USER: &str = "User, if it asks for one";
    pub const PASSWORD: &str = "Password";
    pub const SAVE: &str = "Put on";
    pub const BACK: &str = "Back";

    const ANY_ADDRESS: &str = "rtsp://camera";

    pub fn new(_session: &Session) -> Self {
        Self::default()
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn user(&self) -> &str {
        &self.user
    }

    pub fn password(&self) -> &str {
        &self.password
    }

    pub fn type_address(&mut self, text: String) {
        self.address = text;
        self.was_entered = false;
    }

    pub fn type_name(&mut self, text: String) {
        self.name = text;
        self.was_entered = false;
    }

    pub fn type_user(&mut self, text: String) {
        self.user = text;
    }

    pub fn type_password(&mut self, text: String) {
        self.password = text;
    }

    pub fn address_problem(&self) -> Option<String> {
        let problem = self.camera().err()?;

        self.was_entered
            .then(|| in_words(&problem, self.address.contains('@')))
    }

    pub fn refused(&self, session: &Session) -> Option<String> {
        let camera = self
            .camera()
            .or_else(|_| NetworkCamera::written(Self::ANY_ADDRESS.to_owned(), None, None))
            .ok()?;
        let put_on = CameraDeed::PutOn {
            source: CameraSource::Network(camera),
            name: None,
        };

        session
            .offer(&put_on.into())
            .reason()
            .map(ToString::to_string)
    }

    pub fn name_problem(&self) -> Option<String> {
        self.was_entered.then(|| name_problem(&self.name)).flatten()
    }

    pub fn enter(&mut self, _session: &Session) -> Option<Action> {
        self.was_entered = true;

        let name = if self.name.trim().is_empty() {
            None
        } else {
            Some(CameraName::try_from(self.name.clone()).ok()?)
        };

        Some(
            CameraDeed::PutOn {
                source: CameraSource::Network(self.camera().ok()?),
                name,
            }
            .into(),
        )
    }

    fn camera(&self) -> Result<NetworkCamera, AddressError> {
        let user = self.user.trim();
        let filled = |text: &str| (!text.is_empty()).then(|| text.to_owned());

        NetworkCamera::written(
            self.address.clone(),
            filled(user),
            filled(&self.password).map(CameraPassword::new),
        )
    }
}

pub(super) fn name_problem(name: &str) -> Option<String> {
    let problem = match CameraName::try_from(name.to_owned()).err()? {
        NameError::Empty | NameError::NoDevice(_) => return None,
        NameError::TooLong => "That is too long".to_owned(),
        NameError::UnfitCharacter(sign) => format!("{sign:?} cannot be in a name"),
    };

    Some(problem)
}

fn in_words(problem: &AddressError, may_hold_a_password: bool) -> String {
    match problem {
        AddressError::UnfitHost(_) | AddressError::UnfitPort(_) if may_hold_a_password => {
            "It cannot be read as an address".to_owned()
        }

        AddressError::UnknownScheme => {
            "It begins with http://, https://, rtsp:// or rtsps://".to_owned()
        }

        AddressError::NoHost => "It names no camera".to_owned(),
        AddressError::UnfitHost(host) => format!("{host:?} cannot be the name of a camera"),
        AddressError::UnfitPort(port) => format!("{port:?} is no port"),
        AddressError::UnfitCharacter(sign) => format!("{sign:?} cannot be in an address"),
        AddressError::TooLong => "That is too long".to_owned(),
        AddressError::UnfitCredentials => "Its user or password cannot be read".to_owned(),
    }
}
