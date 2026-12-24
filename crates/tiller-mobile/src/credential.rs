use std::sync::Arc;

use tiller_client::Credential;

use crate::MobileError;

#[derive(Clone, Debug, uniffi::Object)]
pub struct PrinterCredential(pub(crate) Credential);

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
}
