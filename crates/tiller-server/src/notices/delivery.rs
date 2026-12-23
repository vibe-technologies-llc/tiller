use std::{
    collections::{HashMap, VecDeque},
    convert::Infallible,
    sync::Arc,
};

use futures_util::{StreamExt as _, stream::FuturesUnordered};
use parking_lot::Mutex;
use tiller_protocol::calls::notices::NoticePicture;
use tokio::{
    sync::{Notify, OnceCell},
    time::{Instant, sleep},
};
use uuid::Uuid;

use super::{
    DeliveryError,
    courier::Courier,
    happening::Happening,
    notice::{Notice, ToDeliver},
    picture::{self, Picture},
    receiver::Receiver,
    where_a_press_leads,
};
use crate::App;

pub struct Told {
    pub happening: Happening,
    at: f64,
    preview: OnceCell<Option<Picture>>,
    camera: OnceCell<Option<Picture>>,
}

impl Told {
    pub fn now(app: &App, happening: Happening) -> Self {
        Self {
            happening,
            at: app.host().now().unix,
            preview: OnceCell::new(),
            camera: OnceCell::new(),
        }
    }

    async fn picture(&self, app: &App, wanted: NoticePicture) -> Option<&Picture> {
        let picture = match wanted {
            NoticePicture::None => return None,

            NoticePicture::Camera => {
                self.camera
                    .get_or_init(|| picture::from_the_camera(app))
                    .await
            }

            NoticePicture::Preview => {
                let file = self.happening.file()?;

                self.preview
                    .get_or_init(|| picture::out_of_the_file(app, file))
                    .await
            }
        };

        picture.as_ref()
    }
}

#[derive(Clone)]
struct Waiting {
    id: String,
    told: Arc<Told>,
    since: Instant,
}

#[derive(Default)]
pub struct Outbox {
    waiting: Mutex<HashMap<String, VecDeque<Waiting>>>,
    has_more: Notify,
}

impl Outbox {
    pub fn add(&self, receiver: &Receiver, told: Arc<Told>, most: usize) {
        let mut all = self.waiting.lock();

        let waiting = all.entry(receiver.id.clone()).or_default();

        if waiting.len() >= most {
            waiting.pop_front();
            tracing::warn!(
                receiver = receiver.name,
                "too many notices wait to be sent, the oldest is dropped"
            );
        }

        waiting.push_back(Waiting {
            id: new_id(),
            told,
            since: Instant::now(),
        });

        drop(all);
        self.has_more.notify_one();
    }

    fn first(&self, receiver: &str) -> Option<Waiting> {
        self.waiting.lock().get(receiver)?.front().cloned()
    }

    fn is_done(&self, receiver: &str, id: &str) {
        let mut all = self.waiting.lock();

        if let Some(waiting) = all.get_mut(receiver) {
            waiting.retain(|waiting| waiting.id != id);
        }

        all.retain(|_, waiting| !waiting.is_empty());
    }

    fn forget(&self, receiver: &str) {
        self.waiting.lock().remove(receiver);
    }

    fn receivers(&self) -> Vec<String> {
        self.waiting.lock().keys().cloned().collect()
    }
}

pub async fn run(app: &App) -> Infallible {
    let outbox = app.notices().outbox();
    let mut busy = Vec::<String>::new();
    let mut deliveries = FuturesUnordered::new();

    loop {
        for receiver in outbox.receivers() {
            if !busy.contains(&receiver) {
                busy.push(receiver.clone());
                deliveries.push(async move {
                    deliver_what_waits(app, &receiver).await;

                    receiver
                });
            }
        }

        tokio::select! {
            () = outbox.has_more.notified() => {}
            Some(finished) = deliveries.next() => busy.retain(|receiver| *receiver != finished),
        }
    }
}

async fn deliver_what_waits(app: &App, id: &str) {
    let outbox = app.notices().outbox();
    let limits = app.limits();
    let mut receivers = app.notices().watch();
    let mut rest = limits.notice_again_after;
    let mut has_failed = false;

    while let Some(waiting) = outbox.first(id) {
        let found = receivers
            .borrow_and_update()
            .iter()
            .find(|receiver| receiver.id == id)
            .cloned();
        let Some(receiver) = found else {
            return outbox.forget(id);
        };

        if !receiver.wants(&waiting.told.happening, super::time_of_day(app)) {
            outbox.is_done(id, &waiting.id);
            continue;
        }

        let Err(error) = hand_over(app, &receiver, &waiting.id, &waiting.told, !has_failed).await
        else {
            outbox.is_done(id, &waiting.id);
            rest = limits.notice_again_after;
            has_failed = false;
            continue;
        };

        let goes_on = error.may_be_tried_again(receiver.service.does_not_count_twice())
            && waiting.since.elapsed() + rest < limits.notice_given_up_after;

        if goes_on {
            if !has_failed {
                tracing::info!(
                    receiver = receiver.name,
                    error = error.in_full(),
                    "a notice is tried again later"
                );
            }

            has_failed = true;

            tokio::select! {
                () = sleep(rest) => rest = (rest * 2).min(limits.notice_again_after_at_most),
                _ = receivers.changed() => rest = limits.notice_again_after,
            }
        } else {
            tracing::warn!(
                receiver = receiver.name,
                error = error.in_full(),
                "a notice was not delivered and is dropped"
            );
            outbox.is_done(id, &waiting.id);
            has_failed = false;
        }
    }
}

pub async fn try_once(app: &App, receiver: &Receiver) -> Result<(), DeliveryError> {
    let told = Told::now(app, Happening::Tried);

    hand_over(app, receiver, &new_id(), &told, true).await
}

async fn hand_over(
    app: &App,
    receiver: &Receiver,
    id: &str,
    told: &Told,
    with_a_picture: bool,
) -> Result<(), DeliveryError> {
    let share = match told.happening {
        Happening::ShareReached { above, now_at, .. } => {
            receiver.share_passed_between(above, now_at)
        }

        _ => None,
    };
    let opens = match &receiver.opens {
        Some(opens) => Some(opens.clone()),
        None => where_a_press_leads(app).await,
    };

    let notice = Notice::of(&told.happening, share, id.to_owned(), told.at, opens);

    let picture = if with_a_picture {
        told.picture(app, receiver.picture).await
    } else {
        None
    };
    let courier = Courier {
        way_out: app.host().way_out(),
        within: app.limits().notice_answer,
    };

    let delivered = receiver
        .service
        .deliver(
            &courier,
            &ToDeliver {
                notice: &notice,
                picture,
            },
        )
        .await;

    match delivered {
        Err(error) if picture.is_some() && error.is_a_refusal() => {
            tracing::warn!(
                receiver = receiver.name,
                error = error.in_full(),
                "a notice was refused with its picture and is sent without"
            );

            let without = ToDeliver {
                notice: &notice,
                picture: None,
            };

            receiver.service.deliver(&courier, &without).await
        }

        delivered => delivered,
    }
}

fn new_id() -> String {
    Uuid::new_v4().simple().to_string()
}
