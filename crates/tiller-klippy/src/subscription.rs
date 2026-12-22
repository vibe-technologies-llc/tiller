use std::sync::Arc;

use parking_lot::Mutex;
use tiller_protocol::calls::printer::ObjectStatus;
use tokio::sync::Notify;

use crate::Klippy;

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
#[must_use = "the objects leave the snapshot when it is dropped"]
pub struct Hold {
    pub(crate) _subscription: Subscription,
}

#[derive(Debug)]
pub struct Subscription {
    pub(crate) klippy: Klippy,
    pub(crate) id: u64,
    pub(crate) slot: Arc<Slot>,
    pub(crate) initial: ObjectStatus,
}

impl Subscription {
    pub fn initial(&self) -> &ObjectStatus {
        &self.initial
    }

    pub async fn next(&mut self) -> ObjectStatus {
        self.slot.take().await
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.klippy.link.leave(self.id);
    }
}
