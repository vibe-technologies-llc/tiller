use std::fmt::{self, Debug, Display, Formatter, Write as _};

use serde::{Deserialize, Serialize};
use thiserror::Error;

const LONGEST_ADDRESS: usize = 2048;
const LONGEST_CREDENTIAL: usize = 256;

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum AddressError {
    #[error("Invalid address: it begins with none of http://, https://, rtsp:// and rtsps://")]
    UnknownScheme,
    #[error("Invalid address: no host is named")]
    NoHost,
    #[error("Invalid address: {0:?} cannot be the name of a host")]
    UnfitHost(String),
    #[error("Invalid address: {0:?} is no port")]
    UnfitPort(String),
    #[error("Invalid address: {0:?} has no place in an address")]
    UnfitCharacter(char),
    #[error("Invalid address: it is longer than {LONGEST_ADDRESS} characters")]
    TooLong,
    #[error("Invalid address: the user or the password cannot be read")]
    UnfitCredentials,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scheme {
    Http,
    Https,
    Rtsp,
    Rtsps,
}

impl Scheme {
    const ALL: [Self; 4] = [Self::Http, Self::Https, Self::Rtsp, Self::Rtsps];

    pub fn name(self) -> &'static str {
        match self {
            Self::Http => "http",
            Self::Https => "https",
            Self::Rtsp => "rtsp",
            Self::Rtsps => "rtsps",
        }
    }

    fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|scheme| scheme.name().eq_ignore_ascii_case(name))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct CameraAddress {
    scheme: Scheme,
    host_and_port: String,
    path: String,
}

impl CameraAddress {
    pub fn scheme(&self) -> Scheme {
        self.scheme
    }

    pub fn host_and_port(&self) -> &str {
        &self.host_and_port
    }

    pub fn host(&self) -> &str {
        split_port(&self.host_and_port).0
    }

    pub fn is_at_the_same_door_as(&self, other: &Self) -> bool {
        self.scheme == other.scheme
            && self
                .host_and_port
                .eq_ignore_ascii_case(&other.host_and_port)
    }

    fn read(written: &str) -> Result<(Self, Option<Credentials>), AddressError> {
        let written = written.trim();

        if written.len() > LONGEST_ADDRESS {
            return Err(AddressError::TooLong);
        }

        if let Some(unfit) = written.chars().find(|sign| !sign.is_ascii_graphic()) {
            return Err(AddressError::UnfitCharacter(unfit));
        }

        let (scheme, rest) = written
            .split_once("://")
            .ok_or(AddressError::UnknownScheme)?;
        let scheme = Scheme::named(scheme).ok_or(AddressError::UnknownScheme)?;
        let (authority, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));

        let (credentials, host_and_port) = match authority.rsplit_once('@') {
            Some((credentials, host)) => (Some(Credentials::read(credentials)?), host),
            None => (None, authority),
        };

        check_host_and_port(host_and_port)?;

        let address = Self {
            scheme,
            host_and_port: host_and_port.to_owned(),
            path: path.to_owned(),
        };

        Ok((address, credentials))
    }
}

impl TryFrom<String> for CameraAddress {
    type Error = AddressError;

    fn try_from(written: String) -> Result<Self, Self::Error> {
        Self::read(&written).map(|(address, _)| address)
    }
}

impl From<CameraAddress> for String {
    fn from(address: CameraAddress) -> Self {
        address.to_string()
    }
}

impl Display for CameraAddress {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self {
            scheme,
            host_and_port,
            path,
        } = self;

        write!(formatter, "{}://{host_and_port}{path}", scheme.name())
    }
}

fn split_port(host_and_port: &str) -> (&str, Option<&str>) {
    match host_and_port.rsplit_once(':') {
        Some((host, port)) if !port.contains(']') => (host, Some(port)),
        _ => (host_and_port, None),
    }
}

