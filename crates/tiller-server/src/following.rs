use parking_lot::Mutex;
use tokio::task::AbortHandle;

#[derive(Debug, Default)]
pub struct Following(Mutex<State>);

#[derive(Debug, Default)]
struct State {
    last_ticket: u64,
    turn: u64,
    has_ended: bool,
    follower: Option<AbortHandle>,
}

impl State {
    fn stop(&mut self) {
        if let Some(follower) = self.follower.take() {
            follower.abort();
        }
    }
}

impl Following {
    pub fn take_a_ticket(&self) -> u64 {
        let mut state = self.0.lock();

        state.last_ticket += 1;
        state.last_ticket
    }

    pub fn take_over(
        &self,
        ticket: u64,
        follower: Option<impl Future<Output = ()> + Send + 'static>,
    ) {
        let mut state = self.0.lock();

        if ticket <= state.turn || state.has_ended {
            return;
        }

        state.stop();
        state.turn = ticket;
        state.follower = follower.map(|follower| tokio::spawn(follower).abort_handle());
    }

    pub fn during(&self, turn: u64, act: impl FnOnce()) {
        let state = self.0.lock();

        if state.turn == turn && !state.has_ended {
            act();
        }
    }

    pub fn end(&self) {
        let mut state = self.0.lock();

        state.stop();
        state.has_ended = true;
    }
}
