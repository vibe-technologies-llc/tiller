use std::{
    env,
    error::Error as _,
    io::{self, IsTerminal as _},
    net::SocketAddr,
    path::PathBuf,
    process::ExitCode,
    time::Duration,
};

use clap::Parser;
use tiller_config::ConfigFile;
use tiller_server::{App, RecentLog, ServerError, serve};
use tokio::{
    net::TcpListener,
    runtime::Runtime,
    signal::unix::{SignalKind, signal},
};
use tracing_subscriber::{
    EnvFilter, fmt::layer, layer::SubscriberExt as _, registry, util::SubscriberInitExt as _,
};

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

    let log = RecentLog::default();

    registry()
        .with(filter)
        .with(layer().with_ansi(wants_colours()).with_writer(io::stderr))
        .with(layer().with_ansi(false).with_writer(log.clone()))
        .init();

    match run(&Arguments::parse(), log) {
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

fn wants_colours() -> bool {
    let is_told_not_to = env::var_os("NO_COLOR").is_some_and(|said| !said.is_empty());

    io::stderr().is_terminal() && !is_told_not_to
}

fn run(arguments: &Arguments, log: RecentLog) -> Result<(), ServerError> {
    let file = ConfigFile::load(&arguments.config)?;
    let runtime = Runtime::new().map_err(ServerError::Runtime)?;

    let served = runtime.block_on(listen(file, log));

    runtime.shutdown_timeout(PATIENCE_WITH_BLOCKING_WORK);

    served
}

async fn listen(file: ConfigFile, log: RecentLog) -> Result<(), ServerError> {
    let address = SocketAddr::new(file.config.server.address, file.config.server.port);
    let app = App::new(file, log)?;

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
