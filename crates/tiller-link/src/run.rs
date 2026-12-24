use std::{sync::Arc, time::Duration};

use futures_util::{SinkExt as _, StreamExt as _};
use tiller_client::Backoff;
use tokio::{
    select,
    task::JoinSet,
    time::{Instant, sleep, timeout},
};
use tokio_tungstenite::tungstenite::Message;

use crate::{
    LinkError, Standing,
    connect::Socket,
    roads::{Opened, Roads},
    shared::{Shared, moment},
    talk::{Parting, talk_until_relieved},
};

pub async fn keep_connected(
    shared: &Shared,
    roads: &Roads,
    mut roll: Box<dyn FnMut() -> u32 + Send>,
) {
    let mut backoff = Backoff::new(roads.timing.first_wait, roads.timing.longest_wait);
    let mut farewells = JoinSet::new();

    while !shared.is_closing() {
        shared.connecting();

        let (problem, has_lasted) = match Box::pin(attempt(shared, roads, &mut farewells)).await {
            Attempt::Closed => break,
            Attempt::Failed(problem) => (problem, false),

            Attempt::Lost { problem, since } => {
                (problem, since.elapsed() >= roads.timing.settled_after)
            }
        };

        if has_lasted {
            backoff.reset();
        }

        let wait = if has_lasted && roads.are_two() {
            Duration::ZERO
        } else {
            backoff.wait(roll())
        };

        shared.ended(Standing::Waiting {
            problem: Arc::new(problem),
            until: moment() + wait,
        });

        select! {
            () = shared.closing() => break,
            () = shared.doubted() => backoff.reset(),
            () = sleep(wait) => {}
        }
    }

    while farewells.join_next().await.is_some() {}
}

enum Attempt {
    Closed,
    Failed(LinkError),
    Lost { problem: LinkError, since: Instant },
}

async fn attempt(shared: &Shared, roads: &Roads, farewells: &mut JoinSet<()>) -> Attempt {
    let opened = select! {
        () = shared.closing() => return Attempt::Closed,
        opened = roads.open() => opened,
    };

    let mut current = match opened {
        Ok(opened) => opened,
        Err(problem) => return Attempt::Failed(problem),
    };
    let since = Instant::now();

    if let Err(problem) = shared.opened(current.place, current.showing, &current.identity) {
        return Attempt::Failed(problem);
    }

    loop {
        let Opened {
            socket,
            address,
            place,
            ..
        } = current;

        let talking = talk_until_relieved(
            shared,
            socket,
            &address,
            &roads.timing,
            roads.home_again(place),
        );
        let parting = select! {
            parting = talking => parting,
            never = roads.keep_the_pass_fresh(place) => match never {},
        };

        match parting {
            Parting::Lost(_) if shared.is_closing() => return Attempt::Closed,
            Parting::Lost(problem) => return Attempt::Lost { problem, since },

            Parting::Relieved { old, by } => {
                farewells.spawn(say_goodbye(*old, roads.timing.farewell));
                current = *by;
            }
        }
    }
}

async fn say_goodbye(mut socket: Socket, limit: Duration) {
    let goodbye = async {
        if socket.send(Message::Close(None)).await.is_ok() {
            while let Some(Ok(_)) = socket.next().await {}
        }
    };

    let _whoever_is_slow_is_left = timeout(limit, goodbye).await;
}
