use std::{
    convert::Infallible,
    env,
    error::Error,
    io::{self, IsTerminal as _},
    path::PathBuf,
    process::ExitCode,
    sync::Arc,
    thread,
    time::Duration,
};

use clap::{Args, Parser, Subcommand};
use tiller_config::{ConfigFile, Overrides};
use tiller_protocol::Secret;
use tiller_server::{
    App, Ended, ImportError, ListeningAddress, Order, RecentLog, Release, ServerError, healthcheck,
    import, serve, work_apart,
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
    #[command(subcommand)]
    task: Option<Task>,
}

#[derive(Debug, Subcommand)]
enum Task {
    #[command(about = "Bring history, settings, cameras and configuration over from a Moonraker")]
    Import(Import),
}

#[derive(Debug, Args)]
struct Import {
    #[arg(
        long,
        value_name = "ADDRESS",
        help = "The running Moonraker to read, such as `printer.local` or `127.0.0.1:7125`. Nothing in it is changed"
    )]
    from: Option<String>,
    #[arg(
        long,
        env = "MOONRAKER_API_KEY",
        hide_env_values = true,
        value_parser = read_secret,
        help = "Its API key, if it asks for a sign-in"
    )]
    api_key: Option<Secret>,
    #[arg(
        long,
        value_name = "MOONRAKER_CONF",
        help = "Its moonraker.conf, to be turned into a tiller.toml beside yours"
    )]
    config: Option<PathBuf>,
    #[arg(
        long,
        value_name = "FILE",
        help = "Where to write that, instead of into the data folder. A file that is there is never written over"
    )]
    write_to: Option<PathBuf>,
    #[arg(
        long,
        help = "Take Moonraker's where a setting is different here or was deleted here"
    )]
    replace: bool,
}

impl From<Import> for Order {
    fn from(asked: Import) -> Self {
        Self {
            from: asked.from,
            api_key: asked.api_key,
            conf: asked.config,
            write_to: asked.write_to,
            takes_theirs: asked.replace,
        }
    }
}

#[expect(clippy::unnecessary_wraps)]
fn read_secret(text: &str) -> Result<Secret, Infallible> {
    Ok(Secret::new(text))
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
    let mut arguments = Arguments::parse();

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

    match arguments.task.take() {
        Some(Task::Import(asked)) => exit_code(run_import(asked.into(), &arguments)),
        None => exit_code(run(&arguments, &log)),
    }
}

fn exit_code<E: Error>(ended: Result<(), E>) -> ExitCode {
    let Err(error) = ended else {
        return ExitCode::SUCCESS;
    };

    eprintln!("tillerd: {error}");

    let mut cause = error.source();

    while let Some(reason) = cause {
        eprintln!("  because {reason}");
        cause = reason.source();
    }

    ExitCode::FAILURE
}

fn run_import(order: Order, arguments: &Arguments) -> Result<(), ImportError> {
    let ours = ConfigFile::load_under(&arguments.config, arguments.overrides())?;
    let runtime = Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(ImportError::Runtime)?;

    let report = runtime.block_on(import(order, &ours))?;

    print!("{report}");

    Ok(())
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

    let app = if file.config.server.port == 0 {
        None
    } else {
        Some(App::new(file.clone(), log.clone())?)
    };

    let (listener, address) = wanted.listen().await?;

    let app = if let Some(app) = app {
        app
    } else {
        let mut file = file;

        file.config.server.port = address.port();

        App::new(file, log)?
    };

    tracing::info!(%address, "listening");

    let stopped = async move {
        let _ = stopping.wait_for(|is_stopping| *is_stopping).await;
    };

    Box::pin(serve(app, listener, stopped)).await
}