fn check_host_and_port(host_and_port: &str) -> Result<(), AddressError> {
    let (host, port) = split_port(host_and_port);

    let is_a_number_in_brackets = |host: &str| {
        host.strip_prefix('[')
            .and_then(|host| host.strip_suffix(']'))
            .is_some_and(|inside| {
                inside.contains(':')
                    && inside
                        .bytes()
                        .all(|sign| sign.is_ascii_hexdigit() || matches!(sign, b':' | b'.'))
            })
    };
    let is_a_name = |host: &str| {
        !host.starts_with('-')
            && host
                .bytes()
                .all(|sign| sign.is_ascii_alphanumeric() || matches!(sign, b'.' | b'-' | b'_'))
    };

    if host.is_empty() {
        return Err(AddressError::NoHost);
    }

    if !is_a_name(host) && !is_a_number_in_brackets(host) {
        return Err(AddressError::UnfitHost(host.to_owned()));
    }

    match port {
        Some(port) if !port.parse::<u16>().is_ok_and(|port| port > 0) => {
            Err(AddressError::UnfitPort(port.to_owned()))
        }

        _ => Ok(()),
    }
}

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(transparent)]
pub struct CameraPassword(String);

impl CameraPassword {
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    pub fn reveal(&self) -> &str {
        &self.0
    }
}

impl Debug for CameraPassword {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str("CameraPassword")
    }
}

struct Credentials {
    user: String,
    password: Option<CameraPassword>,
}

