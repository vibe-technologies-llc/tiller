use std::collections::VecDeque;

use bytes::Bytes;
use tokio::{
    sync::broadcast::{Receiver, Sender},
    time::Instant,
};

use super::Shared;
use crate::{Bounds, pictures::Picture, video::VideoPiece};

pub struct VideoNow {
    epoch: u64,
    head: Option<VideoPiece>,
    since_the_keyframe: Vec<VideoPiece>,
    bytes: usize,
    most_bytes: usize,
    news: Sender<VideoPiece>,
}

impl VideoNow {
    pub fn new(bounds: &Bounds) -> Self {
        Self {
            epoch: 0,
            head: None,
            since_the_keyframe: Vec::new(),
            bytes: 0,
            most_bytes: bounds.kept_video_bytes,
            news: Sender::new(bounds.fragments_waiting),
        }
    }

    pub fn join(&self) -> (u64, VecDeque<VideoPiece>, Receiver<VideoPiece>) {
        let waiting = self
            .head
            .iter()
            .chain(&self.since_the_keyframe)
            .cloned()
            .collect();

        (self.epoch, waiting, self.news.subscribe())
    }

    pub fn publish(&mut self, piece: VideoPiece) {
        match &piece {
            VideoPiece::Begins { .. } => {
                self.epoch += 1;
                self.forget_fragments();
                self.head = Some(piece.clone());
            }

            VideoPiece::Fragment { data, is_keyframe } => {
                if *is_keyframe || self.bytes + data.len() > self.most_bytes {
                    self.forget_fragments();
                }

                if *is_keyframe || !self.since_the_keyframe.is_empty() {
                    self.bytes += data.len();
                    self.since_the_keyframe.push(piece.clone());
                }
            }
        }

        let _nobody_may_listen = self.news.send(piece);
    }

    pub fn forget(&mut self) {
        self.head = None;
        self.forget_fragments();
    }

    fn forget_fragments(&mut self) {
        self.since_the_keyframe.clear();
        self.bytes = 0;
    }
}

impl Shared {
    pub(super) fn publish_picture(&self, jpeg: Bytes, settles_at: Instant) {
        let taken = Instant::now();

        self.pictures.send_modify(|now| {
            *now = Some(Picture {
                jpeg,
                taken,
                is_settled: taken >= settles_at,
            });
        });
    }

    pub(super) fn forget_what_was_seen(&self) {
        self.video.lock().forget();
        self.pictures.send_modify(|now| *now = None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn begins() -> VideoPiece {
        VideoPiece::Begins {
            codec: "avc1.64001F".to_owned(),
            head: Bytes::from_static(b"head"),
        }
    }

    fn fragment(is_keyframe: bool) -> VideoPiece {
        VideoPiece::Fragment {
            data: Bytes::from_static(&[0; 100]),
            is_keyframe,
        }
    }

    fn kept(video: &VideoNow) -> Vec<VideoPiece> {
        video.join().1.into()
    }

    #[test]
    fn who_comes_later_begins_with_the_last_keyframe() {
        let mut video = VideoNow::new(&Bounds::default());

        assert_eq!(kept(&video), []);

        for piece in [begins(), fragment(false), fragment(true), fragment(false)] {
            video.publish(piece);
        }

        assert_eq!(kept(&video), [begins(), fragment(true), fragment(false)]);

        video.publish(fragment(true));

        assert_eq!(kept(&video), [begins(), fragment(true)]);
    }

    #[test]
    fn what_is_kept_for_those_who_come_later_is_bounded() {
        let mut video = VideoNow::new(&Bounds {
            kept_video_bytes: 250,
            ..Bounds::default()
        });

        video.publish(begins());
        video.publish(fragment(true));
        video.publish(fragment(false));
        video.publish(fragment(false));

        assert_eq!(kept(&video), [begins()]);
    }
}
