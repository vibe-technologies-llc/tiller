use std::{mem, time::Duration};

use tiller_protocol::{
    ErrorCode, RpcError, Secret,
    calls::access::{LogIn, LogOut, LoggedIn, RefreshToken, TokenRefreshed},
};

use super::{Heard, LONGEST_STEP, Phase, Session, pending::Step};
use crate::{Credential, Rejection, SessionError, Topic};

pub const UNAUTHORIZED: ErrorCode = ErrorCode(401);
const HAS_NO_USERS: &str = "this server has no users";

#[derive(Default)]
pub struct Introduction {
    credential: Option<Credential>,
    rejection: Option<Rejection>,
    stage: Stage,
    waits_to_be_asked: bool,
    source: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    #[default]
    ToCome,
    UnderWay,
    Over {
        is_known: bool,
    },
}

impl Introduction {
    pub fn with(credential: Option<Credential>) -> Self {
        Self {
            credential,
            ..Self::default()
        }
    }

    pub fn start_over(&mut self) {
        self.stage = Stage::ToCome;
        self.waits_to_be_asked = false;
    }

    pub fn waits_to_be_asked(&mut self) {
        self.waits_to_be_asked = self.credential.is_some();
    }

    pub fn is_asked(&mut self) -> bool {
        mem::take(&mut self.waits_to_be_asked) && self.credential.is_some()
    }

    pub fn is_under_way(&self) -> bool {
        self.stage == Stage::UnderWay
    }

    pub fn has_ended(&mut self) {
        if self.is_under_way() {
            self.stage = Stage::Over { is_known: false };
        }
    }

    pub fn was_not_enough(&mut self) {
        self.stage = Stage::Over { is_known: false };
    }

    fn is_worth_repeating(&self) -> bool {
        self.credential.is_some() && self.stage != Stage::Over { is_known: true }
    }

    fn reject(&mut self) {
        self.rejection = match self.credential.take() {
            Some(Credential::ApiKey(_)) => Some(Rejection::ApiKey),

            Some(Credential::AccessToken(_) | Credential::RefreshToken { .. }) => {
                Some(Rejection::SignIn)
            }

            Some(Credential::Password { .. }) | None => self.rejection.take(),
        };
    }
}

impl Session {
    pub(super) fn take_renewed_key(&mut self, key: &Secret) {
        if let Some(Credential::ApiKey(held)) = &mut self.introduction.credential {
            key.reveal().clone_into(held);
            self.changes.note(Topic::ApiKey);
        }
    }

    pub fn credential(&self) -> Option<&Credential> {
        self.introduction.credential.as_ref()
    }

    pub fn has_shown_its_key(&self) -> bool {
        self.credential().is_some() && !self.introduction.waits_to_be_asked
    }

    pub fn needs_a_token(&self) -> bool {
        self.credential().is_some()
    }

    pub fn rejection(&self) -> Option<&Rejection> {
        self.introduction.rejection.as_ref()
    }

    pub fn signed_in_as(&self) -> Option<&str> {
        match self.credential() {
            Some(Credential::RefreshToken { username, .. }) => Some(username),
            Some(_) | None => None,
        }
    }

    pub fn wants_a_key(&self) -> bool {
        self.phase == Phase::Refused
            && self.credential().is_none()
            && self.refusal.as_ref().is_some_and(is_about_who_we_are)
    }

    pub(crate) fn asks_for_a_key_all_of_a_sudden(&self) -> bool {
        self.expects_no_key && self.rejection().is_none() && self.wants_a_key()
    }

    pub fn sign_in(&mut self, now: Duration, credential: Credential) {
        self.sign_in_at(now, credential, None);
    }

    pub fn sign_in_at(&mut self, now: Duration, credential: Credential, source: Option<String>) {
        self.now = now;
        self.introduction = Introduction {
            source,
            ..Introduction::with(Some(credential))
        };
        self.introduce_again();
    }

    pub fn forget_credential(&mut self, now: Duration) {
        self.now = now;
        self.introduction = Introduction::default();
        self.introduce_again();
    }

