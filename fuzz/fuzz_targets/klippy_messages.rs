#![no_main]

use std::{collections::VecDeque, sync::LazyLock};

use futures_util::FutureExt as _;
use libfuzzer_sys::fuzz_target;
use serde_json::Value;
use tiller_firmware::{Firmware as _, Subscription};
use tiller_fuzz::PretendKlipper;
use tiller_klippy::Klippy;
use tiller_protocol::{StatusTree, calls::printer::ObjectSelection};
use tokio::{io::AsyncWriteExt as _, net::UnixStream, runtime::Runtime};

const TERMINATOR: u8 = 0x03;
const ANSWERS: u8 = b'=';
const REFUSES: u8 = b'!';
const HANGS_UP: &[u8] = b"-";
const FOLLOWED: &str = "toolhead";
const METHOD: &str = "beep";
const MOST_ASKED: usize = 4;

static BENCH: LazyLock<(Runtime, PretendKlipper)> = LazyLock::new(PretendKlipper::listening);

struct Conversation {
    stream: UnixStream,
    unread: Vec<u8>,
    unanswered: VecDeque<u64>,
}

impl Conversation {
    async fn begin(klipper: &PretendKlipper) -> Self {
        let stream = klipper.hear_from_somebody().await;

        PretendKlipper::until_read().await;

        Self {
            stream,
            unread: Vec::new(),
            unanswered: VecDeque::new(),
        }
    }

    fn hear(&mut self) -> bool {
        let mut buffer = [0; 4096];

        while let Ok(length) = self.stream.try_read(&mut buffer) {
            if length == 0 {
                return false;
            }

            self.unread.extend_from_slice(&buffer[..length]);
        }

        while let Some(end) = self.unread.iter().position(|byte| *byte == TERMINATOR) {
            let request = self.unread.drain(..=end).collect::<Vec<_>>();
            let request = serde_json::from_slice::<Value>(&request[..end]).unwrap();

            self.unanswered.push_back(request["id"].as_u64().unwrap());
        }

        true
    }

    async fn say(&mut self, written: &[u8]) {
        let (outcome, value) = match written.split_first() {
            Some((&ANSWERS, value)) => (Some("result"), value),
            Some((&REFUSES, value)) => (Some("error"), value),
            _ => (None, written),
        };

        let message = match outcome {
            None => value.to_vec(),

            Some(outcome) => {
                let id = self.unanswered.pop_front().unwrap_or_default();
                let head = format!("{{\"id\": {id}, \"{outcome}\": ");

                [head.as_bytes(), value, b"}"].concat()
            }
        };

        let _ = self
            .stream
            .write_all(&[&message, &[TERMINATOR][..]].concat())
            .await;

        PretendKlipper::until_read().await;
    }
}

fn catch_up(subscription: &mut Subscription, followed: &mut StatusTree) {
    while let Some(update) = subscription.next().now_or_never() {
        followed.merge(update.status);
    }
}

fn assert_a_follower_knows_what_the_snapshot_says(klippy: &Klippy, followed: &StatusTree) {
    klippy.read(|snapshot| match snapshot.status.raw(FOLLOWED) {
        None => {}

        Some(Value::Object(known)) => {
            for (field, value) in known {
                assert_eq!(followed.raw(FOLLOWED).unwrap().get(field), Some(value));
            }
        }

        known => assert_eq!(followed.raw(FOLLOWED), known),
    });
}

async fn talk(klipper: &PretendKlipper, told: &[u8]) {
    let klippy = klipper.meet();
    let selection = ObjectSelection::from([(FOLLOWED.to_owned(), None)]);

    let mut subscription = klippy.follow(selection.clone());
    let mut events = klippy.events();
    let mut calls = klippy.register_remote_method(METHOD).unwrap();
    let mut asked = Vec::new();
    let mut followed = StatusTree::default();
    let mut conversation = Conversation::begin(klipper).await;

    for written in told.split(|byte| *byte == TERMINATOR) {
        if written == HANGS_UP || !conversation.hear() {
            drop(conversation);
            conversation = Conversation::begin(klipper).await;
            conversation.hear();
        }

        conversation.say(written).await;
        catch_up(&mut subscription, &mut followed);
        assert_a_follower_knows_what_the_snapshot_says(&klippy, &followed);

        if asked.len() < MOST_ASKED {
            asked.push(klippy.query(selection.clone()));
        }

        while events.next().now_or_never().is_some() {}
        while calls.next().now_or_never().is_some() {}

        asked.retain_mut(|answer| answer.now_or_never().is_none());
    }

    drop((subscription, events, calls, asked, klippy, conversation));
    PretendKlipper::until_read().await;
    klipper.turn_away_who_still_waits();
}

fuzz_target!(|told: &[u8]| {
    let (runtime, klipper) = &*BENCH;

    runtime.block_on(talk(klipper, told));
});
