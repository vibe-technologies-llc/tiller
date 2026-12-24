use std::{net::SocketAddr, time::Duration};

use tiller_server::{App, Ended, ServerError, serve};
use tiller_store::StoreError;
use tokio::{
    net::TcpListener,
    runtime::Runtime,
    sync::oneshot,
    task::JoinHandle,
    time::{sleep, timeout},
};

use crate::printer::bench::{Client, PATIENCE};

pub const BETWEEN_LOOKS: Duration = Duration::from_millis(5);

pub struct Tillerd {
    runtime: Option<Runtime>,
    pub address: SocketAddr,
    pub app: App,
    pub stop: Option<oneshot::Sender<()>>,
    pub ended: JoinHandle<Result<Ended, ServerError>>,
}

impl Drop for Tillerd {
    fn drop(&mut self) {
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
    }
}

impl Tillerd {
    pub async fn start(assemble: impl Fn() -> Result<App, ServerError>) -> Self {
        let runtime = Runtime::new().unwrap();
        let inside = runtime.enter();

        let app = loop {
            match assemble() {
                Ok(app) => break app,

                Err(ServerError::Store(StoreError::Open { .. })) => {
                    std::thread::sleep(BETWEEN_LOOKS);
                }

                Err(error) => panic!("{error}"),
            }
        };

        drop(inside);

        let kept = app.clone();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let listener = listener.into_std().unwrap();
        let (stop, stopped) = oneshot::channel();

        let ended = runtime.spawn(async move {
            serve(app, TcpListener::from_std(listener).unwrap(), async {
                let _ = stopped.await;
            })
            .await
        });

        Self {
            runtime: Some(runtime),
            address,
            app: kept,
            stop: Some(stop),
            ended,
        }
    }

    pub async fn is_asked_to_stop(&mut self) -> Ended {
        let _ = self.stop.take().unwrap().send(());

        self.ends().await
    }

    pub async fn ends(&mut self) -> Ended {
        timeout(PATIENCE, &mut self.ended)
            .await
            .unwrap()
            .unwrap()
            .unwrap()
    }

    pub async fn client(&self) -> Client {
        Client::connect(self.address, "/websocket").await.unwrap()
    }
}

pub async fn until(what: &str, holds: impl AsyncFn() -> bool) {
    let seen = timeout(PATIENCE, async {
        while !holds().await {
            sleep(BETWEEN_LOOKS).await;
        }
    });

    assert!(seen.await.is_ok(), "never saw {what}");
}
