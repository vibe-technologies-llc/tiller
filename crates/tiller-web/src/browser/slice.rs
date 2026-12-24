use std::time::Duration;

use super::{let_the_page_live, uptime};

const LONGEST: Duration = Duration::from_millis(12);

pub struct Slice(Duration);

impl Slice {
    pub fn begin() -> Self {
        Self(uptime())
    }

    pub fn is_over(&self) -> bool {
        uptime().saturating_sub(self.0) >= LONGEST
    }

    pub async fn rest_when_it_is_time(&mut self) {
        if self.is_over() {
            let_the_page_live().await;
            *self = Self::begin();
        }
    }
}
