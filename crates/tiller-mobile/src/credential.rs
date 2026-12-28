use std::{fmt, sync::Arc};

use tiller_client::{CloudflarePass, Credential};

use crate::MobileError;

#[derive(Clone, Debug, uniffi::Object)]
pub struct PrinterCredential(pub(crate) Credential);

#[derive(Clone, uniffi::Object)]
pub struct PrinterPass(pub(crate) CloudflarePass);

#[derive(Clone, PartialEq, Eq, uniffi::Record)]
pub struct PrinterHeader {
    pub name: String,
    pub value: String,
}

impl fmt::Debug for PrinterHeader {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PrinterHeader")
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

impl fmt::Debug for PrinterPass {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("PrinterPass")
            .finish_non_exhaustive()
    }
}

#[uniffi::export]
impl PrinterPass {
    #[uniffi::constructor]
    pub fn from_what_was_kept(text: String) -> Result<Arc<Self>, MobileError> {
        CloudflarePass::from_what_was_kept(&text)
            .map(|pass| Arc::new(Self(pass)))
            .ok_or(MobileError::SignInNotUnderstood)
    }

    pub fn to_be_kept(&self) -> Option<String> {
        self.0.to_be_kept()
    }
}

#[uniffi::export]
impl PrinterCredential {
    #[uniffi::constructor]
    pub fn api_key(key: String) -> Result<Arc<Self>, MobileError> {
        written(&key).map(|key| Arc::new(Self(Credential::ApiKey(key))))
    }

    #[uniffi::constructor]
    pub fn access_token(token: String) -> Result<Arc<Self>, MobileError> {
        written(&token).map(|token| Arc::new(Self(Credential::AccessToken(token))))
    }

    #[uniffi::constructor]
    pub fn from_what_was_kept(text: String) -> Result<Arc<Self>, MobileError> {
        Credential::from_what_was_kept(&text)
            .map(|credential| Arc::new(Self(credential)))
            .ok_or(MobileError::SignInNotUnderstood)
    }
}

fn written(secret: &str) -> Result<String, MobileError> {
    match secret.trim() {
        "" => Err(MobileError::EmptyCredential),
        secret => Ok(secret.to_owned()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_credential_is_never_printed_and_never_empty() {
        let key = PrinterCredential::api_key(" hunter2\n".to_owned()).unwrap();

        assert_eq!(key.0, Credential::ApiKey("hunter2".to_owned()));
        assert!(!format!("{key:?}").contains("hunter2"));
        assert!(matches!(
            PrinterCredential::access_token(" ".to_owned()),
            Err(MobileError::EmptyCredential)
        ));
    }

    #[test]
    fn a_pass_round_trips_and_never_prints_its_secrets() {
        let kept = r#"{"token":"oauth:hunter2","renewal":{"token":"again-hunter2","client":"c","endpoint":"https://example.com/token","resource":"https://printer.example.com"}}"#;
        let pass = PrinterPass::from_what_was_kept(kept.to_owned()).unwrap();

        assert!(!format!("{pass:?}").contains("hunter2"));
        assert_eq!(
            PrinterPass::from_what_was_kept(pass.to_be_kept().unwrap())
                .unwrap()
                .to_be_kept(),
            pass.to_be_kept()
        );
        assert!(matches!(
            PrinterPass::from_what_was_kept("not json".to_owned()),
            Err(MobileError::SignInNotUnderstood)
        ));
    }

    #[test]
    fn a_header_never_prints_its_value() {
        let header = PrinterHeader {
            name: "Authorization".to_owned(),
            value: "Bearer oauth:hunter2".to_owned(),
        };

        let printed = format!("{header:?}");

        assert!(printed.contains("Authorization"));
        assert!(!printed.contains("hunter2"));
    }
}
