use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{error::XtaskError, run::run};

const OUTPUT: &str = "dist/web";
const WASM_BUILDS: &str = "target/wasm32-unknown-unknown";
const WASM_FILE: &str = "tiller_web.wasm";
const DEBUG: &str = "debug";
const PAGE_FILES: [&str; 2] = ["index.html", "tiller.css"];
const FONTS: &str = "assets/fonts";

struct Build {
    profile: &'static str,
    folder: &'static str,
}

impl Build {
    fn named(name: Option<&str>) -> Result<Self, XtaskError> {
        match name {
            None => Ok(Self {
                profile: "web",
                folder: "web",
            }),

            Some(DEBUG) => Ok(Self {
                profile: "dev",
                folder: DEBUG,
            }),

            Some(name) => Err(XtaskError::UnknownBuild(name.to_owned())),
        }
    }
}

pub fn build(name: Option<&str>) -> Result<(), XtaskError> {
    let Build { profile, folder } = Build::named(name)?;

    run(
        "cargo",
        &[
            "rustc",
            "-p",
            "tiller-web",
            "--lib",
            "--crate-type",
            "cdylib",
            "--target",
            "wasm32-unknown-unknown",
            "--profile",
            profile,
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

    run(
        "cargo",
        &[
            "run",
            "--package",
            "xtask",
            "--features",
            "bindings",
            "--bin",
            "web-bindings",
            "--target-dir",
            "target/xtask",
            "--",
            &format!("{WASM_BUILDS}/{folder}/{WASM_FILE}"),
            OUTPUT,
        ],
    )?;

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
