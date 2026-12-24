mod attempts;
mod broker_rights;
mod camera_token;
mod error;
mod moment;
mod one_shot;
mod passwords;
mod proof;
pub mod random;
mod roster;
mod tokens;
mod visitor;

use std::{
    net::SocketAddr,
    time::{Duration, SystemTime},
};

use axum::http::HeaderMap;
use parking_lot::{Mutex, RwLock};
use tiller_config::AccessSection;
use tiller_protocol::{
    Call as _, Secret,
    calls::{
        access::{AccessInfo, GetAccessInfo, LogIn, ProveIdentity, RefreshToken, UserInfo},
        printer::EmergencyStop,
        server::Identify,
    },
};
use tiller_store::{Store, User};
use tokio::sync::watch;

pub(crate) use self::broker_rights::BrokerRights;
use self::{
    attempts::Attempts,
    one_shot::OneShotTokens,
    passwords::{Line, Passwords},
    roster::Roster,
    tokens::{Signer, TokenKind},
    visitor::{Credentials, Guest, Pass, whereabouts},
};
pub use self::{
    camera_token::{CameraPass, CameraSeen, TokenWritten},
    error::{AccessError, Refusal},
    moment::Moment,
    visitor::Visitor,
};
use crate::{ApiError, Limits, ServerError, cloudflare::Voucher};

pub const SOURCE: &str = "moonraker";
const CLOUDFLARE: &str = "cloudflare";

const OPEN_TO_ALL: [&str; 5] = [
    ProveIdentity::METHOD,
    GetAccessInfo::METHOD,
    Identify::METHOD,
    LogIn::METHOD,
    RefreshToken::METHOD,
];

const TRUSTED_USER: &str = "_TRUSTED_USER_";
const API_KEY_USER: &str = "_API_KEY_USER_";
const BROKER_USER: &str = "_MQTT_USER_";

const LONGEST_NAME: usize = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Purpose<'a> {
    Connect,
    Bridge,
    Identify,
    Listen,
    Call(&'a str),
}

#[derive(Debug)]
pub struct Session {
    pub username: String,
    pub access_token: Secret,
    pub refresh_token: Secret,
    pass: Pass,
}

pub struct Verified {
    name: String,
    password_hash: String,
}

pub struct Access {
    rules: AccessSection,
    roster: RwLock<Roster>,
    one_shot_tokens: Mutex<OneShotTokens>,
    attempts: Mutex<Attempts>,
    identity: proof::Identity,
    passwords: Passwords,
    camera_tokens_last: Duration,
    ended: watch::Sender<()>,
}

impl Access {
    pub(crate) fn open(
        rules: AccessSection,
        store: &Store,
        limits: &Limits,
    ) -> Result<Self, ServerError> {
        let api_key = if let Some(key) = store.api_key()? {
            key
        } else {
            let key = random::hex_key().map_err(ServerError::Randomness)?;

            store.put_api_key(&key)?;
            key
        };

        Ok(Self {
            rules,
            roster: RwLock::new(Roster::read(store, Secret::new(api_key), 0)?),
            one_shot_tokens: Mutex::new(OneShotTokens::new(limits.one_shot_tokens)),
            attempts: Mutex::default(),
            identity: proof::Identity::default(),
            passwords: Passwords::new(limits.hashing_per_line, limits.strangers_signing_in),
            camera_tokens_last: limits.camera_addresses_last,
            ended: watch::Sender::default(),
        })
    }

    pub fn visitor(
        &self,
        peer: SocketAddr,
        headers: &HeaderMap,
        query: &str,
        voucher: Option<Voucher>,
        now: Moment,
    ) -> Visitor {
        let whereabouts = whereabouts(peer, headers, &self.rules.trusted_proxies);
        let mut visitor = Visitor::a_stranger(whereabouts, voucher, headers);

        visitor.standing = self.judge(&visitor, &Credentials::sent_with(headers, query), now);
        visitor
    }

    pub(crate) fn visitor_over_a_broker(&self, rights: BrokerRights) -> Visitor {
        Visitor::over_a_broker(rights, self.roster.read().restores())
    }

