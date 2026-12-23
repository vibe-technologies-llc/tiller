use std::{io, path::Path, process::Stdio, time::Duration};

use tokio::{
    io::{AsyncRead, AsyncReadExt as _},
    process::Command,
    time::timeout,
};

use crate::{services::SUFFIX, tree::Tree};

const PROGRAM: &str = "usr/bin/journalctl";
const NEWEST_LINES: &str = "--lines=5000";
const NEWEST_BYTES: usize = 2 * 1024 * 1024;
const READ_AT_ONCE: usize = 64 * 1024;
const LONGEST_ANSWER: Duration = Duration::from_secs(10);

pub async fn read(tree: &Tree, unit: &str) -> Option<Vec<u8>> {
    if !tree.has(PROGRAM) {
        return None;
    }

    timeout(LONGEST_ANSWER, ask(&tree.path(PROGRAM), unit))
        .await
        .ok()?
        .ok()?
        .filter(|told| !told.is_empty())
}

async fn ask(program: &Path, unit: &str) -> io::Result<Option<Vec<u8>>> {
    let mut asked = Command::new(program)
        .args(["--unit", &format!("{unit}{SUFFIX}"), NEWEST_LINES])
        .args(["--output=short-iso", "--no-pager", "--quiet"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;

    let Some(answer) = asked.stdout.take() else {
        return Ok(None);
    };

    let told = newest_lines(answer, NEWEST_BYTES).await?;
    let ended = asked.wait().await?;

    Ok(ended.success().then_some(told))
}

async fn newest_lines(mut answer: impl AsyncRead + Unpin, most: usize) -> io::Result<Vec<u8>> {
    let mut chunk = vec![0; READ_AT_ONCE];
    let mut told = Vec::new();
    let mut is_cut = false;

    loop {
        let length = answer.read(&mut chunk).await?;

        if length == 0 || told.len() >= 2 * most {
            is_cut |= told.len() > most;
            told.drain(..told.len().saturating_sub(most));
        }

        if length == 0 {
            break;
        }

        told.extend_from_slice(&chunk[..length]);
    }

    if is_cut {
        let end_of_the_cut_line = told.iter().position(|&byte| byte == b'\n');

        told.drain(..end_of_the_cut_line.map_or(told.len(), |end| end + 1));
    }

    Ok(told)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_whole_lines_from_the_end_are_kept() {
        let long = "a line of the journal\n".repeat(50_000);

        let kept = newest_lines(long.as_bytes(), 1000).await.unwrap();
        let short = newest_lines(&b"one\ntwo\n"[..], 1000).await.unwrap();

        assert!(kept.len() <= 1000);
        assert!(kept.starts_with(b"a line of the journal\n"));
        assert!(long.as_bytes().ends_with(&kept));
        assert_eq!(short, b"one\ntwo\n");
    }
}
