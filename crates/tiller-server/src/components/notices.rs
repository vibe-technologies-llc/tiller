mod printer;

use std::convert::Infallible;

use serde_json::{Map, Value};
use tiller_protocol::{
    Call, Secret,
    calls::notices::{
        AddReceiver, ChangeReceiver, ListNotifiers, ListReceivers, NoticeEvent, Notifier,
        NotifierList, ReceiverList, ReceiverTest, RemoveReceiver, SavedReceiver, TestReceiver,
    },
};

use crate::{
    ApiError, App, Context, NoticeError, Registry, RegistryError, Route,
    notices::{self, Happening, Receiver},
    offered::OfferedToMacros,
    params::NoParams,
};

const FROM_MACROS: &str = "notify";

pub fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.add(
        ListReceivers::METHOD,
        Some(Route::get("/tiller/notices/list")),
        list,
    )?;
    registry.add(
        AddReceiver::METHOD,
        Some(Route::post("/tiller/notices/receiver")),
        add,
    )?;
    registry.add(
        RemoveReceiver::METHOD,
        Some(Route::delete("/tiller/notices/receiver")),
        remove,
    )?;
    registry.add(
        ChangeReceiver::METHOD,
        Some(Route::post("/tiller/notices/change")),
        change,
    )?;
    registry.add(
        TestReceiver::METHOD,
        Some(Route::post("/tiller/notices/test")),
        test,
    )?;
    registry.add(
        ListNotifiers::METHOD,
        Some(Route::get("/server/notifiers/list")),
        list_as_moonraker,
    )
}

async fn list(context: Context, _asked: NoParams) -> Result<ReceiverList, ApiError> {
    let app = &context.app;

    Ok(ReceiverList {
        receivers: app.notices().all().iter().map(Receiver::told).collect(),
        opens_unless_chosen: notices::where_a_press_leads(app).await,
    })
}

async fn add(context: Context, asked: AddReceiver) -> Result<SavedReceiver, ApiError> {
    let app = &context.app;

    refuse_unencrypted_outside(app, asked.address.as_ref().map(Secret::reveal)).await?;

    let added = notices::add(app, asked).await?;

    Ok(SavedReceiver {
        subscription: added.service.subscription(&display_of(app)),
        receiver: added.told(),
    })
}

async fn change(context: Context, asked: ChangeReceiver) -> Result<SavedReceiver, ApiError> {
    let app = &context.app;

    refuse_unencrypted_outside(app, asked.address.as_ref().map(Secret::reveal)).await?;

    let (before, changed) = notices::change(app, asked).await?;

    let subscription = if changed.is_sent_the_same_way_as(&before) {
        None
    } else {
        changed.service.subscription(&display_of(app))
    };

    Ok(SavedReceiver {
        receiver: changed.told(),
        subscription,
    })
}

async fn remove(context: Context, asked: RemoveReceiver) -> Result<SavedReceiver, ApiError> {
    let removed = notices::remove(&context.app, asked.id).await?;

    Ok(SavedReceiver {
        receiver: removed.told(),
        subscription: None,
    })
}

async fn test(context: Context, asked: TestReceiver) -> Result<ReceiverTest, ApiError> {
    let app = &context.app;
    let receiver = app.notices().find(&asked.id)?;

    let outcome = notices::try_once(app, &receiver).await;

    Ok(ReceiverTest {
        id: receiver.id,
        arrived: outcome.is_ok(),
        outcome: match outcome {
            Ok(()) => format!("{} took the notice", receiver.service.origin().host),
            Err(error) => error.in_full(),
        },
    })
}

async fn list_as_moonraker(context: Context, _asked: NoParams) -> Result<NotifierList, ApiError> {
    let notifiers = context
        .app
        .notices()
        .all()
        .iter()
        .filter(|receiver| receiver.enabled)
        .map(|receiver| Notifier {
            name: receiver.name.clone(),
            url: receiver.service.as_apprise_would_write_it(),
            events: receiver
                .events
                .iter()
                .filter_map(|event| moonrakers_name_for(*event))
                .map(str::to_owned)
                .collect(),
            body: None,
            title: None,
            attach: None,
        })
        .collect();

    Ok(NotifierList { notifiers })
}

fn moonrakers_name_for(event: NoticeEvent) -> Option<&'static str> {
    match event {
        NoticeEvent::Finished => Some("complete"),
        NoticeEvent::Failed => Some("error"),
        NoticeEvent::Cancelled => Some("cancelled"),
        NoticeEvent::Paused => Some("paused"),

        NoticeEvent::FirstLayer
        | NoticeEvent::Share
        | NoticeEvent::Shutdown
        | NoticeEvent::QueueWaits => None,
    }
}

async fn refuse_unencrypted_outside(app: &App, address: Option<&str>) -> Result<(), ApiError> {
    let Some(address) = address.filter(|address| !address.trim().is_empty()) else {
        return Ok(());
    };
    let origin = notices::origin_of(address)?;

    if app
        .host()
        .way_out()
        .is_outside(&origin, app.limits().notice_answer)
        .await
    {
        Err(NoticeError::NotEncryptedOutsideHome { host: origin.host }.into())
    } else {
        Ok(())
    }
}

fn display_of(app: &App) -> String {
    app.firmware()
        .read(|snapshot| snapshot.info.as_ref().map(|info| info.hostname.clone()))
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "3D printer".to_owned())
}

pub async fn run(app: &App) -> Infallible {
    tokio::select! {
        never = printer::watch(app) => never,
        never = notices::deliver(app) => never,
        never = pass_on_what_macros_say(app) => never,
    }
}

async fn pass_on_what_macros_say(app: &App) -> Infallible {
    let mut notify = OfferedToMacros::named(app, FROM_MACROS);

    loop {
        let arguments = notify.is_called_with().await;

        let (Some(name), Some(message)) =
            (text_in(&arguments, "name"), text_in(&arguments, "message"))
        else {
            tracing::warn!("a macro asked for a notice without a name and a message");
            continue;
        };

        if !app
            .notices()
            .all()
            .iter()
            .any(|receiver| receiver.name == name)
        {
            tracing::warn!(
                name,
                "a macro asked for a notice to a receiver nobody added"
            );
        }

        notices::tell(
            app,
            Happening::MacroSays {
                receiver: name,
                message,
            },
        );
    }
}

fn text_in(arguments: &Map<String, Value>, name: &str) -> Option<String> {
    arguments
        .get(name)?
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_owned)
}
