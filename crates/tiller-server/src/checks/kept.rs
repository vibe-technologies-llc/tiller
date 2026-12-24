use tiller_gcode::check::Tests;
use tiller_store::{KeyPath, Namespace, Store, StoreError};

pub(super) fn kept_in(store: &Store) -> Option<Tests> {
    let kept = Namespace::parse(Tests::NAMESPACE)
        .and_then(|namespace| store.get(&namespace, &KeyPath::dotted(Tests::KEY)?));

    match kept {
        Ok(value) => Some(Tests::kept(&value)),

        Err(StoreError::NamespaceMissing(_) | StoreError::KeyMissing { .. }) => {
            Some(Tests::default())
        }

        Err(error) => {
            tracing::warn!(%error, "what is checked was not read");
            None
        }
    }
}
