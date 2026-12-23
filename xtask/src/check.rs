use crate::{error::XtaskError, look_for_comments, run::run};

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

pub fn check() -> Result<(), XtaskError> {
    look_for_comments(&[])?;
    run("rust-formatter", &["--check", "."])?;

    let native = ["clippy", "--workspace", "--all-targets"];

    run("cargo", &[&native[..], &DENY_WARNINGS].concat())?;
    run("cargo", &[&WEB[..], &DENY_WARNINGS].concat())?;
    run("cargo", &[&TOOLS[..], &DENY_WARNINGS].concat())?;
    run("cargo", &["nextest", "run", "--workspace"])
}