    pub fn introduce(
        &self,
        visitor: &Visitor,
        access_token: Option<Secret>,
        api_key: Option<Secret>,
        now: Moment,
    ) -> Visitor {
        let credentials = Credentials::introduced_with(access_token, api_key);

        if credentials.are_none() {
            return visitor.clone();
        }

        Visitor {
            standing: self.judge(visitor, &credentials, now),
            ..visitor.clone()
        }
    }

    pub fn admit(&self, visitor: &Visitor, purpose: Purpose<'_>) -> Result<(), AccessError> {
        if let Ok(Pass {
            guest: Guest::Broker(rights),
            ..
        }) = &visitor.standing
        {
            return self.admit_a_broker(rights, purpose);
        }

        let needs_nobody_to_be_known = match purpose {
            Purpose::Connect => true,
            Purpose::Call(EmergencyStop::METHOD) => self.without_a_credential(visitor).is_ok(),
            Purpose::Call(method) => OPEN_TO_ALL.contains(&method),
            Purpose::Bridge | Purpose::Identify | Purpose::Listen => false,
        };

        if needs_nobody_to_be_known || self.still_holds(visitor, visitor.pass()?) {
            Ok(())
        } else {
            Err(Refusal::Unknown.into())
        }
    }

    fn admit_a_broker(
        &self,
        rights: &BrokerRights,
        purpose: Purpose<'_>,
    ) -> Result<(), AccessError> {
        let Purpose::Call(method) = purpose else {
            return Err(Refusal::Unknown.into());
        };

        if !rights.include(method) {
            return Err(AccessError::NotOverABroker(method.to_owned()));
        }

        if method == EmergencyStop::METHOD || self.acts_for_somebody(rights) {
            Ok(())
        } else {
            Err(Refusal::Unknown.into())
        }
    }

    fn acts_for_somebody(&self, rights: &BrokerRights) -> bool {
        rights.user().is_none_or(|name| self.has_user(name))
    }

    pub(crate) fn has_user(&self, name: &str) -> bool {
        self.roster.read().find(name).is_some()
    }

    pub async fn no_longer_admits(&self, visitor: &Visitor, purpose: Purpose<'_>) {
        let mut ended = self.ended.subscribe();

        while self.admit(visitor, purpose).is_ok() {
            tokio::select! {
                _ = ended.changed() => {}
                () = visitor.voucher_runs_out() => return,
            }
        }
    }

    pub fn is_trusted(&self, visitor: &Visitor) -> bool {
        visitor.whereabouts.is_the_callers_own
            && self
                .rules
                .trusted_networks
                .iter()
                .any(|network| network.contains(visitor.address()))
    }

    pub fn info_for(&self, visitor: &Visitor) -> AccessInfo {
        let is_vouched_for = visitor.voucher.is_some();

        AccessInfo {
            default_source: SOURCE.to_owned(),
            available_sources: vec![SOURCE.to_owned()],
            login_required: self.needs_a_login() && !is_vouched_for,
            trusted: self.is_trusted(visitor) || is_vouched_for,
        }
    }

    pub fn needs_a_login(&self) -> bool {
        self.rules.force_logins && !self.roster.read().is_empty()
    }

    pub fn users(&self) -> Vec<UserInfo> {
        self.roster
            .read()
            .accounts()
            .map(|account| described(&account.user))
            .collect()
    }

    pub fn user_behind(&self, visitor: &Visitor) -> Result<UserInfo, AccessError> {
        let pass = visitor.pass()?;

        let not_ours = |name: &str, source: &str| UserInfo {
            username: name.to_owned(),
            source: source.to_owned(),
            created_on: None,
        };

        match &pass.guest {
            Guest::Trusted => Ok(not_ours(TRUSTED_USER, SOURCE)),
            Guest::KeyHolder(_) => Ok(not_ours(API_KEY_USER, SOURCE)),
            Guest::Vouched(voucher) => Ok(not_ours(voucher.name(), CLOUDFLARE)),

            Guest::Broker(rights) => match rights.user() {
                Some(name) => self.account_of(name),
                None => Ok(not_ours(BROKER_USER, SOURCE)),
            },

            Guest::User { name, .. } => self.account_of(name),
        }
    }

    fn account_of(&self, name: &str) -> Result<UserInfo, AccessError> {
        self.roster
            .read()
            .find(name)
            .map(|account| described(&account.user))
            .ok_or(AccessError::Refused(Refusal::Unknown))
    }

