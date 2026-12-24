use std::{
    fs,
    path::{Path, PathBuf},
};

use crate::{error::XtaskError, run::run};

const OUTPUT: &str = "dist/web";
const WASM_BUILDS: &str = "target/wasm32-unknown-unknown";
const WASM_FILE: &str = "tiller_web.wasm";
const DEBUG: &str = "debug";
const PAGE: &str = "crates/tiller-web";
const PAGE_FILES: [&str; 4] = [
    "index.html",
    "tiller.css",
    "manifest.webmanifest",
    "service-worker.js",
];
const FOLDERS: [(&str, &str); 2] = [
    ("assets/fonts", "fonts"),
    ("crates/tiller-web/icons", "icons"),
];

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

    for (_, to) in FOLDERS {
        let folder = output.join(to);

        fs::create_dir_all(&folder).map_err(|source| XtaskError::Write {
            path: folder.clone(),
            source,
        })?;
    }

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
        copy(&Path::new(PAGE).join(name), &output.join(name))?;
    }

    for (from, to) in FOLDERS {
        for file in files_in(Path::new(from))? {
            if let Some(name) = file.file_name() {
                copy(&file, &output.join(to).join(name))?;
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    const BUILT: [&str; 2] = ["tiller_web.js", "tiller_web_bg.wasm"];

    fn is_copied(address: &str) -> bool {
        let name = address.trim_start_matches('/');
        let repository = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");

        let is_in_a_folder = FOLDERS.iter().any(|(from, to)| {
            name.strip_prefix(to)
                .and_then(|rest| rest.strip_prefix('/'))
                .is_some_and(|file| repository.join(from).join(file).is_file())
        });

        BUILT.contains(&name) || PAGE_FILES.contains(&name) || is_in_a_folder
    }

    #[test]
    fn every_file_the_website_names_is_copied_beside_it() {
        let written = [
            include_str!("../../crates/tiller-web/index.html"),
            include_str!("../../crates/tiller-web/manifest.webmanifest"),
        ];

        let named = written
            .iter()
            .flat_map(|text| text.split('"'))
            .filter(|word| word.starts_with('/') && word.contains('.'))
            .collect::<Vec<_>>();

        assert!(named.contains(&"/service-worker.js"));
        assert!(named.contains(&"/icons/icon-maskable-512.png"));

        for address in named {
            assert!(is_copied(address), "{address}");
        }
    }
}
