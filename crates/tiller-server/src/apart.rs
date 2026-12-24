mod inside;
mod wire;

use std::{
    fs, io,
    os::unix::process::ExitStatusExt as _,
    process::{ExitStatus, Stdio},
};

use axum::http::StatusCode;
use rustix::process::Signal;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use thiserror::Error;
use tiller_gcode::check::Tests;
use tiller_protocol::calls::checks::{GcodeReport, TriedMacro};
use tokio::{
    fs::File,
    io::{AsyncReadExt as _, AsyncWriteExt as _, BufReader, copy_buf},
    process::{ChildStdin, Command},
    time::timeout,
};

pub use self::inside::work_apart;
use crate::{App, checks::PrinterAsTold};

const ARGUMENT: &str = "--work-apart";
const MEBIBYTE: u64 = 1024 * 1024;
const MOST_MEMORY: u64 = 64 * MEBIBYTE;
const PIECE: usize = 256 * 1024;

#[derive(Debug, Error)]
pub enum ApartError {
    #[error("this server does not know its own program")]
    NoProgram,
    #[error("the program for it could not be started")]
    NotStarted(#[source] io::Error),
    #[error("the file could not be read to its end")]
    FileCutOff(#[source] io::Error),
    #[error("it could not be handed over")]
    NotHandedOver(#[source] serde_json::Error),
    #[error("it needs more than {} MiB of memory", MOST_MEMORY / MEBIBYTE)]
    OutOfMemory,
    #[error("it takes more than {seconds} s")]
    TookTooLong { seconds: u64 },
    #[error("what comes of it has more than {limit} bytes")]
    AnswerTooLong { limit: usize },
    #[error("the program for it failed: {0}")]
    Failed(ExitStatus),
    #[error("the program for it gave no answer")]
    Unreadable(#[source] serde_json::Error),
}

impl ApartError {
    pub fn status(&self) -> StatusCode {
        match self {
            Self::OutOfMemory | Self::TookTooLong { .. } | Self::AnswerTooLong { .. } => {
                StatusCode::BAD_REQUEST
            }

            Self::NoProgram
            | Self::NotStarted(_)
            | Self::FileCutOff(_)
            | Self::NotHandedOver(_)
            | Self::Failed(_)
            | Self::Unreadable(_) => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
struct Errand<Told, Judged> {
    printer: Told,
    tests: Judged,
    work: Work,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
enum Work {
    CheckFile,
    TryMacro { name: String, gcode: String },
}

pub async fn check_file(
    app: &App,
    printer: &PrinterAsTold,
    tests: &Tests,
    file: fs::File,
) -> Result<GcodeReport, ApartError> {
    let longest = app.limits().file_checked_within;
    let done = run(app, printer, tests, Work::CheckFile, Some(file));

    timeout(longest, done)
        .await
        .unwrap_or(Err(ApartError::TookTooLong {
            seconds: longest.as_secs(),
        }))
}

pub async fn try_macro(
    app: &App,
    printer: &PrinterAsTold,
    tests: &Tests,
    name: String,
    gcode: String,
) -> Result<TriedMacro, ApartError> {
    let longest = app.limits().macro_tried_within;
    let done = run(app, printer, tests, Work::TryMacro { name, gcode }, None);

    timeout(longest, done)
        .await
        .unwrap_or(Err(ApartError::TookTooLong {
            seconds: longest.as_secs(),
        }))
}

async fn run<T: DeserializeOwned>(
    app: &App,
    printer: &PrinterAsTold,
    tests: &Tests,
    work: Work,
    file: Option<fs::File>,
) -> Result<T, ApartError> {
    let program = app.host().own_program().ok_or(ApartError::NoProgram)?;
    let limit = app.limits().report_bytes;

    let errand = Errand {
        printer,
        tests,
        work,
    };
    let mut errand = serde_json::to_vec(&errand).map_err(ApartError::NotHandedOver)?;

    errand.push(b'\n');

    let mut child = Command::new(program)
        .arg(ARGUMENT)
        .env_clear()
        .current_dir("/")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(ApartError::NotStarted)?;

    let hearing = child.stdin.take();
    let speaking = child.stdout.take();
    let mut answer = Vec::new();

    let telling = async {
        match hearing {
            Some(hearing) => tell(hearing, &errand, file).await,
            None => Ok(()),
        }
    };
    let listening = async {
        match speaking {
            Some(speaking) => {
                speaking
                    .take(limit as u64 + 1)
                    .read_to_end(&mut answer)
                    .await
            }

            None => Ok(0),
        }
    };

    let (told, _heard) = tokio::join!(telling, listening);

    told.map_err(ApartError::FileCutOff)?;

    if answer.len() > limit {
        return Err(ApartError::AnswerTooLong { limit });
    }

    let ended = child.wait().await.map_err(ApartError::NotStarted)?;

    if !ended.success() {
        return Err(why_it_failed(ended));
    }

    serde_json::from_slice(&answer).map_err(ApartError::Unreadable)
}

async fn tell(
    mut hearing: ChildStdin,
    errand: &[u8],
    file: Option<fs::File>,
) -> Result<(), io::Error> {
    if hearing.write_all(errand).await.is_err() {
        return Ok(());
    }

    let Some(file) = file else {
        return Ok(());
    };

    let mut pieces = BufReader::with_capacity(PIECE, File::from_std(file));

    match copy_buf(&mut pieces, &mut hearing).await {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => Err(error),
        Ok(_) | Err(_) => Ok(()),
    }
}

fn why_it_failed(ended: ExitStatus) -> ApartError {
    let ends_for_want_of_memory = [Signal::ABORT, Signal::KILL, Signal::SEGV]
        .map(|signal| Some(signal.as_raw()))
        .contains(&ended.signal());

    if ends_for_want_of_memory {
        ApartError::OutOfMemory
    } else {
        ApartError::Failed(ended)
    }
}
