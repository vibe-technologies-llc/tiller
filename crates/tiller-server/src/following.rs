use parking_lot::Mutex;
use tokio::task::AbortHandle;

#[derive(Debug, Default)]
pub struct Following(Mutex<State>);

#[derive(Debug, Default)]
struct State {
    turn: u64,
    has_ended: bool,
    follower: Option<AbortHandle>,
}

impl State {
    fn stop(&mut self) {
        self.turn += 1;

        if let Some(follower) = self.follower.take() {
            follower.abort();
        }
    }
}

impl Following {
    pub fn start_over(&self) -> u64 {
        let mut state = self.0.lock();

        state.stop();
        state.turn
    }

    pub fn follow(&self, turn: u64, follower: impl Future<Output = ()> + Send + 'static) {
        let mut state = self.0.lock();

        if state.turn == turn && !state.has_ended {
            state.follower = Some(tokio::spawn(follower).abort_handle());
        }
    }

    pub fn during(&self, turn: u64, act: impl FnOnce()) {
        let state = self.0.lock();

        if state.turn == turn {
            act();
        }
    }

    pub fn end(&self) {
        let mut state = self.0.lock();

        state.stop();
        state.has_ended = true;
    }
}
