use std::time::Duration;

use tiller_files::WatchLimits;
use tiller_store::Bounds;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    pub connections: usize,
    pub strangers: usize,
    pub running_per_connection: usize,
    pub unread_replies: usize,
    pub unread_notifications: usize,
    pub request_bytes: usize,
    pub upload_bytes: u64,
    pub long_file_work: usize,
    pub gcode_readers: usize,
    pub waiting_for_a_reader: usize,
    pub watch: WatchLimits,
    pub store: Bounds,
    pub store_readers: u32,
    pub reopen_store_every: Duration,
    pub save_again_after: Duration,
    pub one_shot_tokens: usize,
    pub hashing_per_line: usize,
    pub strangers_signing_in: usize,
    pub ping_every: Duration,
    pub silence: Duration,
    pub farewell: Duration,
    pub start_answer: Duration,
    pub sample_every: Duration,
    pub temperature_every: Duration,
    pub stored_line_bytes: usize,
    pub camera_answer: Duration,
    pub look_for_klipper_every: Duration,
    pub print_out_of_sight: Duration,
    pub keep_job_every: Duration,
    pub queued_jobs: usize,
    pub load_after_startup: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            connections: 50,
            strangers: 10,
            running_per_connection: 1024,
            unread_replies: 256,
            unread_notifications: 1024,
            request_bytes: 10 * 1024 * 1024,
            upload_bytes: 4 * 1024 * 1024 * 1024,
            long_file_work: 4,
            gcode_readers: 2,
            waiting_for_a_reader: 256,
            watch: WatchLimits {
                folders: 8192,
                items: 200_000,
                unsettled: 20_000,
            },
            store: Bounds::default(),
            store_readers: 4,
            reopen_store_every: Duration::from_secs(1),
            save_again_after: Duration::from_secs(10),
            one_shot_tokens: 1024,
            hashing_per_line: 1,
            strangers_signing_in: 16,
            ping_every: Duration::from_secs(10),
            silence: Duration::from_secs(30),
            farewell: Duration::from_secs(2),
            start_answer: Duration::from_secs(2),
            sample_every: Duration::from_secs(1),
            temperature_every: Duration::from_secs(1),
            stored_line_bytes: 4 * 1024,
            camera_answer: Duration::from_secs(1),
            look_for_klipper_every: Duration::from_secs(1),
            print_out_of_sight: Duration::from_hours(24),
            keep_job_every: Duration::from_mins(5),
            queued_jobs: 1000,
            load_after_startup: Duration::from_secs(1),
        }
    }
}
