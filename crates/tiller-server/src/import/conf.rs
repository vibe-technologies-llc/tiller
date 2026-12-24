use std::{
    collections::BTreeMap,
    fs::{self, File},
    io::Read as _,
    path::{Component, Path, PathBuf},
};

use tiller_config::home_folder;
use tiller_macros::{is_magic, is_matched};

use super::{ImportError, LeftOut};

const LARGEST_FILE: u64 = 1024 * 1024;
const MOST_FILES: usize = 512;
const WIDTH_OF_A_TAB: usize = 4;
const COMMENTS: [char; 2] = ['#', ';'];
const BEFORE_A_VALUE: [char; 2] = [':', '='];
const INCLUDE: &str = "include ";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Comments {
    AlsoBehindAValue,
    OnLinesOfTheirOwn,
}

pub type Options = BTreeMap<String, String>;

#[derive(Debug, Default)]
pub struct Conf {
    sections: Vec<(String, Options)>,
    pub files: Vec<PathBuf>,
    pub left_out: Vec<LeftOut>,
}

impl Conf {
    pub fn read(path: &Path) -> Result<Self, ImportError> {
        let mut conf = Self::default();

        conf.take_in(path, &mut Vec::new())?;

        Ok(conf)
    }

    pub fn sections(&self) -> &[(String, Options)] {
        &self.sections
    }

    pub fn section(&self, name: &str) -> Option<&Options> {
        self.sections
            .iter()
            .find(|(section, _)| section == name)
            .map(|(_, options)| options)
    }

    fn take_in(&mut self, path: &Path, within: &mut Vec<PathBuf>) -> Result<(), ImportError> {
        if self.files.len() >= MOST_FILES {
            return Err(ImportError::TooManyFiles { limit: MOST_FILES });
        }

        let text = text_of(path)?;
        let itself = fs::canonicalize(path).map_err(|source| ImportError::FileUnreadable {
            path: path.to_owned(),
            source,
        })?;

        if within.contains(&itself) {
            return Err(ImportError::IncludesItself {
                path: path.to_owned(),
            });
        }

        within.push(itself);
        self.files.push(path.to_owned());

        for part in parts_of(path, &text, Comments::AlsoBehindAValue)? {
            match part {
                Part::Section(name, options) => self.add(name, options),

                Part::Include(wanted) => {
                    let found = files_meant_by(&wanted, path);

                    if found.is_empty() {
                        self.left_out.push(LeftOut::new(
                            format!("[include {wanted}]"),
                            "there is no such file",
                        ));
                    }

                    for file in found {
                        self.take_in(&file, within)?;
                    }
                }
            }
        }

        within.pop();

        Ok(())
    }

    fn add(&mut self, name: String, options: Options) {
        match self.sections.iter_mut().find(|(known, _)| *known == name) {
            Some((_, known)) => known.extend(options),
            None => self.sections.push((name, options)),
        }
    }
}

pub fn text_of(path: &Path) -> Result<String, ImportError> {
    let unreadable = |source| ImportError::FileUnreadable {
        path: path.to_owned(),
        source,
    };

    let mut text = String::new();
    let file = File::open(path).map_err(unreadable)?;

    if !file.metadata().map_err(unreadable)?.is_file() {
        return Err(ImportError::NotAFile {
            path: path.to_owned(),
        });
    }

    let read = file
        .take(LARGEST_FILE + 1)
        .read_to_string(&mut text)
        .map_err(unreadable)?;

    if u64::try_from(read).is_ok_and(|read| read > LARGEST_FILE) {
        return Err(ImportError::FileTooLarge {
            path: path.to_owned(),
            limit: LARGEST_FILE,
        });
    }

    Ok(text)
}

#[derive(Debug, PartialEq, Eq)]
pub enum Part {
    Section(String, Options),
    Include(String),
}

