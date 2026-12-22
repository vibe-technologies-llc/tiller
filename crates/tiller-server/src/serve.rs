use std::{future::Future, net::SocketAddr};

use axum::serve::ListenerExt as _;
use tokio::{net::TcpListener, task::spawn_blocking, time::sleep};

use crate::{App, ServerError, announcements::announce, host, router};

pub async fn serve(
    app: App,
    listener: TcpListener,
    stop: impl Future<Output = ()> + Send + 'static,
) -> Result<(), ServerError> {
    let listener = listener.tap_io(|stream| {
        if let Err(error) = stream.set_nodelay(true) {
            tracing::debug!(%error, "a connection stays buffered");
        }
    });

    let sweeping = app.clone();

    spawn_blocking(move || sweeping.files().sweep());

    let stopping = app.clone();
    let service = router(app.clone()).into_make_service_with_connect_info::<SocketAddr>();

    let serving = axum::serve(listener, service).with_graceful_shutdown(async move {
        stop.await;
        stopping.connections().close();
    });

    let orderly = async {
        serving.await.map_err(ServerError::Serve)?;
        app.connections().all_closed().await;

        Ok(())
    };

    let out_of_patience = async {
        app.connections().closing().await;
        sleep(app.limits().farewell).await;
    };

    tokio::select! {
        served = orderly => served,
        never = announce(&app) => match never {},
        never = host::watch(&app) => match never {},

        () = out_of_patience => {
            tracing::warn!("stopping with requests unanswered");

            Ok(())
        }
    }
}