    pub fn name_of(&self, visitor: &Visitor) -> Result<String, AccessError> {
        match &visitor.pass()?.guest {
            Guest::Trusted | Guest::KeyHolder(_) | Guest::Broker(_) => {
                Err(AccessError::NobodySignedIn)
            }

            Guest::Vouched(_) => Err(AccessError::SignedInAtCloudflare),
            Guest::User { .. } => Ok(self.user_behind(visitor)?.username),
        }
    }

    pub fn api_key(&self) -> Secret {
        self.roster.read().api_key().clone()
    }

    pub fn issue_one_shot_token(
        &self,
        visitor: &Visitor,
        now: Moment,
    ) -> Result<Secret, AccessError> {
        let pass = visitor.pass()?.clone();

        self.one_shot_tokens
            .lock()
            .issue(pass, visitor.address(), now.steady)
    }

    pub fn needs_camera_tokens(&self, visitor: &Visitor) -> bool {
        self.key_for_camera_tokens(visitor).is_some()
    }

    pub fn camera_token(
        &self,
        visitor: &Visitor,
        camera: CameraSeen<'_>,
        now: SystemTime,
    ) -> Option<Secret> {
        let key_id = self.key_for_camera_tokens(visitor)?;
        let roster = self.roster.read();

        let signer = roster.signer_with(key_id)?;

        Some(camera_token::issue(
            signer,
            camera,
            now,
            self.camera_tokens_last,
        ))
    }

