use tiller_camera::TrialOutcomes;
use tiller_store::{KeyPath, Namespace, Store, StoreError};

use crate::ApiError;

const NAMESPACE: &str = "tiller";
const KEY: &str = "encoders";

pub fn remembered(store: &Store) -> Option<TrialOutcomes> {
    let kept = Namespace::parse(NAMESPACE)
        .and_then(|namespace| store.get(&namespace, &KeyPath::dotted(KEY)?));

    match kept {
        Ok(kept) => serde_json::from_value(kept).ok(),
        Err(StoreError::NamespaceMissing(_) | StoreError::KeyMissing { .. }) => None,

        Err(error) => {
            tracing::warn!(%error, "which encoders work was not remembered");
            None
        }
    }
}

pub fn remember(store: &Store, outcomes: &TrialOutcomes) -> Result<(), ApiError> {
    let kept = serde_json::to_value(outcomes).map_err(ApiError::UnwritableReply)?;

    store.insert(&Namespace::parse(NAMESPACE)?, &KeyPath::dotted(KEY)?, &kept)?;

    Ok(())
}
