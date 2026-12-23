use std::ops::Deref;

#[derive(Debug)]
pub struct Counted<T> {
    value: T,
    changes: u64,
}

impl<T> Counted<T> {
    pub fn new(value: T) -> Self {
        Self { value, changes: 0 }
    }

    pub fn change(&mut self) -> &mut T {
        self.changes += 1;

        &mut self.value
    }

    pub fn changes(&self) -> u64 {
        self.changes
    }
}

impl<T> Deref for Counted<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.value
    }
}
