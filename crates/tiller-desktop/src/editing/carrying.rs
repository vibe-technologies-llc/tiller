use std::{
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, Instant},
};

use gpui::{AsyncApp, Context, Entity, Task, WeakEntity};
use tiller_client::{EditorErrand, Fetch, SendId, Sending, ViewerError};
use tiller_link::{Answered, Carry, Load, Pieces};

use super::Editing;
use crate::{
    connection::Connection,
    errand::{ErrandError, set_off},
};

const BETWEEN_LOOKS: Duration = Duration::from_millis(250);
const BETWEEN_PICTURES: Duration = Duration::from_millis(100);
const TAKEN_AT_ONCE: Duration = Duration::from_millis(2);
const LET_THE_WINDOW_LIVE: Duration = Duration::from_millis(1);
const LOST: u16 = 0;
const NOT_LET_IN: u16 = 401;

type This = WeakEntity<Editing>;

pub fn fetch(connection: Entity<Connection>, wanted: Fetch, cx: &Context<Editing>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let outcome = receive(&connection, &wanted, &this, cx).await;

        let _the_text_may_be_put_away = this.update(cx, |editing, cx| {
            editing.turn(cx, |editor| editor.fetched(wanted.id, outcome));
        });
    })
}

async fn receive(
    connection: &Entity<Connection>,
    wanted: &Fetch,
    editing: &This,
    cx: &mut AsyncApp,
) -> Result<(), ViewerError> {
    let (into, pieces) = Pieces::handed_over();
    let carry = set_off(connection, wanted.path.served_at(), Load::Read { into }, cx)
        .await
        .map_err(|problem| ViewerError::from(&problem))?;

    let mut slice = Instant::now();
    let mut last_picture = None;

    while let Ok(piece) = pieces.recv().await {
        let is_picture_due =
            last_picture.is_none_or(|last: Instant| last.elapsed() >= BETWEEN_PICTURES);

        editing
            .update(cx, |editing, cx| {
                editing.editor.arrived(wanted.id, &piece);

                if is_picture_due {
                    cx.notify();
                }
            })
            .map_err(|_| ViewerError::Lost)?;

        if is_picture_due {
            last_picture = Some(Instant::now());
        }

        if slice.elapsed() >= TAKEN_AT_ONCE {
            cx.background_executor().timer(LET_THE_WINDOW_LIVE).await;
            slice = Instant::now();
        }
    }

    carry
        .finish()
        .await
        .map_err(|problem| ViewerError::from(&ErrandError::from(problem)))
}

pub fn send(connection: Entity<Connection>, sending: Sending, cx: &Context<Editing>) -> Task<()> {
    cx.spawn(async move |this, cx| {
        let id = sending.id;
        let Answered { status, body } = post(&connection, sending, &this, cx).await;

        let _the_text_may_be_put_away = this.update(cx, |editing, cx| {
            editing.turn(cx, |editor| editor.sent(id, status, &body));
        });
    })
}

async fn post(
    connection: &Entity<Connection>,
    sending: Sending,
    editing: &This,
    cx: &mut AsyncApp,
) -> Answered {
    let id = sending.id;
    let load = Load::Post {
        name: sending.name().to_owned(),
        fields: sending.fields().to_vec(),
        text: sending.text,
    };
    let nothing_with = |status| Answered {
        status,
        body: Vec::new(),
    };

    let carry = match set_off(connection, Sending::SENT_TO.to_owned(), load, cx).await {
        Ok(carry) => Rc::new(carry),
        Err(ErrandError::NotLetIn) => return nothing_with(NOT_LET_IN),
        Err(ErrandError::NotConnected | ErrandError::Link(_)) => return nothing_with(LOST),
    };
    let _telling = tell_how_far(id, &carry, editing, cx);

    carry.answer().await.unwrap_or_else(|_| nothing_with(LOST))
}

fn tell_how_far(id: SendId, carry: &Rc<Carry>, editing: &This, cx: &AsyncApp) -> Task<()> {
    let (carry, editing) = (Rc::clone(carry), editing.clone());

    cx.spawn(async move |cx| {
        loop {
            cx.background_executor().timer(BETWEEN_LOOKS).await;

            let told = editing.update(cx, |editing, cx| {
                editing.editor.has_sent(id, carry.moved());
                cx.notify();
            });

            if told.is_err() {
                return;
            }
        }
    })
}

pub fn work(errand: EditorErrand, cx: &Context<Editing>) -> Task<()> {
    let reached = Arc::new(AtomicU64::new(0));
    let telling = show_how_far(&reached, cx);

    let running = cx.background_executor().spawn(async move {
        let mut run = errand.begin();

        while run.go_on() {
            reached.store(run.fraction().to_bits(), Ordering::Relaxed);
        }

        run.finish()
    });

    cx.spawn(async move |this, cx| {
        let done = running.await;

        drop(telling);

        let _the_text_may_be_put_away = this.update(cx, |editing, cx| {
            editing.fraction = None;

            if let Some(done) = done {
                editing.turn(cx, |editor| editor.took(done));
            } else {
                cx.notify();
            }
        });
    })
}

fn show_how_far(reached: &Arc<AtomicU64>, cx: &Context<Editing>) -> Task<()> {
    let reached = Arc::clone(reached);

    cx.spawn(async move |this, cx| {
        loop {
            cx.background_executor().timer(BETWEEN_LOOKS).await;

            let shown = this.update(cx, |editing, cx| {
                editing.fraction = Some(f64::from_bits(reached.load(Ordering::Relaxed)));
                cx.notify();
            });

            if shown.is_err() {
                return;
            }
        }
    })
}
