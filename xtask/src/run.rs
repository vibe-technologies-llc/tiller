use std::process::Command;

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
