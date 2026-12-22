use serde::{Serialize, de::DeserializeOwned};

pub trait Call: Serialize {
    const METHOD: &'static str;

    type Reply: DeserializeOwned;
}