pub fn parts_of(path: &Path, text: &str, comments: Comments) -> Result<Vec<Part>, ImportError> {
    let mut parts = Vec::new();
    let mut last_option: Option<(usize, String)> = None;

    for (at, line) in text.lines().enumerate() {
        let Some(line) = read_line(line, comments) else {
            continue;
        };

        let written = line.trim_start();
        let indent = line.len() - written.len();
        let written = written.trim_end();

        if let Some((begins_at, option)) = &last_option
            && indent > *begins_at
        {
            if let Some(Part::Section(_, options)) = parts.last_mut()
                && let Some(value) = options.get_mut(option)
            {
                value.push('\n');
                value.push_str(written);
            }

            continue;
        }

        if let Some(name) = name_of_a_section(written) {
            parts.push(match name.strip_prefix(INCLUDE) {
                Some(wanted) => Part::Include(wanted.trim().to_owned()),
                None => Part::Section(name.to_owned(), Options::new()),
            });
            last_option = None;
            continue;
        }

        let misplaced = || ImportError::LineNotUnderstood {
            path: path.to_owned(),
            line: at + 1,
        };

        let (option, value) = written
            .split_once(BEFORE_A_VALUE)
            .map(|(option, value)| (option.trim().to_lowercase(), value.trim().to_owned()))
            .ok_or_else(misplaced)?;
        let Some(Part::Section(_, options)) = parts.last_mut() else {
            return Err(misplaced());
        };

        last_option = Some((indent, option.clone()));
        options.insert(option, value);
    }

    Ok(parts)
}

fn read_line(line: &str, comments: Comments) -> Option<String> {
    let written = line.trim_start();

    if written.is_empty() || written.starts_with(COMMENTS) {
        return None;
    }

    let line = with_spaces_for_tabs(line);

    if comments == Comments::OnLinesOfTheirOwn {
        return Some(line);
    }

    let is_a_comment =
        |(at, sign): &(usize, char)| COMMENTS.contains(sign) && line[..*at].ends_with(' ');
    let end = line
        .char_indices()
        .find(is_a_comment)
        .map_or(line.len(), |(at, _)| line[..at].trim_end_matches(' ').len());

    Some(line[..end].replace(" \\#", " #").replace(" \\;", " ;"))
}

fn with_spaces_for_tabs(line: &str) -> String {
    let mut spaced = String::with_capacity(line.len());
    let mut column = 0;

    for sign in line.chars() {
        if sign == '\t' {
            let width = WIDTH_OF_A_TAB - column % WIDTH_OF_A_TAB;

            spaced.extend(std::iter::repeat_n(' ', width));
            column += width;
        } else {
            spaced.push(sign);
            column += 1;
        }
    }

    spaced
}

fn name_of_a_section(written: &str) -> Option<&str> {
    let (name, _) = written.strip_prefix('[')?.split_once(']')?;

    Some(name).filter(|name| !name.is_empty())
}

pub fn from_home(path: &str) -> PathBuf {
    let Some(rest) = path.strip_prefix('~') else {
        return path.into();
    };

    match home_folder() {
        Some(home) if rest.is_empty() => home,
        Some(home) if rest.starts_with('/') => home.join(rest.trim_start_matches('/')),
        _ => path.into(),
    }
}

fn files_meant_by(wanted: &str, by: &Path) -> Vec<PathBuf> {
    let beside = by.parent().unwrap_or(Path::new(""));
    let whole = beside.join(from_home(wanted));

    whole
        .components()
        .fold(vec![PathBuf::new()], |found, component| {
            let name = component.as_os_str().to_str().unwrap_or_default();

            if matches!(component, Component::Normal(_)) && is_magic(name) {
                found
                    .iter()
                    .flat_map(|folder| names_matching(folder, name))
                    .collect()
            } else {
                found
                    .into_iter()
                    .map(|folder| folder.join(component))
                    .collect()
            }
        })
        .into_iter()
        .filter(|file| file.is_file())
        .take(MOST_FILES + 1)
        .collect()
}

