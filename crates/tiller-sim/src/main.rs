use std::{
    error::Error as _,
    fs,
    path::{Path, PathBuf},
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

#[allow(clippy::struct_excessive_bools)]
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
    #[arg(
        long,
        help = "A file of [gcode_macro] sections the printer has besides"
    )]
    include: Option<PathBuf>,
    #[arg(
        long,
        value_parser = parse_dent,
        allow_hyphen_values = true,
        value_name = "X,Y,DEPTH",
        help = "Where the bed is dented and how deep, in mm, as the next mesh finds it"
    )]
    dent: Option<Dent>,
    #[arg(
        long,
        value_name = "MM",
        help = "The extruder's max_extrude_only_distance, 50 mm without it"
    )]
    longest_extrusion: Option<f64>,
    #[arg(long, help = "The printer.cfg Klipper reads, again at every restart")]
    config: Option<PathBuf>,
    #[arg(long, help = "The filament sensor finds no filament")]
    no_filament: bool,
    #[arg(long, help = "Configure the printer with a [cartographer] probe")]
    cartographer: bool,
    #[arg(
        long,
        help = "Make Cartographer touch calibration fail to find a threshold"
    )]
    cartographer_touch_fails: bool,
    #[arg(long, help = "Configure the printer without a probe")]
    no_probe: bool,
}

#[derive(Clone, Copy, Debug)]
struct Dent {
    at: [f64; 2],
    depth: f64,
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

    if let Some(macros) = &arguments.include {
        include(&simulator, macros)?;
    }

    if let Some(config) = &arguments.config {
        simulator.read_config(std::path::absolute(config).map_err(|source| {
            SimError::Config {
                path: config.clone(),
                source,
            }
        })?)?;
    }

    if let Some(longest) = arguments.longest_extrusion {
        simulator.allow_extrusions_of(longest)?;
    }

    if arguments.cartographer {
        simulator.with_cartographer()?;
    }

    if arguments.cartographer_touch_fails {
        simulator.fail_cartographer_touch()?;
    }

    if arguments.no_probe {
        simulator.without_probe()?;
    }

    if arguments.include.is_some()
        || arguments.config.is_some()
        || arguments.longest_extrusion.is_some()
        || arguments.cartographer
        || arguments.no_probe
    {
        simulator.vanish()?;
        simulator.come_back(Arrival::Ready)?;
    }

    if let Some(Dent { at, depth }) = arguments.dent {
        simulator.dent_the_bed(at, depth)?;
    }

    if arguments.no_filament {
        simulator.run_out_of_filament()?;
    }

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

fn include(simulator: &Simulator, macros: &Path) -> Result<(), SimError> {
    let config = fs::read_to_string(macros).map_err(|source| SimError::Include {
        path: macros.to_owned(),
        source,
    })?;

    simulator.include(&config)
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

fn parse_dent(text: &str) -> Result<Dent, SimError> {
    let numbers = text
        .split(',')
        .map(|number| number.trim().parse())
        .collect::<Result<Vec<f64>, _>>()?;

    match numbers[..] {
        [x, y, depth] if numbers.iter().all(|number| number.is_finite()) => {
            Ok(Dent { at: [x, y], depth })
        }

        _ => Err(SimError::NotADent(text.to_owned())),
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
