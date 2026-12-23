use std::{sync::Arc, time::Duration};

use tiller_client::{CloudflareError, CloudflarePass};
use tokio::{sync::Mutex, time::timeout};

use crate::{
    Address, LinkError,
    connect::without_internet,
    fetch::{Errand, Request, exchange},
    shared::{Shared, moment},
    trust::Trust,
};

const LARGEST_ANSWER: usize = 64 * 1024;

#[derive(Clone)]
pub struct Renewal {
    shared: Arc<Shared>,
    trust: Trust,
    limit: Duration,
    one_at_a_time: Arc<Mutex<()>>,
}

impl Renewal {
    pub fn new(shared: Arc<Shared>, trust: Trust, limit: Duration) -> Self {
        Self {
            shared,
            trust,
            limit,
            one_at_a_time: Arc::default(),
        }
    }

    pub async fn renew(&self, old: CloudflarePass) -> Result<Option<CloudflarePass>, LinkError> {
        let renewal = self.clone();

        tokio::spawn(async move { renewal.renew_to_the_end(old).await })
            .await
            .unwrap_or(Err(LinkError::ServerLeft))
    }

    async fn renew_to_the_end(
        &self,
        old: CloudflarePass,
    ) -> Result<Option<CloudflarePass>, LinkError> {
        let _turn = self.one_at_a_time.lock().await;
        let held = self.shared.pass();

        let was_replaced_meanwhile = held
            .as_ref()
            .is_none_or(|held| held.token().reveal() != old.token().reveal());

        if was_replaced_meanwhile {
            return Ok(held);
        }

        let Some((endpoint, post)) = old.renewal() else {
            self.shared.pass_is_over(&old);

            return Ok(None);
        };
        let (address, path) = Address::split_off(endpoint).ok_or(CloudflareError::Unprotected)?;

        let errand = Errand::from(&post);
        let request = Request {
            address: &address,
            path: &path,
            pass: None,
            errand: &errand,
            largest: LARGEST_ANSWER,
            limit: self.limit,
        };
        let answered = timeout(self.limit, exchange(&request, &self.trust))
            .await
            .unwrap_or_else(|_| Err(LinkError::TimedOut(address.clone())))
            .map_err(without_internet)?;

        match answered.status {
            200 => {
                let renewed = old.renewed(answered.status, &answered.body, moment())?;

                self.shared.pass_is_renewed(&old, renewed);
                Ok(self.shared.pass())
            }

            400 | 401 | 403 => {
                self.shared.pass_is_over(&old);
                Ok(None)
            }

            status => Err(LinkError::TurnedDown { address, status }),
        }
    }
}
