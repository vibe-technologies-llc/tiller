use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use crate::include::{IncludedMacro, OBJECT_PREFIX};

const INCLUDE: &str = "include ";
const VIRTUAL_SDCARD: &str = "virtual_sdcard";
const PRINT_STATS: &str = "print_stats";
const OPTIONAL_SECTIONS: [&str; 4] = [
    VIRTUAL_SDCARD,
    "pause_resume",
    "display_status",
    "exclude_object",
];

#[derive(Clone, Debug, Default)]
pub struct ConfigOnDisk {
    pub macros: Vec<IncludedMacro>,
    pub absent: Vec<&'static str>,
    pub fault: Option<String>,
}

impl ConfigOnDisk {
    pub fn read(main: &Path) -> Self {
        let mut lines = Vec::new();

        gather(main, &mut Vec::new(), &mut lines)
            .and_then(|()| Self::of(&lines))
            .unwrap_or_else(|fault| Self {
                fault: Some(fault),
                ..Self::default()
            })
    }

    fn of(lines: &[String]) -> Result<Self, String> {
        let mut names = BTreeSet::new();
        let mut macros = Vec::new();
        let mut commands = BTreeSet::new();
        let mut is_in_a_macro = false;

        for line in lines {
            if let Some(name) = section_on(line) {
                let command = name.strip_prefix(OBJECT_PREFIX);

                if let Some(command) = command
                    && !commands.insert(command.to_uppercase())
                {
                    return Err(format!(
                        "gcode command {} already registered",
                        command.to_uppercase()
                    ));
                }

                names.insert(name.to_owned());
                is_in_a_macro = command.is_some();
            } else if names.is_empty() && !line.trim().is_empty() {
                return Err(format!("File contains no section headers.\n{line:?}"));
            }

            if is_in_a_macro {
                macros.push(line.as_str());
            }
        }

        let absent = OPTIONAL_SECTIONS
            .into_iter()
            .filter(|name| !names.contains(*name));
        let without_a_card = absent
            .clone()
            .filter(|name| *name == VIRTUAL_SDCARD)
            .map(|_| PRINT_STATS);

        Ok(Self {
            macros: IncludedMacro::read_all(&macros.join("\n"))
                .map_err(|error| error.to_string())?,
            absent: absent.chain(without_a_card).collect(),
            fault: None,
        })
    }
}

fn section_on(line: &str) -> Option<&str> {
    line.strip_prefix('[')?.trim_end().strip_suffix(']')
}

fn gather(file: &Path, above: &mut Vec<PathBuf>, lines: &mut Vec<String>) -> Result<(), String> {
    if above.iter().any(|open| open == file) {
        return Err(format!(
            "Recursive include of config file '{}'",
            file.display()
        ));
    }

    let text = fs::read_to_string(file)
        .map_err(|_| format!("Unable to open config file {}", file.display()))?;

    above.push(file.to_owned());

    for line in text.lines() {
        let spoken = line.split(['#', ';']).next().unwrap_or_default().trim_end();

        match section_on(spoken).and_then(|name| name.strip_prefix(INCLUDE)) {
            None => lines.push(spoken.to_owned()),

            Some(included) => {
                for path in included_files(file, included.trim())? {
                    gather(&path, above, lines)?;
                }
            }
        }
    }

    above.pop();

    Ok(())
}

fn included_files(file: &Path, included: &str) -> Result<Vec<PathBuf>, String> {
    let path = file.with_file_name(included);

    let Some((before, after)) = included.split_once('*') else {
        return if path.exists() {
            Ok(vec![path])
        } else {
            Err(format!("Include file '{}' does not exist", path.display()))
        };
    };

    let (folder, start) = before.rsplit_once('/').unwrap_or(("", before));
    let folder = file.with_file_name("").join(folder);

    let mut found = fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| !name.starts_with('.'))
        .filter(|name| {
            name.strip_prefix(start)
                .is_some_and(|rest| rest.ends_with(after))
        })
        .map(|name| folder.join(name))
        .collect::<Vec<_>>();

    found.sort();

    Ok(found)
}
