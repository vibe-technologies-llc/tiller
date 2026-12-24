use std::fmt::Write as _;

use sha2::{Digest as _, Sha256};

const SCHEME: &str = "digest ";
const ALGORITHM: &str = "SHA-256";
const PROTECTS_THE_REQUEST: &str = "auth";
const FIRST_USE_OF_THE_NONCE: &str = "00000001";

#[derive(Debug, PartialEq, Eq)]
pub struct Challenge {
    realm: String,
    nonce: String,
}

pub struct Proof<'a> {
    pub user: &'a str,
    pub password: &'a str,
    pub method: &'a str,
    pub uri: &'a str,
    pub salt: &'a str,
}

impl Challenge {
    pub fn read(header: &str) -> Option<Self> {
        let scheme = header.get(..SCHEME.len())?;

        if !scheme.eq_ignore_ascii_case(SCHEME) {
            return None;
        }

        let fields = fields_of(&header[SCHEME.len()..]);
        let field = |wanted: &str| {
            fields
                .iter()
                .find(|(name, _)| name.eq_ignore_ascii_case(wanted))
                .map(|(_, value)| value.clone())
        };
        let is_plain = |text: &String| {
            text.chars()
                .all(|sign| sign == ' ' || sign.is_ascii_graphic() && !"\"\\".contains(sign))
        };

        let speaks_our_algorithm = field("algorithm")?.eq_ignore_ascii_case(ALGORITHM);
        let protects_the_request = field("qop")?
            .split(',')
            .any(|offered| offered.trim() == PROTECTS_THE_REQUEST);

        if !speaks_our_algorithm || !protects_the_request {
            return None;
        }

        Some(Self {
            realm: field("realm").filter(is_plain)?,
            nonce: field("nonce").filter(is_plain)?,
        })
    }

    pub fn answer(&self, proof: &Proof<'_>) -> String {
        let Self { realm, nonce } = self;
        let Proof {
            user,
            password,
            method,
            uri,
            salt,
        } = proof;

        let who = hash(&format!("{user}:{realm}:{password}"));
        let what = hash(&format!("{method}:{uri}"));
        let response = hash(&format!(
            "{who}:{nonce}:{FIRST_USE_OF_THE_NONCE}:{salt}:{PROTECTS_THE_REQUEST}:{what}"
        ));

        format!(
            "Digest username=\"{user}\", realm=\"{realm}\", nonce=\"{nonce}\", uri=\"{uri}\", \
             algorithm={ALGORITHM}, qop={PROTECTS_THE_REQUEST}, nc={FIRST_USE_OF_THE_NONCE}, \
             cnonce=\"{salt}\", response=\"{response}\""
        )
    }
}

fn fields_of(text: &str) -> Vec<(String, String)> {
    let mut is_quoted = false;

    text.split(|sign| {
        is_quoted ^= sign == '"';
        sign == ',' && !is_quoted
    })
    .filter_map(|field| field.split_once('='))
    .map(|(name, value)| {
        (
            name.trim().to_owned(),
            value.trim().trim_matches('"').to_owned(),
        )
    })
    .collect()
}

fn hash(text: &str) -> String {
    Sha256::digest(text)
        .iter()
        .fold(String::new(), |mut hex, byte| {
            let _ = write!(hex, "{byte:02x}");
            hex
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const OF_THE_RFC: &str = "Digest realm=\"http-auth@example.org\", qop=\"auth, auth-int\", \
        algorithm=SHA-256, nonce=\"7ypf/xlj9XXwfDPEoM4URrv/xwf94BcCAzFZH4GiTo0v\", \
        opaque=\"FQhe/qaU925kfnzjCev0ciny7QMkPqMAFRtzCUYo5tdS\"";

    #[test]
    fn a_login_is_proved_as_the_example_of_rfc_7616_does() {
        let answer = Challenge::read(OF_THE_RFC).unwrap().answer(&Proof {
            user: "Mufasa",
            password: "Circle of Life",
            method: "GET",
            uri: "/dir/index.html",
            salt: "f2/wE4q74E6zIJEtWaHKaf5wv/H5QzzpXusqGemxURZJ",
        });

        assert!(
            answer.contains(
                "response=\"753927fa0e85d155564e2e272a28d1802ca10daf4496794697cf8db5856cb6c1\""
            ),
            "{answer}"
        );
        assert!(!answer.contains("Circle"));
    }

    #[test]
    fn what_we_cannot_answer_is_no_challenge() {
        for header in [
            "",
            "Basic realm=\"a\"",
            "Digest realm=\"a\", nonce=\"b\", qop=\"auth\", algorithm=MD5",
            "Digest realm=\"a\", nonce=\"b\", algorithm=SHA-256",
            "Digest nonce=\"b\", qop=\"auth\", algorithm=SHA-256",
            "Digest realm=\"a\u{e4}\", nonce=\"b\", qop=\"auth\", algorithm=SHA-256",
        ] {
            assert_eq!(Challenge::read(header), None, "{header}");
        }
    }
}
