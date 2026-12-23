use std::{
    fmt::{self, Debug, Formatter},
    net::IpAddr,
    num::NonZeroU16,
};

use hyper::Uri;
use serde::{Deserialize, Serialize};

use super::NoticeError;
use crate::way_out::{Origin, is_at_home};

const LONGEST: usize = 2048;
const HTTP: u16 = 80;
const HTTPS: u16 = 443;

#[derive(Clone, PartialEq, Eq, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct Address {
    origin: Origin,
    path: String,
}

impl Address {
    pub fn read(text: &str) -> Result<Self, NoticeError> {
        let text = text.trim();

        let whole = if text.contains("://") {
            text.to_owned()
        } else {
            format!("https://{text}")
        };
        let uri = Some(whole)
            .filter(|whole| whole.len() <= LONGEST)
            .and_then(|whole| whole.parse::<Uri>().ok())
            .ok_or(NoticeError::UnfitAddress)?;

        let is_encrypted = match uri.scheme_str() {
            Some("https") => true,
            Some("http") => false,
            _ => return Err(NoticeError::UnfitAddress),
        };
        let authority = uri.authority().ok_or(NoticeError::UnfitAddress)?;

        if authority.as_str().contains('@') {
            return Err(NoticeError::CredentialsInAddress);
        }

        let host = authority
            .host()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .to_ascii_lowercase();
        let usual = if is_encrypted { HTTPS } else { HTTP };
        let after_host = authority.as_str().strip_prefix(authority.host());

        let port = match after_host.map(|rest| rest.strip_prefix(':').unwrap_or(rest)) {
            Some("") => usual,
            Some(port) => port
                .parse::<NonZeroU16>()
                .map_err(|_| NoticeError::UnfitAddress)?
                .get(),
            None => return Err(NoticeError::UnfitAddress),
        };

        if host.is_empty() {
            return Err(NoticeError::UnfitAddress);
        }

        if !is_encrypted
            && host
                .parse::<IpAddr>()
                .is_ok_and(|address| !is_at_home(address))
        {
            return Err(NoticeError::NotEncryptedOutsideHome { host });
        }

        Ok(Self {
            origin: Origin {
                is_encrypted,
                host,
                port,
            },
            path: uri
                .path_and_query()
                .map_or_else(|| "/".to_owned(), ToString::to_string),
        })
    }

    pub fn of_a_server(text: &str) -> Result<Self, NoticeError> {
        let address = Self::read(text)?;

        if address.path == "/" {
            Ok(address)
        } else {
            Err(NoticeError::MoreThanAServer)
        }
    }

    pub fn origin(&self) -> &Origin {
        &self.origin
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn whole(&self) -> String {
        format!("{}{}", self.origin, self.path)
    }
}

impl Debug for Address {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "Address({})", self.origin)
    }
}

impl TryFrom<String> for Address {
    type Error = NoticeError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        Self::read(&text)
    }
}

impl From<Address> for String {
    fn from(address: Address) -> Self {
        address.whole()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Result<String, NoticeError> {
        Address::read(text).map(|address| address.whole())
    }

    #[test]
    fn an_address_is_read_as_people_type_it() {
        for (typed, whole) in [
            ("ntfy.example.com", "https://ntfy.example.com/"),
            (" https://NTFY.sh ", "https://ntfy.sh/"),
            ("http://192.168.1.9:8080/", "http://192.168.1.9:8080/"),
            ("http://[fd00::9]/hook?a=b", "http://[fd00::9]/hook?a=b"),
            ("https://hook.lan:443/x", "https://hook.lan/x"),
        ] {
            assert_eq!(read(typed).unwrap(), whole, "{typed}");
        }
    }

    #[test]
    fn what_is_no_address_is_refused_without_being_repeated() {
        for typed in [
            "",
            "https://",
            "ftp://hidden.example",
            "https://hidden.example/a b",
            "https://hidden.example\r\nx: y",
            "https://hidden.example:0",
            "https://hidden.example:99999",
            "https://user:hidden@example.com/",
        ] {
            let refusal = read(typed).unwrap_err().to_string();

            assert!(!refusal.contains("hidden"), "{typed}: {refusal}");
        }
    }

    #[test]
    fn an_address_on_the_internet_has_to_be_encrypted() {
        assert!(matches!(
            read("http://1.1.1.1/"),
            Err(NoticeError::NotEncryptedOutsideHome { .. })
        ));
        assert!(read("https://1.1.1.1/").is_ok());
        assert!(read("http://ntfy.lan/").is_ok());
    }

    #[test]
    fn only_where_an_address_leads_is_printed() {
        let address = Address::read("https://hook.example/very/secret?key=1").unwrap();

        assert_eq!(format!("{address:?}"), "Address(https://hook.example)");
    }
}
