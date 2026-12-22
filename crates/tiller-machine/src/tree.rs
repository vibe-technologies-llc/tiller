use std::{
    fs,
    path::{Path, PathBuf},
    str::FromStr,
};

#[derive(Clone, Debug)]
pub struct Tree {
    root: PathBuf,
}

impl Tree {
    pub fn at(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn path(&self, inside: impl AsRef<Path>) -> PathBuf {
        self.root.join(inside)
    }

    pub fn has(&self, inside: impl AsRef<Path>) -> bool {
        self.path(inside).exists()
    }

    pub fn text(&self, inside: impl AsRef<Path>) -> Option<String> {
        let bytes = fs::read(self.path(inside)).ok()?;

        Some(String::from_utf8_lossy(&bytes).into_owned())
    }

    pub fn line(&self, inside: impl AsRef<Path>) -> Option<String> {
        let text = self.text(inside)?;
        let line = text.trim_matches(|sign: char| sign.is_whitespace() || sign == '\0');

        (!line.is_empty()).then(|| line.to_owned())
    }

    pub fn number<T: FromStr>(&self, inside: impl AsRef<Path>) -> Option<T> {
        self.line(inside)?.parse().ok()
    }

    pub fn hex(&self, inside: impl AsRef<Path>) -> Option<u64> {
        hex(&self.line(inside)?)
    }

    pub fn names(&self, folder: impl AsRef<Path>) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.path(folder)) else {
            return Vec::new();
        };
        let mut names = entries
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .collect::<Vec<_>>();

        names.sort_unstable();
        names
    }

    pub fn resolved(&self, inside: impl AsRef<Path>) -> Option<PathBuf> {
        self.path(inside).canonicalize().ok()
    }

    pub fn name_linked_to(&self, link: impl AsRef<Path>) -> Option<String> {
        let target = fs::read_link(self.path(link)).ok()?;

        Some(target.file_name()?.to_str()?.to_owned())
    }
}

pub fn hex(text: &str) -> Option<u64> {
    u64::from_str_radix(text.trim().trim_start_matches("0x"), 16).ok()
}

pub fn fields(text: &str, separator: char) -> impl Iterator<Item = (&str, &str)> {
    text.lines()
        .filter_map(move |line| line.split_once(separator))
        .map(|(name, value)| (name.trim(), value.trim()))
}

pub fn field<'a>(text: &'a str, wanted: &str) -> Option<&'a str> {
    fields(text, ':')
        .find(|(name, value)| *name == wanted && !value.is_empty())
        .map(|(_, value)| value)
}
