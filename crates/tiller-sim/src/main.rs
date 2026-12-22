use std::{
    error::Error as _,
    path::PathBuf,
    process::ExitCode,
    time::{Duration, Instant},
};

use clap::Parser;
use tiller_sim::{Arrival, SimError, Simulator};
use tokio::{
    runtime::Runtime,
    signal::ctrl_c,
    time::{MissedTickBehavior, interval},
};

const FASTEST: f64 = 1000.0;
const STEP: Duration = Duration::from_millis(50);

#[derive(Debug, Parser)]
#[command(
    version,
    about = "A pretend Klipper host for working on tiller without a printer"
)]
struct Arguments {
    #[arg(
        long,
        default_value = "/tmp/tiller-sim.sock",
        help = "Where to listen, as Klipper's -a"
    )]
    socket: PathBuf,
    #[arg(
        long,
        default_value = "gcodes",
        help = "The folder the virtual SD card reads"
    )]
    gcodes: PathBuf,
    #[arg(
        long,
        default_value = "1",
        value_parser = parse_speed,
        help = "How many simulated seconds pass in a second"
    )]
    speed: f64,
}

fn main() -> ExitCode {
    match run(&Arguments::parse()) {
        Ok(()) => ExitCode::SUCCESS,

        Err(error) => {
            eprintln!("tiller-sim: {error}");

            let mut cause = error.source();

            while let Some(reason) = cause {
                eprintln!("  because {reason}");
                cause = reason.source();
            }

            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &Arguments) -> Result<(), SimError> {
    Runtime::new()
        .map_err(SimError::Runtime)?
        .block_on(simulate(arguments))
}

async fn simulate(arguments: &Arguments) -> Result<(), SimError> {
    let gcodes = std::path::absolute(&arguments.gcodes).map_err(|source| SimError::Gcodes {
        path: arguments.gcodes.clone(),
        source,
    })?;
    let simulator = Simulator::start(&arguments.socket, &gcodes, Arrival::Ready)?;

    println!(
        "listening on {}, printing from {}, at {} times real time",
        arguments.socket.display(),
        gcodes.display(),
        arguments.speed
    );

    tokio::select! {
        result = keep_time(&simulator, arguments.speed) => result,
        result = ctrl_c() => result.map_err(SimError::Interrupt),
    }
}

async fn keep_time(simulator: &Simulator, speed: f64) -> Result<(), SimError> {
    let mut ticks = interval(STEP);
    let mut last = Instant::now();

    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);

    loop {
        ticks.tick().await;

        let now = Instant::now();

        simulator.advance((now - last).mul_f64(speed))?;
        last = now;
    }
}

fn parse_speed(text: &str) -> Result<f64, SimError> {
    let found: f64 = text.parse()?;

    if found > 0.0 && found <= FASTEST {
        Ok(found)
    } else {
        Err(SimError::SpeedOutOfRange {
            found,
            highest: FASTEST,
        })
    }
}
