use std::{
    sync::{Arc, atomic::AtomicBool},
    thread::{self, JoinHandle},
};

use parking_lot::Mutex;
use tiller_link::{Link, Updates};

use super::{core::Core, desk::Desk};
use crate::MobileError;

const THREAD_NAME: &str = "tiller-follower";

pub struct Run {
    pub link: Link,
    pub desk: Mutex<Desk>,
    pub is_signed_out: AtomicBool,
    follower: Mutex<Option<JoinHandle<()>>>,
}

impl Run {
    pub fn follow(
        core: &Arc<Core>,
        (link, updates): (Link, Updates),
    ) -> Result<Arc<Self>, MobileError> {
        let run = Arc::new(Self {
            link,
            desk: Mutex::default(),
            is_signed_out: AtomicBool::default(),
            follower: Mutex::default(),
        });

        let (follows, core) = (Arc::clone(&run), Arc::clone(core));

        let follower = thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                while let Some(news) = updates.next_blocking() {
                    let mut desk = follows.desk.lock();

                    desk.heard(&news.changes);
                    follows.link.read(|session| desk.look_at_the_wall(session));
                    desk.read_sources(&follows.link);
                    drop(desk);

                    let credential = follows.link.read(|session| session.credential().cloned());

                    core.heard_of_the_credential(&follows, credential);

                    if let Some(pass) = news.pass {
                        core.heard_of_the_pass(&follows, pass);
                    }

                    core.follow_the_users(&follows);
                    core.tell_news(news.changes.told);

                    for answer in &news.changes.answers {
                        core.settle(&follows, answer.call, answer.problem.as_ref());
                    }

                    core.bell.nudge();
                    core.stir_the_watches();
                    core.stir.news();
                }
            })
            .map_err(MobileError::ThreadNotStarted)?;

        *run.follower.lock() = Some(follower);

        Ok(run)
    }

    pub fn close_and_wait(&self) {
        self.link.close_and_wait();

        let mut follower = self.follower.lock();

        if let Some(follower) = follower.take() {
            let _a_panic_has_been_printed = follower.join();
        }
    }
}
