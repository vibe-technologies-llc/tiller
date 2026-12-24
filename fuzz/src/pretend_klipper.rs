use futures_util::FutureExt as _;
use tiller_klippy::Klippy;
use tokio::{
    net::{UnixListener, UnixStream},
    runtime::{Builder, Runtime},
    task::yield_now,
};

use crate::Scratch;

const TURNS_UNTIL_READ: usize = 3;

#[derive(Debug)]
pub struct PretendKlipper {
    listener: UnixListener,
    scratch: Scratch,
}

impl PretendKlipper {
    pub fn listening() -> (Runtime, Self) {
        let runtime = Builder::new_current_thread()
            .enable_all()
            .event_interval(1)
            .start_paused(true)
            .build()
            .unwrap();
        let scratch = Scratch::new();

        let listener = {
            let _entered = runtime.enter();

            UnixListener::bind(scratch.path().join("klippy.sock")).unwrap()
        };

        (runtime, Self { listener, scratch })
    }

    pub fn meet(&self) -> Klippy {
        Klippy::start(self.scratch.path().join("klippy.sock"))
    }

    pub async fn hear_from_somebody(&self) -> UnixStream {
        self.listener.accept().await.unwrap().0
    }

    pub fn turn_away_who_still_waits(&self) {
        while self.listener.accept().now_or_never().is_some() {}
    }

    pub async fn until_read() {
        for _ in 0..TURNS_UNTIL_READ {
            yield_now().await;
        }
    }
}
