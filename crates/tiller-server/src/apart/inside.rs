use std::{
    fs::File,
    io::{self, BufRead as _, ErrorKind, Read, Write as _},
    ops::ControlFlow,
    process::ExitCode,
    thread,
    time::Duration,
};

use rustix::process::{
    DumpableBehavior, Resource, Rlimit, Signal, set_dumpable_behavior,
    set_parent_process_death_signal, setpriority_process, setrlimit, setsid,
};
use serde_json::Value;
use tiller_gcode::{
    GcodeError,
    check::{Tests, check_file, check_macro, render_macro},
    language::Reference,
};
use tiller_protocol::calls::checks::{GcodeReport, TriedMacro};

use super::{Errand, MOST_MEMORY, Work, wire};
use crate::checks::PrinterAsTold;

const LOWEST_PRIORITY: i32 = 19;
const OWN_GROUP: &str = "/proc/self/autogroup";
const KERNEL_TAKES_ONE_GROUP_EVERY: Duration = Duration::from_millis(100);
const STACK_OF_WHAT_ONLY_WAITS: usize = 64 * 1024;

pub fn work_apart() -> ExitCode {
    let done = stay_small_and_in_the_background()
        .and_then(|()| read_the_errand(&mut io::stdin().lock()))
        .and_then(|answer| io::stdout().lock().write_all(answer.to_string().as_bytes()));

    match done {
        Ok(()) => ExitCode::SUCCESS,

        Err(error) => {
            eprintln!("tillerd: work apart failed: {error}");

            ExitCode::FAILURE
        }
    }
}

fn stay_small_and_in_the_background() -> io::Result<()> {
    setrlimit(
        Resource::Data,
        Rlimit {
            current: Some(MOST_MEMORY),
            maximum: Some(MOST_MEMORY),
        },
    )?;
    set_parent_process_death_signal(Some(Signal::KILL))?;
    setsid()?;
    setpriority_process(None, LOWEST_PRIORITY)?;

    keep_its_group_in_the_background();
    set_dumpable_behavior(DumpableBehavior::NotDumpable)?;

    Ok(())
}

fn keep_its_group_in_the_background() {
    let Ok(mut group) = File::options().write(true).open(OWN_GROUP) else {
        return;
    };

    if refused_for_now(&mut group) {
        let _a_group_may_keep_its_priority = thread::Builder::new()
            .stack_size(STACK_OF_WHAT_ONLY_WAITS)
            .spawn(move || {
                loop {
                    thread::sleep(KERNEL_TAKES_ONE_GROUP_EVERY);

                    if !refused_for_now(&mut group) {
                        break;
                    }
                }
            });
    }
}

fn refused_for_now(group: &mut File) -> bool {
    group
        .write_all(LOWEST_PRIORITY.to_string().as_bytes())
        .is_err_and(|error| error.kind() == ErrorKind::WouldBlock)
}

fn read_the_errand(told: &mut io::StdinLock<'_>) -> io::Result<Value> {
    let mut errand = Vec::new();

    told.read_until(b'\n', &mut errand)?;

    let Errand {
        printer,
        tests,
        work,
    } = serde_json::from_slice::<Errand<PrinterAsTold, Tests>>(&errand)?;

    drop(errand);

    Ok(match work {
        Work::CheckFile => serde_json::to_value(check(&printer, tests, told)?)?,

        Work::TryMacro { name, gcode } => {
            serde_json::to_value(try_macro(&printer, tests, &name, &gcode))?
        }
    })
}

fn check(printer: &PrinterAsTold, tests: Tests, gcode: impl Read) -> io::Result<GcodeReport> {
    let checked = check_file(
        gcode,
        &Reference::default(),
        &printer.printer(),
        tests,
        |_| ControlFlow::Continue(()),
    );

    match checked {
        Ok(report) => Ok(wire::report(&report)),
        Err(GcodeError::Read(error)) => Err(error),
    }
}

fn try_macro(printer: &PrinterAsTold, tests: Tests, name: &str, gcode: &str) -> TriedMacro {
    let rendering = render_macro(name, gcode, &printer.settings);
    let report = check_macro(
        gcode,
        &rendering,
        &Reference::default(),
        &printer.printer(),
        tests,
    );

    TriedMacro {
        report: wire::report(&report),
        rendering: wire::rendering(rendering),
    }
}
