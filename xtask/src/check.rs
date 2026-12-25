use std::{
    io::{self, Write as _},
    thread,
};

use crate::{
    error::XtaskError,
    look_for_comments,
    run::{Captured, run, run_captured},
};

const DENY_WARNINGS: [&str; 3] = ["--", "-D", "warnings"];
const WEB: [&str; 5] = [
    "clippy",
    "-p",
    "tiller-web",
    "--target",
    "wasm32-unknown-unknown",
];
const TOOLS: [&str; 7] = [
    "clippy",
    "-p",
    "xtask",
    "-p",
    "tiller-bindgen",
    "--features",
    "xtask/bindings,tiller-bindgen/cli",
];

const FUZZ: [&str; 4] = [
    "clippy",
    "--manifest-path",
    "fuzz/Cargo.toml",
    "--all-targets",
];

pub fn check() -> Result<(), XtaskError> {
    let style: Result<(), XtaskError> = thread::scope(|scope| {
        let root = scope.spawn(|| run_captured("rust-formatter", &["--check", "."]));
        let fuzz = scope.spawn(|| run_captured("rust-formatter", &["--check", "fuzz"]));

        look_for_comments(&[])?;
        finish(root.join().expect("formatter thread panicked"))?;
        finish(fuzz.join().expect("formatter thread panicked"))
    });

    style?;

    let native = ["clippy", "--workspace", "--all-targets"];
    let fuzz_clippy = [&FUZZ[..], &DENY_WARNINGS].concat();

    thread::scope(|scope| {
        let fuzz = scope.spawn(|| run_captured("cargo", &fuzz_clippy));

        run("cargo", &[&native[..], &DENY_WARNINGS].concat())?;
        run("cargo", &[&WEB[..], &DENY_WARNINGS].concat())?;
        run("cargo", &[&TOOLS[..], &DENY_WARNINGS].concat())?;
        finish(fuzz.join().expect("fuzz clippy thread panicked"))
    })?;

    run("cargo", &["nextest", "run", "--workspace"])
}

fn finish(captured: Captured) -> Result<(), XtaskError> {
    println!("==> {}", captured.command);

    if !captured.stdout.is_empty() {
        let _ = io::stdout().write_all(&captured.stdout);
    }

    if !captured.stderr.is_empty() {
        let _ = io::stderr().write_all(&captured.stderr);
    }

    captured.result
}
