pub(crate) enum Reply<T> {
    Told(T),
    NotServed,
    Failed(String),
}
