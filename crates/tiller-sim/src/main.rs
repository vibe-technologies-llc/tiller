use std::{error::Error as _, path::PathBuf, process::ExitCode};

use clap::Parser;
use tiller_sim::{SimError, SimulatedPrinter};

#[derive(Debug, Parser)]
#[command(
    version,
    about = "A pretend Klipper host for working on tiller without a printer"
)]
struct Arguments {
    #[arg(long, default_value = "/tmp/tiller-sim.sock")]
    socket: PathBuf,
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
    let printer = SimulatedPrinter::default();

    println!(
        "simulating {} objects for {}",
        printer.status().names().count(),
        arguments.socket.display()
    );

    Err(SimError::ServerNotBuilt)
}
