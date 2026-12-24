use std::ops::Range;

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownBlank {
    pub title: String,
    pub words: String,
    pub can_try_again: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ShownFact {
    pub label: String,
    pub value: String,
}

impl ShownBlank {
    pub(super) fn new(title: impl Into<String>, words: impl Into<String>, again: bool) -> Self {
        Self {
            title: title.into(),
            words: words.into(),
            can_try_again: again,
        }
    }
}

impl ShownFact {
    pub(super) fn new(label: &str, value: impl Into<String>) -> Self {
        Self {
            label: label.to_owned(),
            value: value.into(),
        }
    }
}

pub(super) fn piece(total: usize, first: u32, count: u32) -> Range<usize> {
    let as_index = |number: u32| usize::try_from(number).unwrap_or(usize::MAX);
    let begins = as_index(first).min(total);

    begins..begins.saturating_add(as_index(count)).min(total)
}

pub(super) fn counted(total: usize) -> u32 {
    u32::try_from(total).unwrap_or(u32::MAX)
}