fn names_matching(folder: &Path, pattern: &str) -> Vec<PathBuf> {
    let mut found = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| is_matched(pattern, name))
        })
        .map(|entry| entry.path())
        .collect::<Vec<_>>();

    found.sort();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sections_of(text: &str) -> Vec<(String, Options)> {
        parts_of(
            Path::new("moonraker.conf"),
            text,
            Comments::AlsoBehindAValue,
        )
        .unwrap()
        .into_iter()
        .map(|part| match part {
            Part::Section(name, options) => (name, options),
            Part::Include(wanted) => (format!("include {wanted}"), Options::new()),
        })
        .collect()
    }

    fn options(written: &[(&str, &str)]) -> Options {
        written
            .iter()
            .map(|(option, value)| ((*option).to_owned(), (*value).to_owned()))
            .collect()
    }

    #[test]
    fn a_line_is_read_as_moonraker_reads_it() {
        let read = sections_of(
            "# a comment\n[server] # of ours\nHost = 0.0.0.0\n\
             opt_one: http://this.is/#not-a-comment\n\
             opt_two: this is also \\# not a comment\n\
             opt_three: a value   # a comment\n\
             opt_four: a pin;nothing left out ; but this\n\
             \n[authorization]\ntrusted_clients:\n  10.0.0.0/8 # home\n\n  # none\n\t127.0.0.1\n\
             cors_domains:\n",
        );

        assert_eq!(
            read,
            [
                (
                    "server".to_owned(),
                    options(&[
                        ("host", "0.0.0.0"),
                        ("opt_one", "http://this.is/#not-a-comment"),
                        ("opt_two", "this is also # not a comment"),
                        ("opt_three", "a value"),
                        ("opt_four", "a pin;nothing left out"),
                    ])
                ),
                (
                    "authorization".to_owned(),
                    options(&[
                        ("trusted_clients", "\n10.0.0.0/8\n127.0.0.1"),
                        ("cors_domains", ""),
                    ])
                ),
            ]
        );
    }

    #[test]
    fn a_line_that_is_nothing_is_named_with_its_place() {
        for (text, wrong) in [("host: 1\n", 1), ("[server]\n\nnothing\n", 3)] {
            let refused = parts_of(
                Path::new("moonraker.conf"),
                text,
                Comments::AlsoBehindAValue,
            )
            .unwrap_err();

            assert!(
                matches!(refused, ImportError::LineNotUnderstood { line, .. } if line == wrong),
                "{text}"
            );
        }
    }

    #[test]
    fn included_files_are_read_where_they_are_named_and_later_ones_win() {
        let folder = tempfile::tempdir().unwrap();
        let at = |name: &str| folder.path().join(name);

        fs::create_dir(at("extra")).unwrap();
        fs::write(
            at("moonraker.conf"),
            "[server]\nport: 1\n[include extra/*.conf]\n[include none.conf]\n[data_store]\n",
        )
        .unwrap();
        fs::write(at("extra/b.conf"), "[server]\nport: 3\n").unwrap();
        fs::write(at("extra/a.conf"), "[server]\nport: 2\nhost: ::\n").unwrap();
        fs::write(at("extra/a.txt"), "nothing of ours").unwrap();

        let conf = Conf::read(&at("moonraker.conf")).unwrap();

        assert_eq!(
            conf.section("server"),
            Some(&options(&[("host", "::"), ("port", "3")]))
        );
        assert_eq!(conf.files.len(), 3);
        assert_eq!(conf.left_out[0].place, "[include none.conf]");
    }

    #[test]
    fn a_file_that_includes_itself_ends_the_reading() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("moonraker.conf");

        fs::write(&path, "[include ./moonraker.conf]\n").unwrap();

        assert!(matches!(
            Conf::read(&path),
            Err(ImportError::IncludesItself { .. })
        ));
    }

    #[test]
    fn neither_a_folder_nor_a_huge_file_is_read() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("moonraker.conf");

        fs::write(&path, "#".repeat(2 * 1024 * 1024)).unwrap();

        assert!(matches!(
            Conf::read(&path),
            Err(ImportError::FileTooLarge { .. })
        ));
        assert!(matches!(
            Conf::read(folder.path()),
            Err(ImportError::NotAFile { .. })
        ));
    }
}
