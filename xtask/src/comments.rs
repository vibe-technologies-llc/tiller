use std::{
    fs,
    path::{Path, PathBuf},
    thread,
};

use crate::error::XtaskError;

const SKIPPED_DIRECTORY_NAMES: [&str; 3] = ["target", "dist", ".git"];
const SKIPPED_PATHS: [&str; 1] = [".claude/worktrees"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Language {
    Rust,
    Toml,
    Css,
}

impl Language {
    fn of(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()? {
            "rs" => Some(Self::Rust),
            "toml" => Some(Self::Toml),
            "css" => Some(Self::Css),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub path: PathBuf,
    pub line: usize,
    pub text: String,
}

pub fn scan_tree(root: &Path) -> Result<Vec<Finding>, XtaskError> {
    let mut files = Vec::new();

    collect(root, Path::new(""), &mut files)?;

    let workers = thread::available_parallelism()
        .map_or(1, std::num::NonZeroUsize::get)
        .min(files.len().max(1));
    let chunk_size = files.len().div_ceil(workers);

    let groups: Vec<Result<Vec<Finding>, XtaskError>> = thread::scope(|scope| {
        let handles = files
            .chunks(chunk_size)
            .map(|chunk| {
                scope.spawn(move || {
                    let mut found = Vec::new();

                    for relative in chunk {
                        found.extend(scan_file(&root.join(relative), relative)?);
                    }

                    Ok(found)
                })
            })
            .collect::<Vec<_>>();

        handles
            .into_iter()
            .map(|handle| handle.join().expect("comment scan thread panicked"))
            .collect()
    });

    let mut findings = Vec::new();

    for group in groups {
        findings.extend(group?);
    }

    Ok(findings)
}

pub fn scan_files(files: &[PathBuf]) -> Result<Vec<Finding>, XtaskError> {
    let mut findings = Vec::new();

    for file in files {
        findings.extend(scan_file(file, file)?);
    }

    Ok(findings)
}

fn collect(root: &Path, relative: &Path, files: &mut Vec<PathBuf>) -> Result<(), XtaskError> {
    let directory = root.join(relative);
    let entries = fs::read_dir(&directory).map_err(|source| XtaskError::ListDirectory {
        path: directory.clone(),
        source,
    })?;

    let mut children = Vec::new();

    for entry in entries {
        let entry = entry.map_err(|source| XtaskError::ListDirectory {
            path: directory.clone(),
            source,
        })?;
        let file_type = entry
            .file_type()
            .map_err(|source| XtaskError::ListDirectory {
                path: directory.clone(),
                source,
            })?;

        children.push((relative.join(entry.file_name()), file_type));
    }

    children.sort_by(|left, right| left.0.cmp(&right.0));

    for (child, file_type) in children {
        if file_type.is_dir() && !is_skipped(&child) {
            collect(root, &child, files)?;
        } else if file_type.is_file() && Language::of(&child).is_some() {
            files.push(child);
        }
    }

    Ok(())
}

fn is_skipped(relative: &Path) -> bool {
    let named_skip = relative
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| SKIPPED_DIRECTORY_NAMES.contains(&name));

    named_skip
        || SKIPPED_PATHS
            .iter()
            .any(|skipped| relative == Path::new(skipped))
}

fn scan_file(path: &Path, shown: &Path) -> Result<Vec<Finding>, XtaskError> {
    let Some(language) = Language::of(path) else {
        return Ok(Vec::new());
    };

    let bytes = fs::read(path).map_err(|source| XtaskError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    let text = String::from_utf8_lossy(&bytes);

    Ok(comment_lines(&text, language)
        .into_iter()
        .map(|line| Finding {
            path: shown.to_path_buf(),
            line,
            text: text.lines().nth(line - 1).unwrap_or_default().to_owned(),
        })
        .collect())
}

pub fn comment_lines(text: &str, language: Language) -> Vec<usize> {
    let mut rust = RustState::Code;
    let mut toml = TomlState::Code;

    text.split_inclusive('\n')
        .enumerate()
        .filter(|(_, line)| match language {
            Language::Rust => rust_line_has_comment(line, &mut rust),
            Language::Toml => toml_line_has_comment(line, &mut toml),
            Language::Css => line.contains("/*"),
        })
        .map(|(index, _)| index + 1)
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RustState {
    Code,
    Str,
    Raw { hashes: usize },
}

fn rust_line_has_comment(line: &str, state: &mut RustState) -> bool {
    let bytes = line.as_bytes();
    let mut index = 0;

    while index < bytes.len() {
        let rest = &bytes[index..];

        match *state {
            RustState::Raw { hashes } => {
                let Some(end) = find_raw_end(rest, hashes) else {
                    return false;
                };

                index += end;
                *state = RustState::Code;
            }

            RustState::Str => match rest[0] {
                b'\\' => index += 2,

                b'"' => {
                    index += 1;
                    *state = RustState::Code;
                }

                _ => index += 1,
            },

            RustState::Code => match rest[0] {
                b'r' => {
                    if let Some((hashes, used)) = raw_string_start(rest) {
                        index += used;
                        *state = RustState::Raw { hashes };
                    } else {
                        index += 1;
                    }
                }

                b'"' => {
                    index += 1;
                    *state = RustState::Str;
                }

                b'\'' => {
                    if let Some(used) = char_literal_end(&line[index..]) {
                        index += used;
                    } else {
                        index += 1;
                    }
                }

                b'/' if rest.len() >= 2 && matches!(rest[1], b'/' | b'*') => return true,
                _ => index += 1,
            },
        }
    }

    false
}

fn find_raw_end(bytes: &[u8], hashes: usize) -> Option<usize> {
    let mut index = 0;

    while index + hashes < bytes.len() {
        if bytes[index] == b'"'
            && bytes[index + 1..index + 1 + hashes]
                .iter()
                .all(|byte| *byte == b'#')
        {
            return Some(index + 1 + hashes);
        }

        index += 1;
    }

    None
}

fn raw_string_start(bytes: &[u8]) -> Option<(usize, usize)> {
    let after_r = &bytes[1..];
    let hashes = after_r.iter().take_while(|byte| **byte == b'#').count();

    if after_r.get(hashes) == Some(&b'"') {
        Some((hashes, 2 + hashes))
    } else {
        None
    }
}

fn char_literal_end(text: &str) -> Option<usize> {
    let body = text.strip_prefix('\'')?;

    let after = if let Some(escaped) = body.strip_prefix('\\') {
        if let Some(unicode) = escaped.strip_prefix("u{") {
            &unicode[unicode.find('}')? + 1..]
        } else {
            let mut chars = escaped.chars();

            if chars.next()? == '\n' {
                return None;
            }
            chars.as_str()
        }
    } else {
        let mut chars = body.chars();

        if matches!(chars.next()?, '\'' | '\\') {
            return None;
        }
        chars.as_str()
    };

    let tail = after.strip_prefix('\'')?;

    Some(text.len() - tail.len())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TomlState {
    Code,
    Basic,
    Literal,
    MultiBasic,
    MultiLiteral,
}

fn toml_line_has_comment(line: &str, state: &mut TomlState) -> bool {
    const TRIPLE_BASIC: &[u8] = b"\"\"\"";
    const TRIPLE_LITERAL: &[u8] = b"'''";

    let bytes = line.as_bytes();
    let mut index = 0;

    while index < bytes.len() {
        let rest = &bytes[index..];
        let byte = rest[0];

        match *state {
            TomlState::Basic => match byte {
                b'\\' => index += 1,
                b'"' => *state = TomlState::Code,
                _ => {}
            },

            TomlState::Literal => {
                if byte == b'\'' {
                    *state = TomlState::Code;
                }
            }

            TomlState::MultiBasic => {
                if byte == b'\\' {
                    index += 1;
                } else if rest.starts_with(TRIPLE_BASIC) {
                    *state = TomlState::Code;
                    index += 2;
                }
            }

            TomlState::MultiLiteral => {
                if rest.starts_with(TRIPLE_LITERAL) {
                    *state = TomlState::Code;
                    index += 2;
                }
            }

            TomlState::Code => {
                if rest.starts_with(TRIPLE_BASIC) {
                    *state = TomlState::MultiBasic;
                    index += 2;
                } else if rest.starts_with(TRIPLE_LITERAL) {
                    *state = TomlState::MultiLiteral;
                    index += 2;
                } else if byte == b'"' {
                    *state = TomlState::Basic;
                } else if byte == b'\'' {
                    *state = TomlState::Literal;
                } else if byte == b'#' {
                    return true;
                }
            }
        }

        index += 1;
    }

    if matches!(*state, TomlState::Basic | TomlState::Literal) {
        *state = TomlState::Code;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rust(text: &str) -> Vec<usize> {
        comment_lines(text, Language::Rust)
    }

    fn toml(text: &str) -> Vec<usize> {
        comment_lines(text, Language::Toml)
    }

    #[test]
    fn rust_comments_are_found_on_their_lines() {
        let source = "fn a() {}\n// line\nlet b = 1; /* block */\n/// doc\n//! inner\n";

        assert_eq!(rust(source), [2, 3, 4, 5]);
    }

    #[test]
    fn rust_strings_hide_comment_markers() {
        let sources = [
            "let url = \"https://example.org\";\n",
            "let escaped = \"a \\\" // b\";\n",
            "let quote = '\"'; let s = \"//\";\n",
            "let byte = b'\"'; let s = b\"/*\";\n",
            "let c = '\\u{1F600}'; let s = \"//\";\n",
            "fn f<'a>(x: &'a str) {}\n",
        ];

        for source in sources {
            assert_eq!(rust(source), Vec::<usize>::new(), "{source}");
        }
    }

    #[test]
    fn rust_strings_span_lines() {
        let source = "let s = \"first\n// still the string\nend\"; // after\n";

        assert_eq!(rust(source), [3]);
    }

    #[test]
    fn rust_raw_strings_end_at_their_own_hashes() {
        let source = "let s = r#\"a \"// b\"\n// inside\n\"#; // after\nlet t = r\"//\";\n";

        assert_eq!(rust(source), [3]);
    }

    #[test]
    fn toml_comments_are_found_outside_strings() {
        let source = "a = 1 # trailing\nb = \"#not\"\nc = '#not'\n# whole line\n";

        assert_eq!(toml(source), [1, 4]);
    }

    #[test]
    fn toml_multiline_strings_hide_comment_markers() {
        let source = "a = \"\"\"\n# text\n\"\"\"\nb = '''\n# text\n''' # after\n";

        assert_eq!(toml(source), [6]);
    }

    #[test]
    fn css_comments_are_found() {
        let source = "a { color: red; }\n/* note */\n";

        assert_eq!(comment_lines(source, Language::Css), [2]);
    }

    #[test]
    fn language_follows_the_extension() {
        assert_eq!(Language::of(Path::new("a.rs")), Some(Language::Rust));
        assert_eq!(Language::of(Path::new("Cargo.toml")), Some(Language::Toml));
        assert_eq!(Language::of(Path::new("README.md")), None);
    }

    #[test]
    fn skipped_directories_are_named_or_rooted() {
        assert!(is_skipped(Path::new("target")));
        assert!(is_skipped(Path::new("fuzz/target")));
        assert!(is_skipped(Path::new("dist")));
        assert!(is_skipped(Path::new(".claude/worktrees")));
        assert!(!is_skipped(Path::new("crates/tiller-client")));
    }
}
