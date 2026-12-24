use std::{
    ffi::OsString,
    fs, io,
    os::fd::{AsRawFd as _, OwnedFd},
    path::Path,
    process::{ExitStatus, Stdio},
    time::Duration,
};

use rustix::{
    io::{FdFlags, fcntl_setfd},
    pipe::{PipeFlags, pipe_with},
    process::{
        Pid, Signal, kill_process, set_parent_process_death_signal, setpriority_process, setsid,
    },
};
use tokio::{
    net::unix::pipe::Receiver,
    process::{Child, Command},
    time::timeout,
};

use crate::CameraError;

const LOWEST_PRIORITY: i32 = 19;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Priority {
    #[default]
    Lowest,
    Inherited,
}

pub struct Outlet {
    written_by_the_child: OwnedFd,
    address: String,
}

impl Outlet {
    pub fn open() -> io::Result<(Self, Receiver)> {
        let (read, write) = pipe_with(PipeFlags::CLOEXEC)?;

        let outlet = Self {
            address: format!("pipe:{}", write.as_raw_fd()),
            written_by_the_child: write,
        };

        Ok((outlet, Receiver::from_owned_fd(read)?))
    }

    pub fn address(&self) -> &str {
        &self.address
    }
}

pub struct Start<'a> {
    pub name: &'static str,
    pub path: &'a Path,
    pub priority: Priority,
    pub arguments: Vec<OsString>,
    pub input: Stdio,
    pub output: Stdio,
    pub outlets: Vec<Outlet>,
}

pub fn start(start: Start<'_>) -> Result<Child, CameraError> {
    let Start {
        name,
        path,
        priority,
        arguments,
        input,
        output,
        outlets,
    } = start;

    let mut command = Command::new(path);

    command
        .args(arguments)
        .stdin(input)
        .stdout(output)
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    stay_in_the_background(&mut command, priority, outlets);

    let child = command.spawn().map_err(|source| CameraError::NotStarted {
        program: name,
        source,
    })?;

    if priority == Priority::Lowest
        && let Some(id) = child.id()
    {
        keep_its_group_in_the_background(id);
    }

    Ok(child)
}

#[allow(unsafe_code)]
fn stay_in_the_background(command: &mut Command, priority: Priority, outlets: Vec<Outlet>) {
    let before_it_runs = move || {
        setsid()?;
        set_parent_process_death_signal(Some(Signal::KILL))?;

        if priority == Priority::Lowest {
            setpriority_process(None, LOWEST_PRIORITY)?;
        }

        for outlet in &outlets {
            fcntl_setfd(&outlet.written_by_the_child, FdFlags::empty())?;
        }

        Ok(())
    };

    unsafe {
        command.pre_exec(before_it_runs);
    }
}

fn keep_its_group_in_the_background(id: u32) {
    let group = format!("/proc/{id}/autogroup");

    if let Err(error) = fs::write(group, LOWEST_PRIORITY.to_string()) {
        tracing::debug!(%error, "the group of a camera's program keeps its priority");
    }
}

pub async fn stop(child: &mut Child, patience: Duration) -> Option<ExitStatus> {
    let id = child
        .id()
        .and_then(|id| i32::try_from(id).ok())
        .and_then(Pid::from_raw);

    if let Some(id) = id {
        let _ = kill_process(id, Signal::TERM);
    }

    if let Ok(ended) = timeout(patience, child.wait()).await {
        return ended.ok();
    }

    let _ = child.start_kill();

    child.wait().await.ok()
}
