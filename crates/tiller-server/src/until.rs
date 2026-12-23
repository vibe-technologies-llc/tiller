use std::future::pending;

use tokio::time::{Instant, sleep_until};

pub async fn until(moment: Option<Instant>) {
    match moment {
        Some(moment) => sleep_until(moment).await,
        None => pending().await,
    }
}
