use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

const FOLDERS: &str = "tiller-fuzz";

static MADE_BY_THIS_RUN: AtomicUsize = AtomicUsize::new(0);

#[derive(Debug)]
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new() -> Self {
        let folders = env::temp_dir().join(FOLDERS);

        fs::create_dir_all(&folders).unwrap();
        remove_those_of_ended_runs(&folders);

        let of_this_run = folders.join(process::id().to_string());
        let count = MADE_BY_THIS_RUN.fetch_add(1, Ordering::Relaxed);

        let ours = of_this_run.join(count.to_string());

        if count == 0 {
            let _ = fs::remove_dir_all(&of_this_run);
        }

        fs::create_dir_all(&ours).unwrap();

        Self(ours)
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Default for Scratch {
    fn default() -> Self {
        Self::new()
    }
}

fn remove_those_of_ended_runs(folders: &Path) {
    let ended = fs::read_dir(folders)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|folder| !Path::new("/proc").join(folder.file_name()).exists());

    for folder in ended {
        let _ = fs::remove_dir_all(folder.path());
    }
}
