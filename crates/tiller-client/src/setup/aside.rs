use serde_json::Value;
use tiller_protocol::calls::database::{ItemKey, PostItem};

pub(crate) const NAMESPACE: &str = "tiller_setup";
pub(crate) const PUT_ASIDE: &str = "put_aside";

pub(crate) fn putting_aside() -> PostItem {
    PostItem {
        namespace: NAMESPACE.to_owned(),
        key: ItemKey::Listed(vec![PUT_ASIDE.to_owned()]),
        value: Value::Bool(true),
    }
}
