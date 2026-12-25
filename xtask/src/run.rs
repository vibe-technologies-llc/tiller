use std::process::{Command, Stdio};

use crate::error::XtaskError;

pub fn run(program: &str, arguments: &[&str]) -> Result<(), XtaskError> {
    let command = format!("{program} {}", arguments.join(" "));

    println!("==> {command}");

    let status = Command::new(program)
        .args(arguments)
        .status()
        .map_err(|source| XtaskError::Start {
            command: command.clone(),
            source,
        })?;

    if status.success() {
        Ok(())
    } else {
        Err(XtaskError::Failed { command, status })
    }
}

pub struct Captured {
    pub command: String,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub result: Result<(), XtaskError>,
}

pub fn run_captured(program: &str, arguments: &[&str]) -> Captured {
    let command = format!("{program} {}", arguments.join(" "));

    match Command::new(program)
        .args(arguments)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
    {
        Ok(output) => {
            let result = if output.status.success() {
                Ok(())
            } else {
                Err(XtaskError::Failed {
                    command: command.clone(),
                    status: output.status,
                })
            };

            Captured {
                command,
                stdout: output.stdout,
                stderr: output.stderr,
                result,
            }
        }

        Err(source) => Captured {
            command: command.clone(),
            stdout: Vec::new(),
            stderr: Vec::new(),
            result: Err(XtaskError::Start { command, source }),
        },
    }
}
