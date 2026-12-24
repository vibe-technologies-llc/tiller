use std::{
    env,
    error::Error as _,
    io::{self, IsTerminal as _},
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
    thread,
    time::Duration,
};

use clap::Parser;
use tiller_config::{ConfigFile, Overrides};
use tiller_server::{
    App, Ended, ListeningAddress, RecentLog, Release, ServerError, healthcheck, serve, work_apart,
};
use tokio::{
    runtime::{Builder, Runtime},
    signal::unix::{SignalKind, signal},
    sync::watch,
    time::timeout,
};
use tracing_subscriber::{
    EnvFilter, fmt::layer, layer::SubscriberExt as _, registry, util::SubscriberInitExt as _,
};

const PATIENCE_WITH_BLOCKING_WORK: Duration = Duration::from_secs(5);
const PATIENCE_WITH_EARLIER_USE: Duration = Duration::from_secs(5);

#[derive(Debug, Parser)]
#[command(
    name = "tillerd",
    version,
    about = "Serves a Klipper printer to every tiller app"
)]
struct Arguments {
    #[arg(long, default_value = "/etc/tiller/tiller.toml")]
    config: PathBuf,
    #[arg(
        long,
        env = "TILLER_PORT",
        help = "The port to serve on, whatever the configuration says"
    )]
    port: Option<u16>,
    #[arg(
        long,
        env = "TILLER_SOCKET",
        help = "Klipper's socket, whatever the configuration says"
    )]
    socket: Option<PathBuf>,
    #[arg(
        long,
        env = "TILLER_DATA",
        help = "The folder with config, gcodes and logs, whatever the configuration says"
    )]
    data: Option<PathBuf>,
    #[arg(
        long,
        help = "Ask the tillerd that was started the same way whether it answers, and exit"
    )]
    healthcheck: bool,
    #[arg(long, hide = true)]
    work_apart: bool,
}

impl Arguments {
    fn overrides(&self) -> Overrides {
        Overrides {
            port: self.port,
            socket: self.socket.clone(),
            data: self.data.clone(),
        }
    }
}

fn main() -> ExitCode {
    let arguments = Arguments::parse();

    if arguments.work_apart {
        return work_apart();
    }

    let filter = EnvFilter::try_from_env("TILLER_LOG").unwrap_or_else(|_| EnvFilter::new("info"));

    let log = RecentLog::default();

    registry()
        .with(filter)
        .with(layer().with_ansi(wants_colours()).with_writer(io::stderr))
        .with(layer().with_ansi(false).with_writer(log.clone()))
        .init();

    match run(&arguments, &log) {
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

fn run(arguments: &Arguments, log: &RecentLog) -> Result<(), ServerError> {
    let mut file = ConfigFile::load_under(&arguments.config, arguments.overrides())?;

    if arguments.healthcheck {
        return healthcheck(&file.config.server);
    }

    let stopping = watch_for_a_signal()?;
    let mut earlier = None;

    while !*stopping.borrow() {
        let runtime = Runtime::new().map_err(ServerError::Runtime)?;
        let ended = runtime.block_on(listen(file, log.clone(), stopping.clone(), earlier));

        runtime.shutdown_timeout(PATIENCE_WITH_BLOCKING_WORK);

        match ended? {
            Ended::Stopped => break,

            Ended::ToStartAgain {
                file: changed,
                release,
            } => {
                file = Arc::unwrap_or_clone(changed);
                earlier = Some(release);
            }
        }
    }

    Ok(())
}

fn watch_for_a_signal() -> Result<watch::Receiver<bool>, ServerError> {
    let runtime = Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(ServerError::Runtime)?;
    let (told, stopping) = watch::channel(false);

    let inside = runtime.enter();
    let mut terminate = signal(SignalKind::terminate()).map_err(ServerError::Signals)?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(ServerError::Signals)?;

    drop(inside);

    thread::spawn(move || {
        runtime.block_on(async move {
            tokio::select! {
                _ = terminate.recv() => {}
                _ = interrupt.recv() => {}
            }

            tracing::info!("stopping");
            told.send_replace(true);
        });
    });

    Ok(stopping)
}

async fn listen(
    file: ConfigFile,
    log: RecentLog,
    mut stopping: watch::Receiver<bool>,
    earlier: Option<Release>,
) -> Result<Ended, ServerError> {
    let wanted = ListeningAddress::of(&file);

    if let Some(earlier) = earlier {
        let _ = timeout(PATIENCE_WITH_EARLIER_USE, earlier.wait()).await;
    }

    let app = App::new(file, log)?;

    let (listener, address) = wanted.listen().await?;

    tracing::info!(%address, "listening");

    let stopped = async move {
        let _ = stopping.wait_for(|is_stopping| *is_stopping).await;
    };

    Box::pin(serve(app, listener, stopped)).await
}
