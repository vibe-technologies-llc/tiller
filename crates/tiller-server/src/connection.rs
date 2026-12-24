use std::{
    collections::BTreeMap,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use axum::extract::ws::Utf8Bytes;
use parking_lot::{Mutex, RwLock};
use serde_json::{Value, json};
use tiller_protocol::{
    Call as _, Notification,
    calls::{printer::EmergencyStop, server::ClientKind},
};
use tokio::sync::{
    Notify, OwnedSemaphorePermit, Semaphore,
    mpsc::{self, error::TrySendError},
    watch,
};

use crate::{ApiError, Limits, access::Visitor, answered::Answered, following::Following};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Client {
    pub name: String,
    pub version: String,
    pub kind: ClientKind,
    pub url: String,
}

pub(crate) enum Frame {
    Text {
        text: Utf8Bytes,
        unread: Option<OwnedSemaphorePermit>,
    },
    HangUp,
}

pub struct Connection {
    id: u64,
    visitor: RwLock<Arc<Visitor>>,
    client: RwLock<Option<Client>>,
    outgoing: mpsc::Sender<Frame>,
    running: Arc<Semaphore>,
    unread: Arc<Semaphore>,
    dropped: Notify,
    following: Following,
    place: Mutex<Option<Place>>,
}

pub(crate) struct Place {
    is_a_strangers: bool,
    _slot: OwnedSemaphorePermit,
}

impl Connection {
    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn client(&self) -> Option<Client> {
        self.client.read().clone()
    }

    pub fn visitor(&self) -> Arc<Visitor> {
        self.visitor.read().clone()
    }

    pub fn identify(&self, client: Client) -> Result<(), ApiError> {
        let mut known = self.client.write();

        if let Some(known) = &*known {
            return Err(ApiError::AlreadyIdentified {
                name: known.name.clone(),
            });
        }

        *known = Some(client);

        Ok(())
    }

    pub(crate) fn forget_introduction(&self) {
        *self.client.write() = None;
    }

    pub fn notify(&self, notification: &Notification) {
        self.send(Frame::Text {
            text: written(notification),
            unread: None,
        });
    }

    pub(crate) fn put_to_client(&self, request: &Value) {
        self.send(Frame::Text {
            text: request.to_string().into(),
            unread: None,
        });
    }

    pub(crate) fn following(&self) -> &Following {
        &self.following
    }

    pub(crate) fn claim(&self, method: &str) -> Result<Option<OwnedSemaphorePermit>, ApiError> {
        if method == EmergencyStop::METHOD {
            return Ok(None);
        }

        self.running
            .clone()
            .try_acquire_owned()
            .map(Some)
            .map_err(|_| {
                if self.unread.available_permits() == 0 {
                    self.drop_client();
                }

                ApiError::TooManyCalls
            })
    }

    pub(crate) async fn reply(&self, text: String) {
        let unread = self.unread.clone().acquire_owned().await.ok();

        self.send(Frame::Text {
            text: text.into(),
            unread,
        });
    }

    fn hang_up_once_all_is_sent(&self) {
        self.send(Frame::HangUp);
    }

    pub(crate) async fn dropped(&self) {
        self.dropped.notified().await;
    }

    fn send(&self, frame: Frame) {
        if let Err(TrySendError::Full(_)) = self.outgoing.try_send(frame) {
            self.drop_client();
        }
    }

    fn drop_client(&self) {
        self.dropped.notify_one();
    }
}

pub struct Connections {
    limits: Limits,
    last_id: AtomicU64,
    open: RwLock<BTreeMap<u64, Arc<Connection>>>,
    slots: Arc<Semaphore>,
    slots_of_strangers: Arc<Semaphore>,
    count: watch::Sender<usize>,
    closing: watch::Sender<bool>,
}

impl Connections {
    pub(crate) fn new(limits: Limits) -> Self {
        Self {
            last_id: AtomicU64::default(),
            open: RwLock::default(),
            slots: Arc::new(Semaphore::new(limits.connections)),
            slots_of_strangers: Arc::new(Semaphore::new(limits.strangers)),
            count: watch::Sender::default(),
            closing: watch::Sender::default(),
            limits,
        }
    }

    pub fn count(&self) -> usize {
        *self.count.borrow()
    }

    pub fn get(&self, id: u64) -> Option<Arc<Connection>> {
        self.open.read().get(&id).cloned()
    }

    pub fn all(&self) -> Vec<Arc<Connection>> {
        self.open.read().values().cloned().collect()
    }

    pub fn notify(&self, notification: &Notification, listens: impl Fn(&Visitor) -> bool) {
        self.notify_all_but(None, notification, listens);
    }

    pub(crate) fn notify_all_but(
        &self,
        left_out: Option<u64>,
        notification: &Notification,
        listens: impl Fn(&Visitor) -> bool,
    ) {
        let text = written(notification);

        for connection in self.all() {
            if Some(connection.id) != left_out && listens(&connection.visitor()) {
                connection.send(Frame::Text {
                    text: text.clone(),
                    unread: None,
                });
            }
        }
    }

    pub(crate) fn have_everybody_connect_again(&self, asking: Option<u64>, answered: Answered) {
        let (asking, others): (Vec<_>, Vec<_>) = self
            .all()
            .into_iter()
            .partition(|connection| Some(connection.id) == asking);

        for connection in others {
            connection.hang_up_once_all_is_sent();
        }

        tokio::spawn(async move {
            answered.wait().await;

            for connection in asking {
                connection.hang_up_once_all_is_sent();
            }
        });
    }

    pub fn close(&self) {
        self.closing.send_replace(true);
    }

    pub(crate) fn is_closing(&self) -> bool {
        *self.closing.borrow()
    }

    pub(crate) async fn closing(&self) {
        let mut closing = self.closing.subscribe();

        let _ = closing.wait_for(|closing| *closing).await;
    }

    pub(crate) async fn somebody(&self) {
        let mut count = self.count.subscribe();

        let _ = count.wait_for(|count| *count > 0).await;
    }

    pub(crate) async fn all_closed(&self) {
        let mut count = self.count.subscribe();

        let _ = count.wait_for(|count| *count == 0).await;
    }

    pub(crate) fn reserve(&self, is_admitted: bool) -> Result<Place, ApiError> {
        let slots = if is_admitted {
            &self.slots
        } else {
            &self.slots_of_strangers
        };

        let slot = slots
            .clone()
            .try_acquire_owned()
            .map_err(|_| ApiError::TooManyConnections)?;

        Ok(Place {
            is_a_strangers: !is_admitted,
            _slot: slot,
        })
    }

    pub(crate) fn welcome(
        &self,
        connection: &Connection,
        visitor: Visitor,
    ) -> Result<(), ApiError> {
        if let Some(place) = &mut *connection.place.lock()
            && place.is_a_strangers
        {
            *place = self.reserve(true)?;
        }

        *connection.visitor.write() = Arc::new(visitor);

        Ok(())
    }

    pub(crate) fn open(
        self: &Arc<Self>,
        visitor: Visitor,
        place: Place,
    ) -> (Open, mpsc::Receiver<Frame>) {
        let limits = &self.limits;
        let queue = limits.unread_replies + limits.unread_notifications;
        let (outgoing, frames) = mpsc::channel(queue);

        let connection = Arc::new(Connection {
            id: self.last_id.fetch_add(1, Ordering::Relaxed) + 1,
            visitor: RwLock::new(Arc::new(visitor)),
            client: RwLock::default(),
            outgoing,
            running: Arc::new(Semaphore::new(limits.running_per_connection)),
            unread: Arc::new(Semaphore::new(limits.unread_replies)),
            dropped: Notify::new(),
            following: Following::default(),
            place: Mutex::new(Some(place)),
        });

        self.change(|open| {
            open.insert(connection.id, connection.clone());
        });

        let open = Open {
            connection,
            connections: self.clone(),
        };

        (open, frames)
    }

    fn change(&self, change: impl FnOnce(&mut BTreeMap<u64, Arc<Connection>>)) {
        let mut open = self.open.write();

        change(&mut open);
        self.count.send_replace(open.len());
    }
}

pub(crate) struct Open {
    pub connection: Arc<Connection>,
    connections: Arc<Connections>,
}

impl Drop for Open {
    fn drop(&mut self) {
        self.connection.following.end();
        self.connection.place.lock().take();
        self.connections.change(|open| {
            open.remove(&self.connection.id);
        });
    }
}

fn written(notification: &Notification) -> Utf8Bytes {
    let mut message = json!({"jsonrpc": "2.0", "method": notification.method()});
    let params = notification.params();

    if !params.is_null() {
        message["params"] = params;
    }

    Value::to_string(&message).into()
}

#[cfg(test)]
mod tests {
    use futures_util::FutureExt as _;

    use super::*;

    fn connect(limits: Limits) -> (Open, mpsc::Receiver<Frame>) {
        let connections = Arc::new(Connections::new(limits));
        let place = connections.reserve(true).unwrap();

        connections.open(Visitor::nobody(), place)
    }

    #[tokio::test]
    async fn the_emergency_stop_is_let_through_when_nothing_else_is() {
        let (open, _frames) = connect(Limits {
            running_per_connection: 1,
            ..Limits::default()
        });

        let running = open.connection.claim("printer.gcode.script").unwrap();

        assert!(running.is_some());
        assert!(matches!(
            open.connection.claim("printer.gcode.script"),
            Err(ApiError::TooManyCalls)
        ));
        assert!(open.connection.claim(EmergencyStop::METHOD).is_ok());

        drop(running);

        assert!(open.connection.claim("printer.gcode.script").is_ok());
    }

    #[tokio::test]
    async fn replies_wait_for_a_reader_and_notifications_drop_the_client() {
        let (open, mut frames) = connect(Limits {
            unread_replies: 1,
            unread_notifications: 1,
            ..Limits::default()
        });
        let connection = &open.connection;

        connection.reply("first".to_owned()).await;

        let second = connection.reply("second".to_owned());

        tokio::pin!(second);

        assert!((&mut second).now_or_never().is_none());

        drop(frames.recv().await);
        second.await;
        connection.notify(&Notification::KlippyReady);

        assert!(connection.dropped().now_or_never().is_none());

        connection.notify(&Notification::KlippyReady);
        connection.dropped().await;
    }
}
