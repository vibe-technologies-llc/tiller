use std::{
    collections::VecDeque,
    sync::Arc,
    time::{Duration, Instant},
};

use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use parking_lot::Mutex;
use subtle::ConstantTimeEq as _;
use tiller_files::Address;
use tiller_protocol::Secret;
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use crate::{
    AccessError, ApiError, Limits,
    access::{Visitor, random},
};

pub struct Selection {
    pub items: Vec<Address>,
    pub filename: String,
    pub visitor: Arc<Visitor>,
}

struct Waiting {
    secret: Secret,
    until: Instant,
    selection: Selection,
}

pub struct Packs {
    waiting: Mutex<VecDeque<Waiting>>,
    turns: Arc<Semaphore>,
    most: usize,
    lifetime: Duration,
}

impl Packs {
    pub(crate) fn new(limits: &Limits) -> Self {
        Self {
            waiting: Mutex::default(),
            turns: Arc::new(Semaphore::new(limits.packed_at_once)),
            most: limits.packed_waiting,
            lifetime: limits.packed_address_lasts,
        }
    }

    pub fn keep(&self, selection: Selection, now: Instant) -> Result<Secret, ApiError> {
        let random = random::bytes::<32>().map_err(AccessError::from)?;
        let secret = Secret::new(BASE64_URL_SAFE_NO_PAD.encode(random));
        let mut waiting = self.waiting.lock();

        waiting.retain(|one| now < one.until);

        while waiting.len() >= self.most {
            waiting.pop_front();
        }

        waiting.push_back(Waiting {
            secret: secret.clone(),
            until: now + self.lifetime,
            selection,
        });

        Ok(secret)
    }

    pub fn peek(
        &self,
        secret: &Secret,
        now: Instant,
        admit: impl FnOnce(&Selection) -> Result<(), ApiError>,
    ) -> Result<String, ApiError> {
        let waiting = self.waiting.lock();
        let one = &waiting[found(&waiting, secret, now)?];

        admit(&one.selection)?;

        Ok(one.selection.filename.clone())
    }

    pub fn take(
        &self,
        secret: &Secret,
        now: Instant,
        admit: impl FnOnce(&Selection) -> Result<(), ApiError>,
    ) -> Result<(Selection, OwnedSemaphorePermit), ApiError> {
        let mut waiting = self.waiting.lock();

        let at = found(&waiting, secret, now)?;

        if let Err(refused) = admit(&waiting[at].selection) {
            waiting.remove(at);

            return Err(refused);
        }

        let turn = self
            .turns
            .clone()
            .try_acquire_owned()
            .map_err(|_| ApiError::TooManyArchives)?;
        let one = waiting.remove(at).ok_or(ApiError::PathNotFound)?;

        Ok((one.selection, turn))
    }
}

fn found(waiting: &VecDeque<Waiting>, secret: &Secret, now: Instant) -> Result<usize, ApiError> {
    let given = secret.reveal().as_bytes();

    waiting
        .iter()
        .position(|one| one.secret.reveal().as_bytes().ct_eq(given).into())
        .filter(|at| now < waiting[*at].until)
        .ok_or(ApiError::PathNotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packs(limits: impl FnOnce(&mut Limits)) -> Packs {
        let mut changed = Limits::default();

        limits(&mut changed);

        Packs::new(&changed)
    }

    fn selection() -> Selection {
        Selection {
            items: Vec::new(),
            filename: "a.zip".to_owned(),
            visitor: Arc::new(Visitor::nobody()),
        }
    }

    fn taken(packs: &Packs, secret: &Secret, now: Instant) -> Option<OwnedSemaphorePermit> {
        packs
            .take(secret, now, |_| Ok(()))
            .ok()
            .map(|(_, turn)| turn)
    }

    #[test]
    fn an_address_is_good_until_its_time_is_up_and_no_longer() {
        let packs = packs(|_| {});
        let made = Instant::now();
        let minute = Limits::default().packed_address_lasts;

        let early = packs.keep(selection(), made).unwrap();
        let late = packs.keep(selection(), made).unwrap();

        let just_in_time = (made + minute)
            .checked_sub(Duration::from_millis(1))
            .unwrap();

        assert!(taken(&packs, &early, just_in_time).is_some());
        assert!(taken(&packs, &late, made + minute).is_none());
    }

    #[test]
    fn the_oldest_address_goes_when_too_many_wait() {
        let packs = packs(|limits| limits.packed_waiting = 2);
        let now = Instant::now();

        let [first, second, third] = [(); 3].map(|()| packs.keep(selection(), now).unwrap());

        assert!(taken(&packs, &first, now).is_none());
        assert!(taken(&packs, &second, now).is_some());
        assert!(taken(&packs, &third, now).is_some());
    }

    #[test]
    fn an_address_is_43_characters_of_base64url_and_new_every_time() {
        let packs = packs(|_| {});
        let now = Instant::now();

        let one = packs.keep(selection(), now).unwrap();
        let other = packs.keep(selection(), now).unwrap();

        assert_eq!(one.reveal().len(), 43);
        assert!(
            one.reveal()
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        );
        assert_ne!(one, other);
        assert_eq!(format!("{one:?}"), "Secret");
    }

    #[test]
    fn peeking_spends_nothing_and_being_refused_a_turn_spends_nothing() {
        let packs = packs(|limits| limits.packed_at_once = 1);
        let now = Instant::now();

        let one = packs.keep(selection(), now).unwrap();
        let other = packs.keep(selection(), now).unwrap();

        assert_eq!(packs.peek(&one, now, |_| Ok(())).unwrap(), "a.zip");

        let turn = taken(&packs, &one, now).unwrap();
        let refused = packs.take(&other, now, |_| Ok(()));

        assert!(matches!(refused, Err(ApiError::TooManyArchives)));

        drop(turn);

        assert!(taken(&packs, &other, now).is_some());
    }
}
