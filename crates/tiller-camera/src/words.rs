use std::{collections::VecDeque, process::ExitStatus, time::Duration};

use parking_lot::Mutex;
use tokio::{
    io::{AsyncBufReadExt as _, AsyncRead, AsyncReadExt as _, BufReader},
    time::Instant,
};

const MOST_LINES: usize = 32;
const LONGEST_LINE: u64 = 1024;
const LONGEST_REASON: usize = 200;
const LAST_WORDS_WITHIN: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, Default)]
pub struct Secrets(Vec<String>);

impl Secrets {
    pub fn new(secrets: impl IntoIterator<Item = String>) -> Self {
        Self(
            secrets
                .into_iter()
                .filter(|secret| !secret.is_empty())
                .collect(),
        )
    }

    fn taken_out_of(&self, line: &str) -> String {
        self.0.iter().fold(line.to_owned(), |line, secret| {
            line.replace(secret.as_str(), "***")
        })
    }
}

#[derive(Debug, Default)]
pub struct Words {
    lines: Mutex<VecDeque<(Instant, String)>>,
    secrets: Secrets,
}

impl Words {
    pub fn without(secrets: Secrets) -> Self {
        Self {
            secrets,
            ..Self::default()
        }
    }

    pub async fn hear(&self, spoken: impl AsyncRead + Unpin) {
        let mut spoken = BufReader::new(spoken);
        let mut line = Vec::new();

        loop {
            line.clear();

            match (&mut spoken)
                .take(LONGEST_LINE)
                .read_until(b'\n', &mut line)
                .await
            {
                Ok(0) | Err(_) => return,
                Ok(_) => self.keep(&String::from_utf8_lossy(&line)),
            }
        }
    }

    fn keep(&self, line: &str) {
        let line = self.secrets.taken_out_of(line.trim());

        if line.is_empty() {
            return;
        }

        tracing::debug!(line, "a camera's program said");

        let mut lines = self.lines.lock();

        if lines.len() == MOST_LINES {
            lines.pop_front();
        }

        lines.push_back((Instant::now(), line));
    }

    pub fn why_it_ended(&self, program: &str, status: Option<ExitStatus>) -> String {
        let lines = self.lines.lock();
        let last = lines.back().map(|(at, _)| *at);

        let reason = lines
            .iter()
            .filter(|(at, _)| last.is_some_and(|last| last - *at <= LAST_WORDS_WITHIN))
            .find_map(|(_, line)| shortened(line));

        reason.unwrap_or_else(|| match status {
            Some(status) => format!("{program} ended without a word ({status})"),
            None => format!("{program} did nothing for too long"),
        })
    }
}

fn shortened(line: &str) -> Option<String> {
    let mut rest = line.trim();

    while let Some((_, after)) = rest
        .strip_prefix('[')
        .and_then(|inside| inside.split_once(']'))
    {
        rest = after.trim_start();
    }

    let is_only_a_warning = rest.starts_with("deprecated pixel format");

    if rest.is_empty() || is_only_a_warning {
        return None;
    }

    Some(rest.chars().take(LONGEST_REASON).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_of_the_last_words_is_the_reason() {
        let words = Words::default();

        for line in [
            "[swscaler @ 0x7f23d408f540] deprecated pixel format used, make sure",
            "[h264_nvenc @ 0x558a8dc00d40] Cannot load libcuda.so.1",
            "[vost#0:0/h264_nvenc @ 0x5] [enc:h264_nvenc @ 0x5] Error while opening encoder",
        ] {
            words.keep(line);
        }

        assert_eq!(
            words.why_it_ended("ffmpeg", None),
            "Cannot load libcuda.so.1"
        );
        assert_eq!(
            Words::default().why_it_ended("ffmpeg", None),
            "ffmpeg did nothing for too long"
        );
    }

    #[test]
    fn a_password_is_not_among_the_words() {
        let words = Words::without(Secrets::new([
            "hunter2".to_owned(),
            "hunter%32".to_owned(),
            String::new(),
        ]));

        words.keep("rtsp://me:hunter2@cam/live: 401, also hunter%32");

        assert_eq!(
            words.why_it_ended("ffmpeg", None),
            "rtsp://me:***@cam/live: 401, also ***"
        );
    }
}
