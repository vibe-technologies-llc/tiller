use std::{collections::BTreeMap, ops::Range};

use crate::FilePath;

const MOST_FILES: usize = 200;
const SECTION: &str = "gcode_macro ";
const OPTION: &str = "gcode";
const INCLUDE: &str = "include ";
const COMMENTS: [u8; 2] = *b"#;";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Need {
    Folder(FilePath),
    File(FilePath),
    Found(MacroPlace),
    NotFound,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MacroPlace {
    pub file: FilePath,
    pub value: Range<usize>,
}

#[derive(Debug)]
pub struct MacroHunt {
    main: FilePath,
    name: String,
    files: BTreeMap<FilePath, Option<Vec<u8>>>,
    folders: BTreeMap<FilePath, Vec<String>>,
}

#[derive(Debug, PartialEq, Eq)]
enum Item {
    Include(String),
    Macro(Range<usize>),
}

struct Walk {
    above: Vec<FilePath>,
    last: Option<MacroPlace>,
    left: usize,
}

impl MacroHunt {
    pub fn new(main: FilePath, name: &str) -> Self {
        Self {
            main,
            name: name.to_owned(),
            files: BTreeMap::new(),
            folders: BTreeMap::new(),
        }
    }

    pub fn has_the_file(&mut self, path: FilePath, bytes: Option<Vec<u8>>) {
        self.files.insert(path, bytes);
    }

    pub fn has_the_folder(&mut self, path: FilePath, names: Vec<String>) {
        self.folders.insert(path, names);
    }

    pub fn file(&self, path: &FilePath) -> Option<&[u8]> {
        self.files.get(path)?.as_deref()
    }

    pub fn goes_on_with(&self) -> Need {
        let mut walk = Walk {
            above: Vec::new(),
            last: None,
            left: MOST_FILES,
        };

        match self.walk(&self.main, &mut walk) {
            Err(need) => need,
            Ok(()) => walk.last.map_or(Need::NotFound, Need::Found),
        }
    }

    fn walk(&self, path: &FilePath, walk: &mut Walk) -> Result<(), Need> {
        if walk.left == 0 || walk.above.contains(path) {
            return Ok(());
        }

        walk.left -= 1;

        let Some(bytes) = self
            .files
            .get(path)
            .ok_or_else(|| Need::File(path.clone()))?
        else {
            return Ok(());
        };

        walk.above.push(path.clone());

        for item in items(bytes, &self.name) {
            match item {
                Item::Macro(value) => {
                    walk.last = Some(MacroPlace {
                        file: path.clone(),
                        value,
                    });
                }

                Item::Include(spec) => {
                    for included in self.included(path, &spec)? {
                        self.walk(&included, walk)?;
                    }
                }
            }
        }

        walk.above.pop();
        Ok(())
    }

    fn included(&self, from: &FilePath, spec: &str) -> Result<Vec<FilePath>, Need> {
        let mut found: Vec<FilePath> = from.parent().into_iter().collect();

        for part in spec.split('/') {
            found = match part {
                "" | "." => found,

                ".." => found.iter().filter_map(FilePath::parent).collect(),

                part if part.contains(['*', '?']) => {
                    let mut matched = Vec::new();

                    for folder in &found {
                        let names = self
                            .folders
                            .get(folder)
                            .ok_or_else(|| Need::Folder(folder.clone()))?;

                        matched.extend(
                            names
                                .iter()
                                .filter(|name| is_matched(part, name))
                                .filter_map(|name| folder.join(name)),
                        );
                    }

                    matched
                }

                name => found
                    .iter()
                    .filter_map(|folder| folder.join(name))
                    .collect(),
            };
        }

        found.sort();
        Ok(found)
    }
}

fn is_matched(pattern: &str, name: &str) -> bool {
    fn fits(pattern: &[u8], name: &[u8]) -> bool {
        match (pattern.split_first(), name.split_first()) {
            (None, None) => true,

            (Some((b'*', rest)), _) => {
                fits(rest, name)
                    || name
                        .split_first()
                        .is_some_and(|(_, after)| fits(pattern, after))
            }

            (Some((b'?', rest)), Some((_, after))) => fits(rest, after),
            (Some((sign, rest)), Some((same, after))) if sign == same => fits(rest, after),
            _ => false,
        }
    }

    (!name.starts_with('.') || pattern.starts_with('.'))
        && fits(pattern.as_bytes(), name.as_bytes())
}

pub fn without_a_comment(line: &[u8]) -> &[u8] {
    let is_a_comment = |at: usize| match line[at] {
        b'#' => true,
        b';' => at == 0 || line[at - 1].is_ascii_whitespace(),
        _ => false,
    };

    &line[..(0..line.len())
        .find(|at| is_a_comment(*at))
        .unwrap_or(line.len())]
}

pub fn depth_of(line: &[u8]) -> usize {
    line.len() - line.trim_ascii_start().len()
}

pub fn is_only_a_comment(line: &[u8]) -> bool {
    line.trim_ascii_start()
        .first()
        .is_some_and(|first| COMMENTS.contains(first))
}

fn items(bytes: &[u8], name: &str) -> Vec<Item> {
    let mut items = Vec::new();
    let mut is_inside = false;
    let mut depth_of_the_option = None;
    let mut value: Option<Range<usize>> = None;
    let mut start = 0;

    for line in bytes.split_inclusive(|byte| *byte == b'\n') {
        let end = start + line.len();
        let spoken = without_a_comment(line);
        let words = spoken.trim_ascii();
        let depth = depth_of(spoken);

        let here = start;

        start = end;

        if words.is_empty() {
            continue;
        }

        let header = words
            .strip_prefix(b"[")
            .and_then(|inside| Some(&inside[..inside.iter().rposition(|byte| *byte == b']')?]))
            .map(String::from_utf8_lossy);

        let included = header
            .as_deref()
            .and_then(|header| header.strip_prefix(INCLUDE));

        if included.is_none() && depth_of_the_option.is_some_and(|option| depth > option) {
            if let Some(value) = &mut value {
                value.end = end;
            }

            continue;
        }

        items.extend(value.take().map(Item::Macro));
        depth_of_the_option = Some(depth);

        if let Some(spec) = included {
            items.push(Item::Include(spec.trim().to_owned()));
            is_inside = false;
            depth_of_the_option = None;
        } else if let Some(header) = header {
            is_inside = header
                .strip_prefix(SECTION)
                .is_some_and(|named| named.trim().eq_ignore_ascii_case(name));
        } else if is_inside
            && let Some(sign) = spoken.iter().position(|byte| matches!(byte, b':' | b'='))
            && spoken[..sign]
                .trim_ascii()
                .eq_ignore_ascii_case(OPTION.as_bytes())
        {
            let after = &spoken[sign + 1..];
            let blank = depth_of(after);

            value = Some(if blank == after.len() {
                end..end
            } else {
                here + sign + 1 + blank..end
            });
        }
    }

    items.extend(value.map(Item::Macro));
    items
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(name: &str) -> FilePath {
        FilePath::parse(name).unwrap()
    }

    fn found_in(text: &str) -> Vec<String> {
        items(text.as_bytes(), "park")
            .into_iter()
            .map(|item| match item {
                Item::Include(spec) => format!("include {spec}"),
                Item::Macro(value) => text[value].to_owned(),
            })
            .collect()
    }

    #[test]
    fn the_text_of_a_macro_is_everything_deeper_than_its_option() {
        let text = "[gcode_macro PARK]\ndescription: x\ngcode:\n  G28\n\n# left alone\n  G1 X0 ; go\n\n\
                    [fan]\npin: a\n[gcode_macro park]\ngcode: G28\n   M84\nvariable_a: 1\n";

        assert_eq!(
            found_in(text),
            ["  G28\n\n# left alone\n  G1 X0 ; go\n", "G28\n   M84\n"]
        );
        assert_eq!(found_in("[gcode_macro PARK]\ngcode:"), [""]);
        assert_eq!(found_in("[gcode_macro OTHER]\ngcode:\n  G28\n"), [""; 0]);
    }

    #[test]
    fn a_macro_is_followed_through_includes_and_the_last_one_counts() {
        let mut hunt = MacroHunt::new(path("config/printer.cfg"), "PARK");

        assert_eq!(hunt.goes_on_with(), Need::File(path("config/printer.cfg")));

        hunt.has_the_file(
            path("config/printer.cfg"),
            Some(
                b"[gcode_macro PARK]\ngcode:\n  G28\n[include m/*.cfg]\n[include gone.cfg]\n"
                    .into(),
            ),
        );

        assert_eq!(hunt.goes_on_with(), Need::Folder(path("config/m")));

        hunt.has_the_folder(
            path("config/m"),
            ["b.cfg", "a.cfg", ".c.cfg", "d.txt"]
                .map(str::to_owned)
                .into(),
        );

        assert_eq!(hunt.goes_on_with(), Need::File(path("config/m/a.cfg")));

        hunt.has_the_file(
            path("config/m/a.cfg"),
            Some(b"[include ../printer.cfg]\n[gcode_macro Park]\ngcode:\n  M84\n".into()),
        );
        hunt.has_the_file(path("config/m/b.cfg"), Some(b"[fan]\npin: a\n".into()));

        assert_eq!(hunt.goes_on_with(), Need::File(path("config/gone.cfg")));

        hunt.has_the_file(path("config/gone.cfg"), None);

        assert_eq!(
            hunt.goes_on_with(),
            Need::Found(MacroPlace {
                file: path("config/m/a.cfg"),
                value: 51..57,
            })
        );
    }

    #[test]
    fn a_macro_that_is_nowhere_is_not_found() {
        let mut hunt = MacroHunt::new(path("config/printer.cfg"), "PARK");

        hunt.has_the_file(path("config/printer.cfg"), Some(b"[fan]\npin: a\n".into()));

        assert_eq!(hunt.goes_on_with(), Need::NotFound);
    }
}