    pub fn sign_out(&mut self, now: Duration) -> Result<(), SessionError> {
        if self.signed_in_as().is_none() {
            self.forget_credential(now);
            return Ok(());
        }

        self.now = now;
        self.introduction = Introduction::default();

        if self.phase == Phase::Offline {
            return Err(SessionError::NotConnected);
        }

        self.enter(Phase::Opening);
        self.pending.forget_own();
        self.introduction.stage = Stage::UnderWay;
        self.ask(&LogOut {}, Step::LogOut);

        Ok(())
    }

    pub(super) fn introduce(&mut self) {
        self.introduction.stage = Stage::UnderWay;
        self.retry = Some(self.retry_after(LONGEST_STEP));

        if self.introduction.waits_to_be_asked {
            self.identify(None, None);
            return;
        }

        match self.introduction.credential.clone() {
            Some(Credential::Password { username, password }) => {
                let login = LogIn {
                    username,
                    password: Secret::new(password),
                    source: self.introduction.source.clone(),
                };

                self.introduction.credential = None;
                self.ask(&login, Step::LogIn);
            }

            Some(Credential::RefreshToken { token, .. }) => {
                let renewal = RefreshToken {
                    refresh_token: Secret::new(token),
                };

                self.ask(&renewal, Step::Renew);
            }

            Some(Credential::AccessToken(token)) => self.identify(Some(Secret::new(token)), None),
            Some(Credential::ApiKey(key)) => self.identify(None, Some(Secret::new(key))),
            None => self.identify(None, None),
        }
    }

    pub(super) fn look_again(&mut self) {
        if self.phase == Phase::Refused && self.introduction.is_worth_repeating() {
            self.introduce();
        } else {
            self.look_for_klipper();
        }
    }

    pub(super) fn took_the_login(&mut self, heard: Heard<LoggedIn>) {
        let words = match heard {
            Heard::Told(LoggedIn {
                username,
                token,
                refresh_token,
                ..
            }) => {
                self.introduction.credential = Some(Credential::RefreshToken {
                    username,
                    token: refresh_token.reveal().to_owned(),
                });
                self.identify(Some(token), None);
                return;
            }

            Heard::Refused(refusal) => refusal.message,
            Heard::NotServed => HAS_NO_USERS.to_owned(),
        };

        self.introduction.rejection = Some(Rejection::Password { words });
        self.identify(None, None);
    }

    pub(super) fn took_a_new_token(&mut self, heard: Heard<TokenRefreshed>) {
        let token = match heard {
            Heard::Told(renewed) => Some(renewed.token),

            Heard::Refused(refusal) if is_about_who_we_are(&refusal) => {
                self.introduction.reject();
                None
            }

            Heard::Refused(_) | Heard::NotServed => None,
        };

        self.identify(token, None);
    }

    pub(super) fn took_the_introduction(&mut self, shows_a_key: bool, refusal: Option<&RpcError>) {
        if shows_a_key && refusal.is_some_and(is_about_who_we_are) {
            self.introduction.reject();
            self.identify(None, None);
            return;
        }

        self.introduction.stage = Stage::Over {
            is_known: shows_a_key,
        };
        self.look_for_klipper();
    }

    pub(super) fn somebody_was_signed_out(&mut self, username: &str) {
        if self.signed_in_as() == Some(username) {
            self.introduction.reject();
            self.introduce_again();
        }
    }

    fn introduce_again(&mut self) {
        if self.phase != Phase::Offline {
            self.enter(Phase::Opening);
            self.pending.forget_own();
            self.introduce();
        }
    }

    fn identify(&mut self, access_token: Option<Secret>, api_key: Option<Secret>) {
        let shows_a_key = access_token.is_some() || api_key.is_some();
        let introduction = self.options.identify(access_token, api_key);

        self.ask(&introduction, Step::Identify { shows_a_key });
    }
}

pub fn is_about_who_we_are(refusal: &RpcError) -> bool {
    [ErrorCode::INVALID_PARAMS, UNAUTHORIZED].contains(&refusal.code)
}