    pub(crate) fn playlist_signer(
        &self,
        pass: &CameraPass,
    ) -> Option<impl Fn(CameraSeen<'_>) -> Secret + use<>> {
        if pass.resource != Some(crate::cameras::playlist::Resource::Playlist) {
            return None;
        }

        let signer = self.roster.read().signer_with(&pass.key_id)?.clone();
        let end = pass.end;

        Some(move |camera: CameraSeen<'_>| camera_token::issue_until(&signer, camera, end))
    }

    pub fn whose_camera_token(&self, token: &Secret) -> TokenWritten {
        match camera_token::Parts::of(token) {
            Some(parts) if self.roster.read().signer_with(parts.key_id).is_some() => {
                TokenWritten::ByOurKey
            }

            Some(_) => TokenWritten::LikeOurs,
            None => TokenWritten::BySomebodyElse,
        }
    }

    pub fn camera_pass(
        &self,
        token: &Secret,
        camera: CameraSeen<'_>,
        now: Moment,
    ) -> Option<CameraPass> {
        let roster = self.roster.read();

        camera_token::pass_for(token, camera, now, |key_id| roster.signer_with(key_id))
    }

    pub async fn no_longer_honours(&self, pass: &CameraPass, visitor: &Visitor) {
        let mut ended = self.ended.subscribe();

        while self.roster.read().signer_with(&pass.key_id).is_some() {
            tokio::select! {
                _ = ended.changed() => {}
                () = pass.runs_out() => return,
                () = visitor.voucher_runs_out() => return,
            }
        }
    }

    pub fn refresh(
        &self,
        refresh_token: &Secret,
        now: Moment,
    ) -> Result<(String, Secret), AccessError> {
        let roster = self.roster.read();

        let name = tokens::user_of(refresh_token, TokenKind::Refresh, now.clock, |name| {
            roster.signer_of(name)
        })
        .ok_or(AccessError::InvalidRefreshToken)?;

        let signer = roster
            .signer_of(&name)
            .ok_or(AccessError::InvalidRefreshToken)?;
        let token = signer.token(&name, TokenKind::Access, now.clock);

        Ok((name, token))
    }

    pub async fn verify(
        &self,
        visitor: &Visitor,
        name: String,
        password: Secret,
        now: Moment,
    ) -> Result<Verified, AccessError> {
        let address = visitor.address();

        self.attempts
            .lock()
            .begin(address, now.steady)
            .map_err(|left| AccessError::SlowDown {
                seconds: left.as_millis().div_ceil(1000),
            })?;

        let password_hash = self
            .roster
            .read()
            .find(&name)
            .map(|account| account.user.password_hash.clone());

        let matches = self
            .passwords
            .matches(self.line_of(visitor), password, password_hash.clone())
            .await?;

        let Some(password_hash) = password_hash.filter(|_| matches) else {
            tracing::warn!(%address, "somebody gave a wrong password");

            return Err(AccessError::WrongCredentials);
        };

        self.attempts.lock().succeeded(address);

        Ok(Verified {
            name,
            password_hash,
        })
    }

    pub async fn hash(&self, visitor: &Visitor, password: Secret) -> Result<String, AccessError> {
        self.passwords.hash(self.line_of(visitor), password).await
    }

    pub fn sign_in(
        &self,
        store: &mut Store,
        verified: &Verified,
        now: SystemTime,
    ) -> Result<Session, ApiError> {
        let mut user = self.unchanged_since(verified)?;

        if user.signing_key.is_none() {
            user.signing_key = Some(Signer::make()?);
            self.keep(store, user)?;
        }

        self.session_of(&verified.name, now)
    }

    pub fn may_be_created(&self, name: &str) -> Result<(), AccessError> {
        if name.trim().is_empty() || name.len() > LONGEST_NAME || name.contains(char::is_control) {
            return Err(AccessError::UnfitUsername {
                longest: LONGEST_NAME,
            });
        }

        if is_reserved(name) {
            return Err(AccessError::ReservedUser(name.to_owned()));
        }

        match self.roster.read().find(name) {
            Some(_) => Err(AccessError::UserExists(name.to_owned())),
            None => Ok(()),
        }
    }

    pub fn create(
        &self,
        store: &mut Store,
        name: &str,
        password_hash: String,
        now: SystemTime,
    ) -> Result<Session, ApiError> {
        self.may_be_created(name)?;
        self.keep(
            store,
            User {
                name: name.to_owned(),
                password_hash,
                created_on: now
                    .duration_since(SystemTime::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs_f64(),
                signing_key: Some(Signer::make()?),
            },
        )?;

        self.session_of(name, now)
    }

    pub fn change_password(
        &self,
        store: &mut Store,
        verified: &Verified,
        password_hash: String,
    ) -> Result<(), ApiError> {
        let user = self.unchanged_since(verified)?;

        self.keep(
            store,
            User {
                password_hash,
                ..user
            },
        )
    }

    pub fn sign_out(
        &self,
        store: &mut Store,
        name: &str,
        tell: impl FnOnce(),
    ) -> Result<(), ApiError> {
        let mut user = self.stored(name)?;

        user.signing_key = None;
        store.put_user(&user)?;
        tell();
        self.roster.write().put(user);
        self.ended.send_replace(());

        Ok(())
    }

    pub fn delete(
        &self,
        store: &mut Store,
        name: &str,
        tell: impl FnOnce(),
    ) -> Result<(), ApiError> {
        if is_reserved(name) {
            return Err(AccessError::ReservedUser(name.to_owned()).into());
        }

        self.stored(name)?;
        store.remove_user(name)?;
        tell();
        self.roster.write().remove(name);
        self.ended.send_replace(());

        Ok(())
    }

    pub fn renew_api_key(&self, store: &mut Store) -> Result<Secret, ApiError> {
        let key = random::hex_key().map_err(AccessError::from)?;

        store.put_api_key(&key)?;
        self.roster.write().renew_api_key(Secret::new(&key));

        Ok(Secret::new(key))
    }

    pub fn follow_a_restore(&self, store: &mut Store) -> Result<(), ApiError> {
        let restores = self.roster.read().restores() + 1;
        let api_key = store.api_key()?.map(Secret::new);

        let api_key = match api_key {
            Some(key) => key,
            None => self.renew_api_key(store)?,
        };

        let roster = Roster::read(store, api_key, restores)?;

        *self.roster.write() = roster;
        self.ended.send_replace(());

        Ok(())
    }

    fn judge(
        &self,
        visitor: &Visitor,
        credentials: &Credentials,
        now: Moment,
    ) -> Result<Pass, Refusal> {
        if let Some(token) = &credentials.access_token {
            let roster = self.roster.read();

            return tokens::user_of(token, TokenKind::Access, now.clock, |name| {
                roster.signer_of(name)
            })
            .and_then(|name| roster.guest_of(name))
            .map(|guest| Pass {
                guest,
                restores: roster.restores(),
            })
            .ok_or(Refusal::InvalidToken);
        }

        if let Some(token) = &credentials.one_shot_token {
            let pass = self
                .one_shot_tokens
                .lock()
                .redeem(token, visitor.address(), now.steady);

            if let Some(pass) = pass {
                return Ok(pass);
            }
        }

        let guest = match &credentials.api_key {
            Some(key) if self.roster.read().is_the_api_key(key) => Guest::KeyHolder(key.clone()),
            Some(_) => return Err(Refusal::InvalidApiKey),

            None => self.without_a_credential(visitor)?,
        };

        Ok(Pass {
            guest,
            restores: self.roster.read().restores(),
        })
    }

    fn key_for_camera_tokens<'a>(&self, visitor: &'a Visitor) -> Option<&'a str> {
        match &visitor.pass().ok()?.guest {
            Guest::User { key_id, .. } if self.without_a_credential(visitor).is_err() => {
                Some(key_id)
            }

            _ => None,
        }
    }

