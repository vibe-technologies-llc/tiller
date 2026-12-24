use std::{future::Future, net::SocketAddr};

use axum::serve::ListenerExt as _;
use tokio::{net::TcpListener, time::sleep};

use crate::{
    App, Ended, ServerError, announcements::announce, beacon::Beacon, components, host, job_queue,
    print, router, spoolman,
};

pub async fn serve(
    app: App,
    listener: TcpListener,
    stop: impl Future<Output = ()> + Send + 'static,
) -> Result<Ended, ServerError> {
    let beacon = match listener.local_addr() {
        Ok(listening) => Beacon::light(&app, listening).await,
        Err(_) => None,
    };

    let listener = listener.tap_io(|stream| {
        if let Err(error) = stream.set_nodelay(true) {
            tracing::debug!(%error, "a connection stays buffered");
        }
    });

    let stopping = app.clone();
    let service = router(app.clone()).into_make_service_with_connect_info::<SocketAddr>();

    let serving = axum::serve(listener, service).with_graceful_shutdown(async move {
        tokio::select! {
            () = stop => {}
            () = stopping.restart().is_wanted() => {}
        }

        stopping.connections().close();
    });

    let orderly = async {
        serving.await.map_err(ServerError::Serve)?;
        app.connections().all_closed().await;

        let _ = job_queue::save(&app).await;

        Ok(app.how_it_ended())
    };

    let out_of_patience = async {
        app.connections().closing().await;
        sleep(app.limits().farewell).await;
    };

    let ended = tokio::select! {
        served = orderly => served,
        never = announce(&app) => match never {},
        never = Beacon::keep(beacon.as_ref()) => match never {},
        never = host::watch(&app) => match never {},
        never = components::run(&app) => match never {},

        () = out_of_patience => {
            tracing::warn!("stopping with requests unanswered");

            Ok(app.how_it_ended())
        }
    };

    print::keep_at_the_end(&app).await;
    spoolman::keep_at_the_end(&app).await;
    components::end(&app).await;

    if let Some(beacon) = beacon {
        beacon.put_out(app.limits().farewell).await;
    }

    ended
}
