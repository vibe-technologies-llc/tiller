use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub viewers: usize,
    pub picture_bytes: usize,
    pub fragment_bytes: usize,
    pub kept_video_bytes: usize,
    pub fragments_waiting: usize,
    pub linger: Duration,
    pub first_frame: Duration,
    pub next_frame: Duration,
    pub first_pause: Duration,
    pub longest_pause: Duration,
    pub ran_well: Duration,
    pub settling: Duration,
    pub snapshot: Duration,
    pub encoder_trial: Duration,
    pub farewell: Duration,
    pub film_takes_a_picture: Duration,
    pub film_is_finished: Duration,
}

impl Default for Bounds {
    fn default() -> Self {
        Self {
            viewers: 16,
            picture_bytes: 8 * 1024 * 1024,
            fragment_bytes: 4 * 1024 * 1024,
            kept_video_bytes: 8 * 1024 * 1024,
            fragments_waiting: 60,
            linger: Duration::from_secs(8),
            first_frame: Duration::from_secs(20),
            next_frame: Duration::from_secs(10),
            first_pause: Duration::from_secs(1),
            longest_pause: Duration::from_secs(30),
            ran_well: Duration::from_secs(30),
            settling: Duration::from_secs(1),
            snapshot: Duration::from_secs(10),
            encoder_trial: Duration::from_secs(10),
            farewell: Duration::from_secs(1),
            film_takes_a_picture: Duration::from_secs(30),
            film_is_finished: Duration::from_mins(5),
        }
    }
}
