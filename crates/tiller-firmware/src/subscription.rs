use std::{any::Any, sync::Arc};

use parking_lot::Mutex;
use tiller_protocol::{StatusTree, calls::printer::ObjectStatus};
use tokio::sync::Notify;

#[derive(Debug, Default)]
pub struct Slot {
    unread: Mutex<Option<ObjectStatus>>,
    is_filled: Notify,
}

impl Slot {
    pub fn put(&self, update: ObjectStatus) {
        let mut unread = self.unread.lock();

        match unread.as_mut() {
            Some(waiting) => {
                waiting.eventtime = update.eventtime;
                waiting.status.merge(update.status);
            }

            None => *unread = Some(update),
        }

        self.is_filled.notify_one();
    }

    pub fn take_unread(&self) -> Option<ObjectStatus> {
        self.unread.lock().take()
    }

    pub async fn take(&self) -> ObjectStatus {
        loop {
            if let Some(update) = self.take_unread() {
                return update;
            }

            self.is_filled.notified().await;
        }
    }
}

#[derive(Debug)]
pub struct Subscription {
    slot: Arc<Slot>,
    initial: ObjectStatus,
    _followed_until_dropped: Box<dyn Any + Send + Sync>,
}

impl Subscription {
    pub fn new(slot: Arc<Slot>, followed_until_dropped: impl Send + Sync + 'static) -> Self {
        Self {
            slot,
            initial: ObjectStatus {
                eventtime: 0.0,
                status: StatusTree::default(),
            },
            _followed_until_dropped: Box::new(followed_until_dropped),
        }
    }

    pub async fn begun(mut self) -> Self {
        self.initial = self.next().await;
        self
    }

    pub fn initial(&self) -> &ObjectStatus {
        &self.initial
    }

    pub async fn next(&mut self) -> ObjectStatus {
        self.slot.take().await
    }
}

#[derive(Debug)]
#[must_use = "the objects leave the snapshot when it is dropped"]
pub struct Hold {
    _subscription: Subscription,
}

impl Hold {
    pub fn new(subscription: Subscription) -> Self {
        Self {
            _subscription: subscription,
        }
    }
}
