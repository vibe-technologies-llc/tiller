use std::collections::BTreeMap;

use subtle::ConstantTimeEq as _;
use tiller_protocol::Secret;
use tiller_store::{Store, StoreError, User};

use super::{tokens::Signer, visitor::Guest};

pub struct Account {
    pub user: User,
    pub signer: Option<Signer>,
}

impl Account {
    fn of(user: User) -> Self {
        Self {
            signer: user.signing_key.as_ref().map(Signer::from_stored),
            user,
        }
    }
}

pub struct Roster {
    accounts: BTreeMap<String, Account>,
    api_key: Secret,
    restores: u64,
}

impl Roster {
    pub fn read(store: &Store, api_key: Secret, restores: u64) -> Result<Self, StoreError> {
        let accounts = store
            .users()?
            .into_iter()
            .map(|user| (user.name.clone(), Account::of(user)))
            .collect();

        Ok(Self {
            accounts,
            api_key,
            restores,
        })
    }

    pub fn accounts(&self) -> impl Iterator<Item = &Account> {
        self.accounts.values()
    }

    pub fn is_empty(&self) -> bool {
        self.accounts.is_empty()
    }

    pub fn find(&self, name: &str) -> Option<&Account> {
        self.accounts.get(name)
    }

    pub fn signer_of(&self, name: &str) -> Option<&Signer> {
        self.find(name)?.signer.as_ref()
    }

    pub fn signer_with(&self, key_id: &str) -> Option<&Signer> {
        self.accounts()
            .filter_map(|account| account.signer.as_ref())
            .find(|signer| signer.id() == key_id)
    }

    pub fn guest_of(&self, name: String) -> Option<Guest> {
        let key_id = self.signer_of(&name)?.id().to_owned();

        Some(Guest::User { name, key_id })
    }

    pub fn put(&mut self, user: User) {
        self.accounts.insert(user.name.clone(), Account::of(user));
    }

    pub fn remove(&mut self, name: &str) {
        self.accounts.remove(name);
    }

    pub fn api_key(&self) -> &Secret {
        &self.api_key
    }

    pub fn renew_api_key(&mut self, api_key: Secret) {
        self.api_key = api_key;
    }

    pub fn is_the_api_key(&self, given: &Secret) -> bool {
        let given = given.reveal().as_bytes();

        self.api_key.reveal().as_bytes().ct_eq(given).into()
    }

    pub fn restores(&self) -> u64 {
        self.restores
    }
}
