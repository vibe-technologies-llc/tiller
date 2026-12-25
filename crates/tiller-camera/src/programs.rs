use std::{
    ffi::OsString,
    path::{Path, PathBuf},
    process::{ExitStatus, Stdio},
    time::Duration,
};

use tokio::{io::AsyncReadExt as _, time::timeout};

use crate::{
    CameraError,
    child::{Priority, Start, start},
    words::{Secrets, Words},
};

pub const FFMPEG: &str = "ffmpeg";
pub const FFPROBE: &str = "ffprobe";
pub const RPICAM_VID: &str = "rpicam-vid";
pub const RPICAM_HELLO_NAME: &str = "rpicam-hello";

const RPICAM: [&str; 2] = [RPICAM_VID, "libcamera-vid"];
const RPICAM_HELLO: [&str; 2] = [RPICAM_HELLO_NAME, "libcamera-hello"];
const USUAL_FOLDERS: [&str; 2] = ["/usr/local/bin", "/usr/bin"];
const LONGEST_ANSWER: u64 = 1024 * 1024;
const LONGEST_QUESTION: Duration = Duration::from_secs(5);

#[derive(Clone, Debug)]
pub struct Programs {
    folders: Vec<PathBuf>,
    priority: Priority,
}

impl Programs {
    pub fn usual(looked_in_first: Option<&Path>) -> Self {
        Self::in_folders(
            looked_in_first
                .map(Path::to_owned)
                .into_iter()
                .chain(USUAL_FOLDERS.map(PathBuf::from)),
        )
    }

    pub fn in_folders(folders: impl IntoIterator<Item = PathBuf>) -> Self {
        Self {
            folders: folders.into_iter().collect(),
            priority: Priority::default(),
        }
    }

    #[must_use]
    pub fn at_priority(self, priority: Priority) -> Self {
        Self { priority, ..self }
    }

    pub(crate) fn priority(&self) -> Priority {
        self.priority
    }

    pub fn ffmpeg(&self) -> Result<PathBuf, CameraError> {
        self.first_of(&[FFMPEG]).ok_or(CameraError::FfmpegMissing)
    }

    pub fn ffprobe(&self) -> Option<PathBuf> {
        self.first_of(&[FFPROBE])
    }

    pub fn rpicam(&self) -> Result<PathBuf, CameraError> {
        self.first_of(&RPICAM).ok_or(CameraError::RpicamMissing)
    }

    pub fn rpicam_hello(&self) -> Option<PathBuf> {
        self.first_of(&RPICAM_HELLO)
    }

    fn first_of(&self, names: &[&str]) -> Option<PathBuf> {
        self.folders
            .iter()
            .flat_map(|folder| names.iter().map(|name| folder.join(name)))
            .find(|program| program.is_file())
    }

    pub(crate) async fn ask(
        &self,
        name: &'static str,
        program: &Path,
        arguments: Vec<OsString>,
        within: Duration,
        secrets: Secrets,
    ) -> Result<Said, CameraError> {
        let words = Words::without(secrets);
        let mut child = start(Start {
            name,
            path: program,
            priority: self.priority,
            arguments,
            input: Stdio::null(),
            output: Stdio::piped(),
            outlets: Vec::new(),
        })?;

        let mut output = Vec::new();
        let (answer, spoken) = (child.stdout.take(), child.stderr.take());

        let hearing = async {
            if let Some(answer) = answer {
                let _ = answer.take(LONGEST_ANSWER).read_to_end(&mut output).await;
            }
        };
        let listening = async {
            if let Some(spoken) = spoken {
                words.hear(spoken).await;
            }
        };

        let status = timeout(within, async {
            let ((), (), status) = tokio::join!(hearing, listening, child.wait());

            status.ok()
        })
        .await
        .ok()
        .flatten();

        if status.is_none() {
            let _ = child.kill().await;
        }

        Ok(Said {
            name,
            status,
            output,
            words,
        })
    }

    pub async fn version(&self) -> Result<String, CameraError> {
        let ffmpeg = self.ffmpeg()?;
        let answer = self
            .ask(
                FFMPEG,
                &ffmpeg,
                ["-hide_banner", "-version"].map(OsString::from).to_vec(),
                LONGEST_QUESTION,
                Secrets::default(),
            )
            .await?;

        let version = answer
            .text()
            .split_ascii_whitespace()
            .nth(2)
            .map(str::to_owned);

        version.ok_or_else(|| CameraError::Ended(answer.why()))
    }
}

pub struct Said {
    name: &'static str,
    status: Option<ExitStatus>,
    pub output: Vec<u8>,
    words: Words,
}

impl Said {
    pub fn went_well(&self) -> bool {
        self.status.is_some_and(|status| status.success())
    }

    pub fn text(&self) -> &str {
        str::from_utf8(&self.output).unwrap_or_default()
    }

    pub fn why(&self) -> String {
        self.words.why_it_ended(self.name, self.status)
    }
}
