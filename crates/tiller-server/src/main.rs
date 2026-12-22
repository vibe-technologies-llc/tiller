use std::{error::Error as _, net::SocketAddr, path::PathBuf, process::ExitCode, time::Duration};

use clap::Parser;
use tiller_config::ConfigFile;
use tiller_server::{App, ServerError, serve};
use tokio::{
    net::TcpListener,
    runtime::Runtime,
    signal::unix::{SignalKind, signal},
};
use tracing_subscriber::EnvFilter;

const PATIENCE_WITH_BLOCKING_WORK: Duration = Duration::from_secs(5);

#[derive(Debug, Parser)]
#[command(
    name = "tillerd",
    version,
    about = "Serves a Klipper printer to every tiller app"
)]
struct Arguments {
    #[arg(long, default_value = "/etc/tiller/tiller.toml")]
    config: PathBuf,
}

fn main() -> ExitCode {
    let filter = EnvFilter::try_from_env("TILLER_LOG").unwrap_or_else(|_| EnvFilter::new("info"));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_writer(std::io::stderr)
        .init();

    match run(&Arguments::parse()) {
        Ok(()) => ExitCode::SUCCESS,

        Err(error) => {
            eprintln!("tillerd: {error}");

            let mut cause = error.source();

            while let Some(reason) = cause {
                eprintln!("  because {reason}");
                cause = reason.source();
            }

            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &Arguments) -> Result<(), ServerError> {
    let file = ConfigFile::load(&arguments.config)?;
    let address = SocketAddr::new(file.config.server.address, file.config.server.port);
    let app = App::new(file)?;
    let runtime = Runtime::new().map_err(ServerError::Runtime)?;

    let served = runtime.block_on(listen(app, address));

    runtime.shutdown_timeout(PATIENCE_WITH_BLOCKING_WORK);

    served
}

async fn listen(app: App, address: SocketAddr) -> Result<(), ServerError> {
    let mut terminate = signal(SignalKind::terminate()).map_err(ServerError::Signals)?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(ServerError::Signals)?;

    let listener = TcpListener::bind(address)
        .await
        .map_err(|source| ServerError::Listen { address, source })?;

    tracing::info!(%address, "listening");

    serve(app, listener, async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
        }

        tracing::info!("stopping");
    })
    .await
}
