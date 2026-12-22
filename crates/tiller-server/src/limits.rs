use std::time::Duration;

use tiller_store::Bounds;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    pub connections: usize,
    pub running_per_connection: usize,
    pub unread_replies: usize,
    pub unread_notifications: usize,
    pub request_bytes: usize,
    pub upload_bytes: u64,
    pub long_file_work: usize,
    pub store: Bounds,
    pub store_readers: u32,
    pub ping_every: Duration,
    pub silence: Duration,
    pub farewell: Duration,
    pub start_answer: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            connections: 50,
            running_per_connection: 1024,
            unread_replies: 256,
            unread_notifications: 1024,
            request_bytes: 10 * 1024 * 1024,
            upload_bytes: 4 * 1024 * 1024 * 1024,
            long_file_work: 4,
            store: Bounds::default(),
            store_readers: 4,
            ping_every: Duration::from_secs(10),
            silence: Duration::from_secs(30),
            farewell: Duration::from_secs(2),
            start_answer: Duration::from_secs(2),
        }
    }
}
