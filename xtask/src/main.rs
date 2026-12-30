mod check;
mod comments;
mod error;
mod ios;
mod run;
mod web;

use std::{
    env,
    error::Error as _,
    path::{Path, PathBuf},
    process::ExitCode,
};

use crate::{comments::Finding, error::XtaskError};

const COMMENTS_FOUND: u8 = 1;
const COULD_NOT_RUN: u8 = 2;

fn main() -> ExitCode {
    match run(env::args().skip(1)) {
        Ok(()) => ExitCode::SUCCESS,

        Err(error) => {
            eprintln!("xtask: {error}");

            let mut cause = error.source();

            while let Some(reason) = cause {
                eprintln!("  because {reason}");
                cause = reason.source();
            }

            ExitCode::from(match error {
                XtaskError::Comments(_) => COMMENTS_FOUND,
                _ => COULD_NOT_RUN,
            })
        }
    }
}

fn run(mut arguments: impl Iterator<Item = String>) -> Result<(), XtaskError> {
    let command = arguments.next().ok_or(XtaskError::CommandMissing)?;

    match command.as_str() {
        "check" => check::check(),
        "web" => web::build(arguments.next().as_deref()),
        "install-ios" => ios::install(arguments.next().as_deref()),
        "comments" => look_for_comments(&arguments.map(PathBuf::from).collect::<Vec<_>>()),
        _ => Err(XtaskError::UnknownCommand(command)),
    }
}

fn look_for_comments(files: &[PathBuf]) -> Result<(), XtaskError> {
    let findings = if files.is_empty() {
        comments::scan_tree(Path::new("."))?
    } else {
        comments::scan_files(files)?
    };

    for Finding { path, line, text } in &findings {
        println!("{}:{line}: {}", path.display(), text.trim());
    }

    if findings.is_empty() {
        Ok(())
    } else {
        Err(XtaskError::Comments(findings.len()))
    }
}
