use std::{
    fs,
    path::{Path, PathBuf},
};

use wasm_bindgen_cli_support::Bindgen;

use crate::{error::XtaskError, run::run};

const OUTPUT: &str = "dist/web";
const WASM: &str = "target/wasm32-unknown-unknown/web/tiller_web.wasm";
const PAGE_FILES: [&str; 2] = ["index.html", "tiller.css"];
const FONTS: &str = "assets/fonts";

pub fn build() -> Result<(), XtaskError> {
    run(
        "cargo",
        &[
            "build",
            "-p",
            "tiller-web",
            "--target",
            "wasm32-unknown-unknown",
            "--profile",
            "web",
            "--target-dir",
            "target",
        ],
    )?;

    let output = Path::new(OUTPUT);
    let fonts = output.join("fonts");

    fs::create_dir_all(&fonts).map_err(|source| XtaskError::Write {
        path: fonts.clone(),
        source,
    })?;

    Bindgen::new()
        .input_path(WASM)
        .web(true)
        .and_then(|bindgen| bindgen.typescript(false).generate(output))
        .map_err(XtaskError::Bindings)?;

    for name in PAGE_FILES {
        copy(
            &Path::new("crates/tiller-web").join(name),
            &output.join(name),
        )?;
    }

    for font in files_in(Path::new(FONTS))? {
        if let Some(name) = font.file_name() {
            copy(&font, &fonts.join(name))?;
        }
    }

    println!("the web app is in {OUTPUT}");

    Ok(())
}

fn files_in(folder: &Path) -> Result<Vec<PathBuf>, XtaskError> {
    let unlisted = |source| XtaskError::ListDirectory {
        path: folder.to_owned(),
        source,
    };

    fs::read_dir(folder)
        .map_err(unlisted)?
        .map(|entry| entry.map(|entry| entry.path()).map_err(unlisted))
        .collect()
}

fn copy(from: &Path, to: &Path) -> Result<(), XtaskError> {
    fs::copy(from, to)
        .map(drop)
        .map_err(|source| XtaskError::Write {
            path: to.to_owned(),
            source,
        })
}
