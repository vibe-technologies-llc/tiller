use std::collections::HashSet;

use super::{
    folder::ConfigFolder,
    pattern::{Pattern, is_magic, is_matched},
    section::Section,
    text::{ConfigText, Item, TextFault},
};
use crate::ConfigFault;

const MOST_FILES: usize = 512;
const MOST_FAULTS: usize = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadFile {
    pub path: String,
    pub bytes: Vec<u8>,
}

impl ReadFile {
    pub fn text(&self) -> Option<&str> {
        str::from_utf8(&self.bytes).ok()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundSection {
    pub file: String,
    pub section: Section,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WholeConfig {
    pub files: Vec<ReadFile>,
    pub sections: Vec<FoundSection>,
    pub faults: Vec<ConfigFault>,
    included: HashSet<Pattern>,
    read: usize,
    misses_sections: bool,
}

impl WholeConfig {
    pub fn read(folder: &impl ConfigFolder, main: &str) -> Self {
        let mut whole = Self::default();

        whole.take_in(folder, main, None, &mut Vec::new());
        whole
    }

    pub fn file(&self, path: &str) -> Option<&ReadFile> {
        self.files.iter().find(|file| file.path == path)
    }

    pub fn has_seen_everything(&self) -> bool {
        !self.misses_sections
    }

    pub fn includes(&self, path: &str) -> bool {
        self.included.iter().any(|pattern| pattern.takes_in(path))
    }

    pub fn files_with(&self, is_wanted: impl Fn(&Section) -> bool) -> Vec<&str> {
        let mut files = Vec::new();

        for found in &self.sections {
            if is_wanted(&found.section) && !files.contains(&found.file.as_str()) {
                files.push(found.file.as_str());
            }
        }

        files
    }

    fn take_in(
        &mut self,
        folder: &impl ConfigFolder,
        path: &str,
        named_in: Option<&str>,
        above: &mut Vec<String>,
    ) {
        if above.iter().any(|file| file == path) {
            self.fault(ConfigFault::IncludedInItself(path.to_owned()));
            return;
        }

        if self.read == MOST_FILES {
            self.fault(ConfigFault::TooManyFiles { limit: MOST_FILES });
            return;
        }

        self.read += 1;

        let bytes = match folder.read(path) {
            Ok(Some(bytes)) => bytes,

            Ok(None) => {
                self.fault(match named_in {
                    None => ConfigFault::Missing(path.to_owned()),
                    Some(file) => ConfigFault::IncludeMissing {
                        file: file.to_owned(),
                        included: path.to_owned(),
                    },
                });
                return;
            }

            Err(refusal) => {
                self.fault(ConfigFault::Refused {
                    file: path.to_owned(),
                    why: refusal.to_string(),
                });
                return;
            }
        };

        if str::from_utf8(&bytes).is_err() {
            self.fault(ConfigFault::NotText(path.to_owned()));
        }

        let read = ConfigText::read(&String::from_utf8_lossy(&bytes));

        if self.file(path).is_none() {
            self.files.push(ReadFile {
                path: path.to_owned(),
                bytes,
            });
        }

        for fault in read.faults {
            self.fault(match fault {
                TextFault::OutsideOfSections { line } => ConfigFault::OutsideOfSections {
                    file: path.to_owned(),
                    line,
                },
                TextFault::WithoutAValue { line } => ConfigFault::WithoutAValue {
                    file: path.to_owned(),
                    line,
                },
            });
        }

        above.push(path.to_owned());

        for item in read.items {
            match item {
                Item::Section(section) => self.sections.push(FoundSection {
                    file: path.to_owned(),
                    section,
                }),
                Item::Include { spec, .. } => self.follow(folder, path, &spec, above),
            }
        }

        above.pop();
    }

    fn follow(
        &mut self,
        folder: &impl ConfigFolder,
        file: &str,
        spec: &str,
        above: &mut Vec<String>,
    ) {
        let pattern = if spec.starts_with('/') {
            folder
                .inside(spec)
                .and_then(|path| Pattern::from_the_top(&path))
        } else {
            Pattern::beside(file, spec)
        };

        let Some(pattern) = pattern else {
            self.fault(ConfigFault::IncludeOutside {
                file: file.to_owned(),
                included: spec.to_owned(),
            });
            return;
        };

        if let Some(path) = pattern.path_unless_magic() {
            self.note(pattern);
            self.take_in(folder, &path, Some(file), above);
            return;
        }

        let found = self.matching(folder, &pattern);

        self.note(pattern);

        for path in found {
            self.take_in(folder, &path, Some(file), above);
        }
    }

    fn matching(&mut self, folder: &impl ConfigFolder, pattern: &Pattern) -> Vec<String> {
        let mut reached = vec![String::new()];
        let mut has_been_magic = false;

        for part in pattern.parts() {
            has_been_magic |= is_magic(part);

            let mut below = Vec::new();

            for above in &reached {
                if !has_been_magic {
                    below.push(joined(above, part));
                    continue;
                }

                match folder.names_in(above) {
                    Ok(names) => below.extend(
                        names
                            .iter()
                            .filter(|name| is_matched(part, name))
                            .map(|name| joined(above, name)),
                    ),

                    Err(refusal) => self.fault(ConfigFault::Refused {
                        file: above.clone(),
                        why: refusal.to_string(),
                    }),
                }
            }

            reached = below;
        }

        reached.sort();
        reached
    }

    fn note(&mut self, pattern: Pattern) {
        self.included.insert(pattern);
    }

    fn fault(&mut self, fault: ConfigFault) {
        self.misses_sections |= fault.hides_sections();

        if self.faults.len() > MOST_FAULTS || self.faults.contains(&fault) {
            return;
        }

        self.faults.push(if self.faults.len() == MOST_FAULTS {
            ConfigFault::TooManyFaults { limit: MOST_FAULTS }
        } else {
            fault
        });
    }
}

fn joined(folder: &str, name: &str) -> String {
    if folder.is_empty() {
        name.to_owned()
    } else {
        format!("{folder}/{name}")
    }
}
