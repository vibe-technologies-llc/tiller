use std::{
    env,
    path::{Path, PathBuf},
};

use anyhow::{Context, Result};
use wasm_bindgen_cli_support::Bindgen;

fn main() -> Result<()> {
    let mut arguments = env::args_os().skip(1).map(PathBuf::from);

    let wasm = arguments.next().context("no wasm file was named")?;
    let output = arguments.next().context("no output folder was named")?;

    write_bindings(&wasm, &output).context("the web app's bindings could not be generated")
}

fn write_bindings(wasm: &Path, output: &Path) -> Result<()> {
    Bindgen::new()
        .input_path(wasm)
        .web(true)?
        .typescript(false)
        .generate(output)
}