    fn without_a_credential(&self, visitor: &Visitor) -> Result<Guest, Refusal> {
        match &visitor.voucher {
            Some(voucher) => Ok(Guest::Vouched(voucher.clone())),
            None => self.trusts_where_it_is(visitor).map(|()| Guest::Trusted),
        }
    }

    fn trusts_where_it_is(&self, visitor: &Visitor) -> Result<(), Refusal> {
        if self.needs_a_login() {
            return Err(Refusal::LoginsForced);
        }

        if self.is_trusted(visitor) {
            Ok(())
        } else {
            Err(Refusal::Unknown)
        }
    }

    fn still_holds(&self, visitor: &Visitor, pass: &Pass) -> bool {
        let was_restored_since = pass.restores != self.roster.read().restores();

        match &pass.guest {
            Guest::Trusted => !was_restored_since || self.trusts_where_it_is(visitor).is_ok(),
            Guest::Vouched(_) => true,

            Guest::Broker(rights) => self.acts_for_somebody(rights),

            Guest::KeyHolder(key) => !was_restored_since || self.roster.read().is_the_api_key(key),

            Guest::User { name, key_id } => self
                .roster
                .read()
                .signer_of(name)
                .is_some_and(|signer| signer.id() == key_id),
        }
    }

    fn line_of(&self, visitor: &Visitor) -> Line {
        let is_known = self.is_trusted(visitor)
            || visitor
                .pass()
                .is_ok_and(|pass| self.still_holds(visitor, pass));

        if is_known {
            Line::Known
        } else {
            Line::Strangers
        }
    }

    fn unchanged_since(&self, verified: &Verified) -> Result<User, AccessError> {
        self.roster
            .read()
            .find(&verified.name)
            .map(|account| account.user.clone())
            .filter(|user| user.password_hash == verified.password_hash)
            .ok_or(AccessError::WrongCredentials)
    }

    fn stored(&self, name: &str) -> Result<User, AccessError> {
        self.roster
            .read()
            .find(name)
            .map(|account| account.user.clone())
            .ok_or_else(|| AccessError::UserMissing(name.to_owned()))
    }

    fn keep(&self, store: &mut Store, user: User) -> Result<(), ApiError> {
        store.put_user(&user)?;
        self.roster.write().put(user);

        Ok(())
    }

    fn session_of(&self, name: &str, now: SystemTime) -> Result<Session, ApiError> {
        let roster = self.roster.read();

        let guest = roster.guest_of(name.to_owned());
        let signer = roster.signer_of(name);

        let (guest, signer) = guest.zip(signer).ok_or(AccessError::WrongCredentials)?;

        Ok(Session {
            username: name.to_owned(),
            access_token: signer.token(name, TokenKind::Access, now),
            refresh_token: signer.token(name, TokenKind::Refresh, now),
            pass: Pass {
                guest,
                restores: roster.restores(),
            },
        })
    }
}

impl Session {
    pub fn visitor(&self, before: &Visitor) -> Visitor {
        before.holding(self.pass.clone())
    }
}

pub(crate) fn is_reserved(name: &str) -> bool {
    [TRUSTED_USER, API_KEY_USER, BROKER_USER].contains(&name)
}

fn described(user: &User) -> UserInfo {
    UserInfo {
        username: user.name.clone(),
        source: SOURCE.to_owned(),
        created_on: Some(user.created_on),
    }
}

#[cfg(test)]
mod tests;
