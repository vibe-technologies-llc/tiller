use std::{
    fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use crate::refusal::Refusal;

const EXTENSIONS: [&str; 3] = ["gcode", "g", "gco"];

#[derive(Clone, Debug)]
struct OpenFile {
    path: PathBuf,
    contents: Vec<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Work {
    #[default]
    Idle,
    BetweenLines,
    InLine {
        next: usize,
    },
}

#[derive(Clone, Debug)]
pub struct SdCard {
    folder: PathBuf,
    file: Option<OpenFile>,
    position: usize,
    size: usize,
    work: Work,
    must_pause: bool,
}

impl SdCard {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            file: None,
            position: 0,
            size: 0,
            work: Work::Idle,
            must_pause: false,
        }
    }

    pub fn open(&mut self, wanted: &str) -> Result<usize, Refusal> {
        let path = self.find(wanted).ok_or(Refusal::FileNotOpened)?;
        let contents = fs::read(&path).map_err(|_| Refusal::FileNotOpened)?;

        self.position = 0;
        self.size = contents.len();
        self.file = Some(OpenFile { path, contents });

        Ok(self.size)
    }

    pub fn close(&mut self) {
        self.file = None;
    }

    pub fn eject(&mut self) {
        self.close();
        self.position = 0;
        self.size = 0;
    }

    pub fn has_file(&self) -> bool {
        self.file.is_some()
    }

    pub fn is_active(&self) -> bool {
        self.work != Work::Idle
    }

    pub fn is_in_line(&self) -> bool {
        matches!(self.work, Work::InLine { .. })
    }

    pub fn start(&mut self) {
        self.must_pause = false;
        self.work = Work::BetweenLines;
    }

    pub fn stop(&mut self) {
        self.work = Work::Idle;
    }

    pub fn ask_to_pause(&mut self) {
        self.must_pause = true;
    }

    pub fn must_pause(&self) -> bool {
        self.must_pause
    }

    pub fn next_line(&mut self) -> Option<String> {
        let rest = self.file.as_ref()?.contents.get(self.position..)?;
        let length = rest.iter().position(|byte| *byte == b'\n')?;

        let line = String::from_utf8_lossy(&rest[..length]).into_owned();

        self.work = Work::InLine {
            next: self.position + length + 1,
        };

        Some(line)
    }

    pub fn finish_line(&mut self) {
        if let Work::InLine { next } = self.work {
            self.position = next;
            self.work = Work::BetweenLines;
        }
    }

    pub fn progress(&self) -> f64 {
        share(self.position, self.size)
    }

    pub fn status(&self) -> Value {
        json!({
            "file_path": self.file.as_ref().map(|file| file.path.display().to_string()),
            "progress": self.progress(),
            "is_active": self.is_active(),
            "file_position": self.position,
            "file_size": self.size
        })
    }

    fn find(&self, wanted: &str) -> Option<PathBuf> {
        let mut files = Vec::new();

        list(&self.folder, "", &mut files);

        files
            .iter()
            .find(|name| *name == wanted)
            .or_else(|| {
                files
                    .iter()
                    .find(|name| name.to_lowercase() == wanted.to_lowercase())
            })
            .map(|name| self.folder.join(name))
    }
}

fn list(folder: &Path, prefix: &str, files: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };

    for entry in entries.flatten() {
        let name = format!("{prefix}{}", entry.file_name().to_string_lossy());

        if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            list(&entry.path(), &format!("{name}/"), files);
        } else if is_gcode(&name) {
            files.push(name);
        }
    }
}

fn is_gcode(name: &str) -> bool {
    Path::new(name)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| EXTENSIONS.contains(&extension))
}

#[allow(clippy::cast_precision_loss)]
fn share(position: usize, size: usize) -> f64 {
    if size == 0 {
        return 0.0;
    }

    position as f64 / size as f64
}
