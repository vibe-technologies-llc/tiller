use std::fmt::Display;

pub trait ConfigFolder {
    type Refusal: Display;

    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, Self::Refusal>;

    fn names_in(&self, folder: &str) -> Result<Vec<String>, Self::Refusal>;

    fn inside(&self, absolute: &str) -> Option<String>;

    fn refusal_to_change(&self, path: &str) -> Option<Self::Refusal>;
}
