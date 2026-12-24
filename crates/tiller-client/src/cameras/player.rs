use std::{collections::VecDeque, mem, time::Duration};

use tiller_protocol::calls::cameras::VideoNews;

const CLOSE_ENOUGH: f64 = 0.4;
const LAGGING: f64 = 1.2;
const FAR_BEHIND: f64 = 5.0;
const BEHIND_AFTER_A_JUMP: f64 = 0.2;
const CATCHING_UP: f64 = 1.1;
const AS_IT_COMES: f64 = 1.0;
const KEPT_BEHIND: f64 = 4.0;
const MOST_BEHIND: f64 = 20.0;
const MOST_WAITING_BYTES: usize = 16 * 1024 * 1024;
const MOVES_WITHIN: Duration = Duration::from_secs(25);
const A_MOVE: f64 = 0.05;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Buffered {
    pub from: f64,
    pub to: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum VideoStep {
    Begin { mime: String },
    Append(Vec<u8>),
    Forget { from: f64, to: f64 },
    Jump(f64),
    Play { speed: f64 },
    ConnectAnew,
}

#[derive(Clone, Debug)]
pub struct VideoPlayer {
    opened: Duration,
    begins: Option<String>,
    has_begun: bool,
    waiting: VecDeque<Vec<u8>>,
    waiting_bytes: usize,
    speed: f64,
    is_choked: bool,
    began_at: f64,
    is_moving: bool,
}

impl VideoPlayer {
    pub fn new(now: Duration) -> Self {
        Self {
            opened: now,
            begins: None,
            has_begun: false,
            waiting: VecDeque::new(),
            waiting_bytes: 0,
            speed: AS_IT_COMES,
            is_choked: false,
            began_at: 0.0,
            is_moving: false,
        }
    }

    pub fn heard(&mut self, text: &str) {
        let Ok(VideoNews::Begins { codec }) = serde_json::from_str(text) else {
            return;
        };
        let is_a_codec = codec
            .bytes()
            .all(|sign| sign.is_ascii_alphanumeric() || sign == b'.');

        if is_a_codec {
            self.begins = Some(format!("video/mp4; codecs=\"{codec}\""));
            self.waiting.clear();
            self.waiting_bytes = 0;
            self.speed = AS_IT_COMES;
        }
    }

    pub fn took(&mut self, piece: Vec<u8>) {
        if self.begins.is_none() && !self.has_begun {
            return;
        }

        self.waiting_bytes += piece.len();
        self.waiting.push_back(piece);

        if self.waiting_bytes > MOST_WAITING_BYTES {
            self.waiting.clear();
            self.waiting_bytes = 0;
            self.is_choked = true;
        }
    }

    pub fn has_waited_too_long(&self, now: Duration) -> bool {
        !self.is_moving && now.saturating_sub(self.opened) > MOVES_WITHIN
    }

    pub fn next(
        &mut self,
        buffered: Option<Buffered>,
        position: f64,
        is_busy: bool,
    ) -> Option<VideoStep> {
        if mem::take(&mut self.is_choked) {
            return Some(VideoStep::ConnectAnew);
        }

        self.is_moving |= position > self.began_at + A_MOVE;

        if let Some(mime) = self.begins.take() {
            self.has_begun = true;
            self.began_at = 0.0;
            return Some(VideoStep::Begin { mime });
        }

        if let Some(step) = buffered.and_then(|buffered| self.follow(buffered, position)) {
            return Some(step);
        }

        if is_busy {
            return None;
        }

        if let Some(Buffered { from, .. }) =
            buffered.filter(|buffered| position - buffered.from > MOST_BEHIND)
        {
            return Some(VideoStep::Forget {
                from,
                to: position - KEPT_BEHIND,
            });
        }

        self.waiting.pop_front().map(|piece| {
            self.waiting_bytes -= piece.len();
            VideoStep::Append(piece)
        })
    }

    fn follow(&mut self, buffered: Buffered, position: f64) -> Option<VideoStep> {
        let behind = buffered.to - position;
        let is_outside = position < buffered.from || behind < 0.0;

        if is_outside || behind > FAR_BEHIND {
            let place = (buffered.to - BEHIND_AFTER_A_JUMP).max(buffered.from);

            self.began_at = place;
            return Some(VideoStep::Jump(place));
        }

        let speed = if behind > LAGGING {
            CATCHING_UP
        } else if behind < CLOSE_ENOUGH {
            AS_IT_COMES
        } else {
            self.speed
        };
        let is_another = (speed - self.speed).abs() > f64::EPSILON;

        self.speed = speed;
        is_another.then_some(VideoStep::Play { speed })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEGINS: &str = r#"{"begins":{"codec":"avc1.64001F"}}"#;

    fn begun() -> VideoPlayer {
        let mut player = VideoPlayer::new(Duration::ZERO);

        player.heard(BEGINS);

        assert_eq!(
            player.next(None, 0.0, false),
            Some(VideoStep::Begin {
                mime: "video/mp4; codecs=\"avc1.64001F\"".to_owned()
            })
        );

        player
    }

    fn step(player: &mut VideoPlayer, (from, to): (f64, f64), position: f64) -> Option<VideoStep> {
        player.next(Some(Buffered { from, to }), position, false)
    }

    #[test]
    fn pieces_are_appended_one_after_another_while_nothing_is_under_way() {
        let mut player = begun();

        player.took(vec![1]);
        player.took(vec![2]);

        assert_eq!(player.next(None, 0.0, true), None);
        assert_eq!(
            player.next(None, 0.0, false),
            Some(VideoStep::Append(vec![1]))
        );
        assert_eq!(
            step(&mut player, (0.0, 0.1), 0.0),
            Some(VideoStep::Append(vec![2]))
        );
        assert_eq!(step(&mut player, (0.0, 0.1), 0.0), None);
    }

    #[test]
    fn a_new_beginning_drops_what_waited_of_the_old_one() {
        let mut player = begun();

        player.took(vec![1]);
        player.heard(BEGINS);
        player.took(vec![2]);

        assert!(matches!(
            player.next(Some(Buffered { from: 0.0, to: 1.0 }), 0.9, true),
            Some(VideoStep::Begin { .. })
        ));
        assert_eq!(
            player.next(None, 0.0, false),
            Some(VideoStep::Append(vec![2]))
        );
    }

    #[test]
    fn a_lag_is_caught_up_a_little_faster_until_the_picture_is_close() {
        let mut player = begun();

        assert_eq!(
            step(&mut player, (0.0, 2.0), 0.5),
            Some(VideoStep::Play { speed: 1.1 })
        );
        assert_eq!(step(&mut player, (0.0, 2.0), 1.2), None);
        assert_eq!(
            step(&mut player, (0.0, 2.0), 1.7),
            Some(VideoStep::Play { speed: 1.0 })
        );
    }

    #[test]
    fn far_behind_or_beside_what_is_there_it_jumps() {
        let mut player = begun();

        assert_eq!(
            step(&mut player, (0.0, 10.0), 1.0),
            Some(VideoStep::Jump(9.8))
        );
        assert_eq!(
            step(&mut player, (7.0, 7.1), 0.0),
            Some(VideoStep::Jump(7.0))
        );
    }

    #[test]
    fn what_was_seen_long_ago_is_forgotten_before_more_is_appended() {
        let mut player = begun();

        player.took(vec![1]);

        assert_eq!(
            step(&mut player, (0.0, 30.2), 30.0),
            Some(VideoStep::Forget {
                from: 0.0,
                to: 26.0
            })
        );
        assert_eq!(
            step(&mut player, (26.0, 30.2), 30.0),
            Some(VideoStep::Append(vec![1]))
        );
    }

    #[test]
    fn a_page_that_cannot_keep_up_begins_again_instead_of_filling_the_memory() {
        let mut player = begun();

        player.took(vec![0; MOST_WAITING_BYTES + 1]);

        assert_eq!(player.next(None, 0.0, true), Some(VideoStep::ConnectAnew));
        assert_eq!(player.next(None, 0.0, false), None);
    }

    #[test]
    fn a_video_that_never_begins_or_never_moves_is_given_up() {
        let waiting = VideoPlayer::new(Duration::ZERO);
        let mut player = begun();

        assert!(!waiting.has_waited_too_long(Duration::from_secs(20)));
        assert!(waiting.has_waited_too_long(Duration::from_secs(26)));

        step(&mut player, (7.0, 7.1), 0.0);
        step(&mut player, (7.0, 7.1), 7.0);

        assert!(player.has_waited_too_long(Duration::from_secs(26)));

        step(&mut player, (7.0, 7.4), 7.2);

        assert!(!player.has_waited_too_long(Duration::from_mins(5)));
    }

    #[test]
    fn a_codec_that_is_none_and_pieces_before_a_beginning_are_passed_over() {
        let mut player = VideoPlayer::new(Duration::ZERO);

        player.heard(r#"{"begins":{"codec":"a\"; x"}}"#);
        player.took(vec![1]);

        assert_eq!(player.next(None, 0.0, false), None);
    }
}