impl Credentials {
    fn read(written: &str) -> Result<Self, AddressError> {
        let (user, password) = match written.split_once(':') {
            Some((user, password)) => (user, Some(password)),
            None => (written, None),
        };

        Ok(Self {
            user: decoded(user)?,
            password: password.map(decoded).transpose()?.map(CameraPassword),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "WrittenNetworkCamera")]
pub struct NetworkCamera {
    pub address: CameraAddress,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password: Option<CameraPassword>,
    pub has_password: bool,
}

#[derive(Deserialize)]
struct WrittenNetworkCamera {
    address: String,
    user: Option<String>,
    password: Option<CameraPassword>,
    #[serde(default)]
    has_password: bool,
}

impl TryFrom<WrittenNetworkCamera> for NetworkCamera {
    type Error = AddressError;

    fn try_from(written: WrittenNetworkCamera) -> Result<Self, Self::Error> {
        let (address, inside) = CameraAddress::read(&written.address)?;
        let (user_inside, password_inside) =
            inside.map_or((None, None), |inside| (Some(inside.user), inside.password));

        let user = written.user.or(user_inside).filter(|user| !user.is_empty());
        let password = written
            .password
            .or(password_inside)
            .filter(|password| !password.reveal().is_empty());

        let is_unfit =
            |text: &str| text.len() > LONGEST_CREDENTIAL || text.chars().any(char::is_control);

        if user.as_deref().is_some_and(is_unfit)
            || password
                .as_ref()
                .is_some_and(|password| is_unfit(password.reveal()))
        {
            return Err(AddressError::UnfitCredentials);
        }

        Ok(Self {
            address,
            user,
            has_password: password.is_some() || written.has_password,
            password,
        })
    }
}

impl NetworkCamera {
    pub fn written(
        address: String,
        user: Option<String>,
        password: Option<CameraPassword>,
    ) -> Result<Self, AddressError> {
        WrittenNetworkCamera {
            address,
            user,
            password,
            has_password: false,
        }
        .try_into()
    }

    pub fn with_credentials(&self) -> String {
        let CameraAddress {
            scheme,
            host_and_port,
            path,
        } = &self.address;
        let password = self.password.as_ref().map(CameraPassword::reveal);

        let credentials = match (self.user.as_deref(), password) {
            (None, None) => String::new(),
            (user, None) => format!("{}@", encoded(user.unwrap_or_default())),
            (user, Some(password)) => format!(
                "{}:{}@",
                encoded(user.unwrap_or_default()),
                encoded(password)
            ),
        };

        format!("{}://{credentials}{host_and_port}{path}", scheme.name())
    }

    #[must_use]
    pub fn without_password(&self) -> Self {
        Self {
            password: None,
            ..self.clone()
        }
    }

    #[must_use]
    pub fn with_password_kept_from(self, before: &Self) -> Self {
        let may_be_shown_to_it = self.has_password
            && self.password.is_none()
            && self.user == before.user
            && self.address.is_at_the_same_door_as(&before.address);

        let password = if may_be_shown_to_it {
            before.password.clone()
        } else {
            self.password
        };

        Self {
            has_password: password.is_some(),
            password,
            ..self
        }
    }
}

pub(super) fn encoded(text: &str) -> String {
    text.bytes().fold(String::new(), |mut encoded, byte| {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            encoded.push(char::from(byte));
        } else {
            let _ = write!(encoded, "%{byte:02X}");
        }

        encoded
    })
}

fn decoded(text: &str) -> Result<String, AddressError> {
    let mut bytes = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();

    while let Some((first, after)) = rest.split_first() {
        let escaped = (*first == b'%')
            .then(|| after.get(..2))
            .flatten()
            .and_then(|digits| str::from_utf8(digits).ok())
            .and_then(|digits| u8::from_str_radix(digits, 16).ok());

        bytes.push(escaped.unwrap_or(*first));
        rest = if escaped.is_some() {
            &after[2..]
        } else {
            after
        };
    }

    String::from_utf8(bytes).map_err(|_| AddressError::UnfitCredentials)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn camera(address: &str) -> Result<NetworkCamera, AddressError> {
        WrittenNetworkCamera {
            address: address.to_owned(),
            user: None,
            password: None,
            has_password: false,
        }
        .try_into()
    }

    #[test]
    fn what_is_no_address_of_a_camera_is_refused() {
        for (address, refusal) in [
            ("file:///etc/passwd", AddressError::UnknownScheme),
            ("concat:/etc/passwd", AddressError::UnknownScheme),
            ("/dev/video0", AddressError::UnknownScheme),
            ("-i", AddressError::UnknownScheme),
            ("", AddressError::UnknownScheme),
            ("rtsp://", AddressError::NoHost),
            ("rtsp:///live", AddressError::NoHost),
            ("http://a b/", AddressError::UnfitCharacter(' ')),
            ("http://cam/\r\nX: 1", AddressError::UnfitCharacter('\r')),
            ("http://cam|x/", AddressError::UnfitHost("cam|x".to_owned())),
            ("http://-x/", AddressError::UnfitHost("-x".to_owned())),
            ("http://[cam]/", AddressError::UnfitHost("[cam]".to_owned())),
            ("http://cam:0/", AddressError::UnfitPort("0".to_owned())),
            (
                "http://cam:99999",
                AddressError::UnfitPort("99999".to_owned()),
            ),
        ] {
            assert_eq!(camera(address).unwrap_err(), refusal, "{address:?}");
        }
    }

    #[test]
    fn a_password_in_an_address_is_taken_out_of_it() {
        let camera = camera("RTSP://viewer:p%40ss%3A1@cam.lan:554/live?channel=1").unwrap();

        assert_eq!(
            camera.address.to_string(),
            "rtsp://cam.lan:554/live?channel=1"
        );
        assert_eq!(camera.password.as_ref().unwrap().reveal(), "p@ss:1");
        assert_eq!(
            camera.with_credentials(),
            "rtsp://viewer:p%40ss%3A1@cam.lan:554/live?channel=1"
        );
        assert!(!format!("{camera:?}").contains("p@ss"));
        assert_eq!(
            serde_json::to_value(camera.without_password()).unwrap(),
            json!({
                "address": "rtsp://cam.lan:554/live?channel=1",
                "user": "viewer",
                "has_password": true,
            })
        );
    }

    #[test]
    fn a_kept_password_goes_only_to_the_host_it_was_given_for() {
        let before = camera("rtsp://viewer:secret@cam.lan/live").unwrap();
        let shown = |address: &str| NetworkCamera {
            address: address.to_owned().try_into().unwrap(),
            ..before.without_password()
        };

        let other_path = shown("rtsp://cam.lan/other").with_password_kept_from(&before);
        let other_host = shown("rtsp://evil.example/live").with_password_kept_from(&before);
        let taken_away = NetworkCamera {
            has_password: false,
            ..before.without_password()
        }
        .with_password_kept_from(&before);

        assert_eq!(other_path.password, before.password);
        assert_eq!(other_host.password, None);
        assert!(!other_host.has_password);
        assert_eq!(taken_away.password, None);
    }
}
