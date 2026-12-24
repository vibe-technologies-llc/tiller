use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
};

const FOLDERS: &str = "tiller-fuzz";

#[derive(Debug)]
pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new() -> Self {
        let folders = env::temp_dir().join(FOLDERS);

        fs::create_dir_all(&folders).unwrap();
        remove_those_of_ended_runs(&folders);

        let ours = folders.join(process::id().to_string());

        fs::create_dir(&ours).unwrap();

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
