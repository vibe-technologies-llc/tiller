use std::sync::Arc;

use argon2::{
    Algorithm, Argon2, Params, Version,
    password_hash::{Error, PasswordHasher as _, PasswordVerifier as _, phc::PasswordHash},
};
use base64::{Engine as _, prelude::BASE64_STANDARD_NO_PAD};
use tiller_protocol::Secret;
use tokio::{sync::Semaphore, task::spawn_blocking};

use super::{AccessError, random};

pub const LONGEST_PASSWORD: usize = 1024;

const MEMORY_KIB: u32 = 19 * 1024;
const PASSES: u32 = 2;
const LANES: u32 = 1;

const SALT_BYTES: usize = 16;
const HASH_BYTES: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Line {
    Known,
    Strangers,
}

pub struct Passwords {
    known: Arc<Semaphore>,
    strangers: Arc<Semaphore>,
    strangers_in_line: Arc<Semaphore>,
}

impl Passwords {
    pub fn new(at_once_per_line: usize, strangers_in_line: usize) -> Self {
        Self {
            known: Arc::new(Semaphore::new(at_once_per_line)),
            strangers: Arc::new(Semaphore::new(at_once_per_line)),
            strangers_in_line: Arc::new(Semaphore::new(strangers_in_line)),
        }
    }

    pub async fn hash(&self, line: Line, password: Secret) -> Result<String, AccessError> {
        let length = password.reveal().len();

        if length == 0 || length > LONGEST_PASSWORD {
            return Err(AccessError::UnfitPassword {
                longest: LONGEST_PASSWORD,
            });
        }

        self.take_turn(line, move || hashed(&password)).await
    }

    pub async fn matches(
        &self,
        line: Line,
        password: Secret,
        hash: Option<String>,
    ) -> Result<bool, AccessError> {
        if password.reveal().len() > LONGEST_PASSWORD {
            return Ok(false);
        }

        let is_known = hash.is_some();
        let hash = hash.unwrap_or_else(hash_of_nobody);

        let matches = self
            .take_turn(line, move || verified(&password, &hash))
            .await?;

        Ok(matches && is_known)
    }

    async fn take_turn<T, F>(&self, line: Line, work: F) -> Result<T, AccessError>
    where
        T: Send + 'static,
        F: FnOnce() -> Result<T, AccessError> + Send + 'static,
    {
        let (place, turns) = match line {
            Line::Known => (None, &self.known),

            Line::Strangers => {
                let place = self
                    .strangers_in_line
                    .clone()
                    .try_acquire_owned()
                    .map_err(|_| AccessError::TooManySignIns)?;

                (Some(place), &self.strangers)
            }
        };

        let turn = turns.clone().acquire_owned().await;

        spawn_blocking(move || {
            let _place = place;
            let _turn = turn;

            work()
        })
        .await
        .map_err(|_| AccessError::HashingStopped)?
    }
}

fn hashed(password: &Secret) -> Result<String, AccessError> {
    let params = Params::new(MEMORY_KIB, PASSES, LANES, Some(HASH_BYTES)).map_err(Error::from)?;
    let salt: [u8; SALT_BYTES] = random::bytes()?;

    let hash = Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_with_salt(password.reveal().as_bytes(), &salt)?;

    Ok(hash.to_string())
}

fn verified(password: &Secret, hash: &str) -> Result<bool, AccessError> {
    let hash = PasswordHash::new(hash).map_err(Error::from)?;

    match Argon2::default().verify_password(password.reveal().as_bytes(), &hash) {
        Ok(()) => Ok(true),
        Err(Error::PasswordInvalid) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

fn hash_of_nobody() -> String {
    let salt = BASE64_STANDARD_NO_PAD.encode([0; SALT_BYTES]);
    let hash = BASE64_STANDARD_NO_PAD.encode([0; HASH_BYTES]);

    format!("$argon2id$v=19$m={MEMORY_KIB},t={PASSES},p={LANES}${salt}${hash}")
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt as _;

    use super::*;

    #[test]
    fn a_password_is_kept_as_a_salted_argon2id_hash() {
        let password = Secret::new("hunter2");

        let hash = hashed(&password).unwrap();
        let again = hashed(&password).unwrap();

        assert!(
            hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
            "{hash}"
        );
        assert_ne!(hash, again);
        assert!(verified(&password, &hash).unwrap());
        assert!(!verified(&Secret::new("hunter3"), &hash).unwrap());
    }

    #[tokio::test]
    async fn an_unknown_user_costs_the_same_work_and_never_matches() {
        let passwords = Passwords::new(1, 1);
        let ours = hashed(&Secret::new("a")).unwrap();
        let costs = |hash: &str| {
            hash.split('$')
                .take(4)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        };

        assert_eq!(costs(&hash_of_nobody()), costs(&ours));
        assert!(!verified(&Secret::new("a"), &hash_of_nobody()).unwrap());
        assert!(
            !passwords
                .matches(Line::Known, Secret::new("a"), None)
                .await
                .unwrap()
        );
    }

    #[tokio::test]
    async fn strangers_neither_hold_up_known_callers_nor_line_up_without_end() {
        let passwords = Passwords::new(1, 2);
        let busy = passwords.strangers.clone().acquire_owned().await.unwrap();

        let mut waiting = (0..2)
            .map(|_| Box::pin(passwords.hash(Line::Strangers, Secret::new("a"))))
            .collect::<Vec<_>>();

        for stranger in &mut waiting {
            assert!(stranger.now_or_never().is_none());
        }

        assert!(matches!(
            passwords.hash(Line::Strangers, Secret::new("a")).await,
            Err(AccessError::TooManySignIns)
        ));
        assert!(passwords.hash(Line::Known, Secret::new("a")).await.is_ok());

        drop(busy);
    }

    #[tokio::test]
    async fn an_empty_or_endless_password_is_refused() {
        let passwords = Passwords::new(1, 1);

        for password in ["", &"a".repeat(LONGEST_PASSWORD + 1)] {
            assert!(matches!(
                passwords.hash(Line::Known, Secret::new(password)).await,
                Err(AccessError::UnfitPassword { .. })
            ));
        }
    }
}
