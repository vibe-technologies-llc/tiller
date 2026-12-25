use std::sync::Arc;

use serde::Deserialize;
use serde_json::{Map, Value};
use tiller_firmware::{FirmwareError, Request, Subscription};
use tiller_protocol::{
    KlippyState, Notification,
    calls::printer::{ObjectSelection, ObjectStatus},
};

use crate::{
    ApiError, App, Connection, Context, access::Purpose, answered::Answered, klipper::ask,
    params::NoParams,
};

#[derive(Deserialize)]
pub struct Wanted {
    objects: ObjectSelection,
}

pub async fn list(context: Context, _params: NoParams) -> Result<Value, ApiError> {
    ask(&context.app, Request::ListObjects).await
}

pub async fn query(context: Context, Wanted { objects }: Wanted) -> Result<ObjectStatus, ApiError> {
    let names: Vec<String> = objects.keys().cloned().collect();

    let status = context.app.firmware().query(objects).await?;

    Ok(naming_all(names, status))
}

pub async fn subscribe(
    context: Context,
    Wanted { objects }: Wanted,
) -> Result<ObjectStatus, ApiError> {
    let Context {
        app,
        connection,
        answered,
        ..
    } = context;
    let connection = connection.ok_or(ApiError::NobodyToSubscribe)?;
    let names: Vec<String> = objects.keys().cloned().collect();

    refuse_without_klipper(&app)?;

    let turn = connection.following().take_a_ticket();
    let subscription = app.firmware().subscribe(objects).await;

    refuse_without_klipper(&app)?;

    let initial = subscription.initial().clone();

    let follower = (!names.is_empty()).then(|| {
        let follower = Follower {
            app,
            connection: Arc::clone(&connection),
            turn,
            subscription,
        };

        follower.pass_on_after(answered)
    });

    connection.following().take_over(turn, follower);

    Ok(naming_all(names, initial))
}

struct Follower {
    app: App,
    connection: Arc<Connection>,
    turn: u64,
    subscription: Subscription,
}

impl Follower {
    async fn pass_on_after(mut self, answered: Answered) {
        answered.wait().await;

        loop {
            let ObjectStatus { eventtime, status } = self.subscription.next().await;
            let visitor = self.connection.visitor();

            if self.app.access().admit(&visitor, Purpose::Listen).is_err() {
                continue;
            }

            self.connection.following().during(self.turn, || {
                self.connection
                    .notify(&Notification::StatusUpdate { status, eventtime });
            });
        }
    }
}

fn refuse_without_klipper(app: &App) -> Result<(), ApiError> {
    match app.firmware().read(|snapshot| snapshot.state) {
        KlippyState::Disconnected => Err(FirmwareError::Disconnected.into()),
        _ => Ok(()),
    }
}

fn naming_all(names: Vec<String>, mut answer: ObjectStatus) -> ObjectStatus {
    for name in names {
        if answer.status.raw(&name).is_none() {
            answer.status.insert(name, Value::Object(Map::new()));
        }
    }

    answer
}
