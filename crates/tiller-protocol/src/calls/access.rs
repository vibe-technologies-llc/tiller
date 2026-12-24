use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use serde::{Deserialize, Serialize};

use crate::{Call, Secret};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Username {
    pub username: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AccessAction {
    UserLoggedIn,
    UserLoggedOut,
    UserCreated,
    UserDeleted,
    UserPasswordReset,
    UserJwtRefresh,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct UserChanged {
    pub username: String,
    pub action: AccessAction,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LogIn {
    pub username: String,
    pub password: Secret,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct LoggedIn {
    pub username: String,
    pub token: Secret,
    pub refresh_token: Secret,
    pub action: AccessAction,
    pub source: String,
}

impl Call for LogIn {
    const METHOD: &'static str = "access.login";

    type Reply = LoggedIn;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct LogOut {}

impl Call for LogOut {
    const METHOD: &'static str = "access.logout";

    type Reply = UserChanged;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct GetUser {}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub struct UserInfo {
    pub username: String,
    pub source: String,
    pub created_on: Option<f64>,
}

impl Call for GetUser {
    const METHOD: &'static str = "access.get_user";

    type Reply = UserInfo;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct CreateUser {
    pub username: String,
    pub password: Secret,
}

impl Call for CreateUser {
    const METHOD: &'static str = "access.post_user";

    type Reply = LoggedIn;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct DeleteUser {
    pub username: String,
}

impl Call for DeleteUser {
    const METHOD: &'static str = "access.delete_user";

    type Reply = UserChanged;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct ListUsers {}

#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub struct Users {
    pub users: Vec<UserInfo>,
}

impl Call for ListUsers {
    const METHOD: &'static str = "access.users.list";

    type Reply = Users;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ResetPassword {
    pub password: Secret,
    pub new_password: Secret,
}

impl Call for ResetPassword {
    const METHOD: &'static str = "access.user.password";

    type Reply = UserChanged;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct RefreshToken {
    pub refresh_token: Secret,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct TokenRefreshed {
    pub username: String,
    pub token: Secret,
    pub source: String,
    pub action: AccessAction,
}

impl Call for RefreshToken {
    const METHOD: &'static str = "access.refresh_jwt";

    type Reply = TokenRefreshed;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct GetOneShotToken {}

impl Call for GetOneShotToken {
    const METHOD: &'static str = "access.oneshot_token";

    type Reply = Secret;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct GetAccessInfo {}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct AccessInfo {
    pub default_source: String,
    pub available_sources: Vec<String>,
    #[serde(default)]
    pub login_required: bool,
    #[serde(default)]
    pub trusted: bool,
}

impl Call for GetAccessInfo {
    const METHOD: &'static str = "access.info";

    type Reply = AccessInfo;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct GetApiKey {}

impl Call for GetApiKey {
    const METHOD: &'static str = "access.get_api_key";

    type Reply = Secret;
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
pub struct RenewApiKey {}

impl Call for RenewApiKey {
    const METHOD: &'static str = "access.post_api_key";

    type Reply = Secret;
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ProveIdentity {
    pub challenge: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct PrinterProof {
    pub public_key: String,
    pub signature: String,
}

impl Call for ProveIdentity {
    const METHOD: &'static str = "tiller.access.prove_identity";

    type Reply = PrinterProof;
}

impl ProveIdentity {
    pub fn new(number: [u8; 32]) -> Self {
        Self {
            challenge: BASE64_URL_SAFE_NO_PAD.encode(number),
        }
    }

    pub fn message(&self) -> Option<Vec<u8>> {
        const LABEL: &[u8] = b"tiller printer proof v1\0";

        if self.challenge.len() != 43 {
            return None;
        }

        let number: [u8; 32] = BASE64_URL_SAFE_NO_PAD
            .decode(&self.challenge)
            .ok()?
            .try_into()
            .ok()?;

        Some([LABEL, &number].concat())
    }
}
