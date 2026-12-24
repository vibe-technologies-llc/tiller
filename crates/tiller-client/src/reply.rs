pub(crate) enum Reply<T> {
    Told(T),
    NotServed,
    Failed(String),
}

impl<T> Reply<T> {
    pub fn map<U>(self, change: impl FnOnce(T) -> U) -> Reply<U> {
        match self {
            Self::Told(told) => Reply::Told(change(told)),
            Self::NotServed => Reply::NotServed,
            Self::Failed(words) => Reply::Failed(words),
        }
    }
}
