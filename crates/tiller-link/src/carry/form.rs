use std::fmt::Write as _;

use crate::LinkError;

const RANDOM_BYTES: usize = 16;

pub struct Form {
    boundary: String,
    before: Vec<u8>,
    after: Vec<u8>,
}

impl Form {
    pub fn new(name: &str, fields: &[(&'static str, String)]) -> Result<Self, LinkError> {
        let boundary = nothing_a_file_contains()?;
        let mut before = String::new();

        for (field, value) in fields {
            let _a_string_takes_everything = write!(
                before,
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"\r\n\r\n{value}\r\n"
            );
        }

        let _a_string_takes_everything = write!(
            before,
            "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; \
             filename=\"{}\"\r\nContent-Type: application/octet-stream\r\n\r\n",
            as_a_browser_writes(name)
        );

        Ok(Self {
            before: before.into_bytes(),
            after: format!("\r\n--{boundary}--\r\n").into_bytes(),
            boundary,
        })
    }

    pub fn kind(&self) -> String {
        format!("multipart/form-data; boundary={}", self.boundary)
    }

    pub fn length_around(&self) -> u64 {
        (self.before.len() + self.after.len()) as u64
    }

    pub fn before(&self) -> &[u8] {
        &self.before
    }

    pub fn after(&self) -> &[u8] {
        &self.after
    }
}

fn nothing_a_file_contains() -> Result<String, LinkError> {
    let mut random = [0; RANDOM_BYTES];

    getrandom::fill(&mut random)?;

    Ok(random.iter().fold("tiller-".to_owned(), |mut text, byte| {
        let _a_string_takes_everything = write!(text, "{byte:02x}");

        text
    }))
}

fn as_a_browser_writes(name: &str) -> String {
    name.replace('"', "%22")
        .replace('\r', "%0D")
        .replace('\n', "%0A")
}
