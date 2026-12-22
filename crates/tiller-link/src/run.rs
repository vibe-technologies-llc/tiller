use std::sync::Arc;

use tiller_client::Backoff;
use tokio::{
    select,
    time::{Instant, sleep},
};

use crate::{
    Address, LinkError, Standing, Timing,
    connect::connect,
    shared::{Shared, moment},
    talk::talk,
    trust::Trust,
};

pub struct Route {
    pub address: Address,
    pub trust: Trust,
    pub timing: Timing,
    pub roll: Box<dyn FnMut() -> u32 + Send>,
}

pub async fn keep_connected(shared: &Shared, mut route: Route) {
    let mut backoff = Backoff::new(route.timing.first_wait, route.timing.longest_wait);

    while !shared.is_closing() {
        shared.connecting();

        let problem = match attempt(shared, &route).await {
            Attempt::Closed => return,
            Attempt::Failed(problem) => problem,

            Attempt::Lost { problem, since } => {
                if since.elapsed() >= route.timing.settled_after {
                    backoff.reset();
                }

                problem
            }
        };

        let wait = backoff.wait((route.roll)());

        shared.ended(Standing::Waiting {
            problem: Arc::new(problem),
            until: moment() + wait,
        });

        select! {
            () = shared.closing() => return,
            () = shared.doubted() => backoff.reset(),
            () = sleep(wait) => {}
        }
    }
}

enum Attempt {
    Closed,
    Failed(LinkError),
    Lost { problem: LinkError, since: Instant },
}

async fn attempt(shared: &Shared, route: &Route) -> Attempt {
    let connected = select! {
        () = shared.closing() => return Attempt::Closed,
        connected = connect(&route.address, &route.trust, route.timing.connecting) => connected,
    };

    let socket = match connected {
        Ok(socket) => socket,
        Err(problem) => return Attempt::Failed(problem),
    };
    let since = Instant::now();

    shared.opened();

    let problem = talk(shared, socket, &route.address, &route.timing).await;

    if shared.is_closing() {
        Attempt::Closed
    } else {
        Attempt::Lost { problem, since }
    }
}
