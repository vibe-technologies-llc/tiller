use std::{error::Error as _, net::SocketAddr, path::PathBuf, process::ExitCode};

use clap::Parser;
use tiller_config::Config;
use tiller_server::{App, ServerError, router};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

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
    let config = Config::load(&arguments.config)?;
    let address = SocketAddr::new(config.server.address, config.server.port);
    let app = App::new(config)?;

    tokio::runtime::Runtime::new()
        .map_err(ServerError::Runtime)?
        .block_on(serve(app, address))
}

async fn serve(app: App, address: SocketAddr) -> Result<(), ServerError> {
    let listener = TcpListener::bind(address)
        .await
        .map_err(|source| ServerError::Listen { address, source })?;

    tracing::info!(%address, "listening");

    axum::serve(listener, router(app))
        .await
        .map_err(ServerError::Serve)
}
