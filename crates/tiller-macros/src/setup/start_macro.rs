use tiller_protocol::calls::macros::{ChangedLine, LineChange, StartMacro};

use super::standing::View;
use crate::klipper_config::{Section, lines_of, without_comment};

const NAMES: [&str; 2] = ["PRINT_START", "START_PRINT"];
const GCODE: &str = "gcode";

const PURGE: &str = "TILLER_PURGE";
const PARK: &str = "TILLER_PARK";
const MESH: &str = "TILLER_MESH";
const PROBE_THE_BED: &str = "BED_MESH_CALIBRATE";

const REPLACED: [(&str, &str); 4] = [
    ("LINE_PURGE", PURGE),
    ("VORON_PURGE", PURGE),
    ("SMART_PARK", PARK),
    (PROBE_THE_BED, MESH),
];

const BEFORE_A_MESH: [&str; 4] = ["G28", "M190", "Z_TILT_ADJUST", "QUAD_GANTRY_LEVEL"];
const ANOTHER_MESH: &str = "BED_MESH_PROFILE";
const HEAT_THE_NOZZLE: &str = "M109";

const EXAMPLE: [&str; 9] = [
    "[gcode_macro PRINT_START]",
    "gcode:",
    "  M140 S{params.BED}",
    "  G28",
    "  M190 S{params.BED}",
    "  TILLER_MESH",
    "  TILLER_PARK",
    "  M109 S{params.EXTRUDER}",
    "  TILLER_PURGE",
];

struct Body {
    first_number: usize,
    lines: Vec<String>,
}

pub fn found(view: View<'_>) -> Option<(Option<&str>, Section)> {
    NAMES.into_iter().find_map(|name| view.macro_called(name))
}

pub fn commands_of(section: &Section) -> Vec<String> {
    section
        .option(GCODE)
        .into_iter()
        .flat_map(|option| &option.lines)
        .filter_map(|line| command_on(line))
        .collect()
}

pub fn suggested(view: View<'_>) -> StartMacro {
    let has_a_mesh = view.has_section("bed_mesh");

    let Some((path, section)) = found(view) else {
        return example(has_a_mesh);
    };

    let name = section.macro_name().unwrap_or_default();
    let body = body_of(view, path, &section);
    let commands = commands_of(&section);

    let lines = with_ours(&body, &commands, has_a_mesh);
    let is_ready = lines.iter().all(|line| line.change == LineChange::Kept);

    let words = if is_ready {
        format!("{name} calls TILLER_PURGE already.")
    } else {
        format!(
            "Change {name} like this by hand, it is yours. A line that purged before has to go too."
        )
    };

    StartMacro {
        path: path.map(str::to_owned),
        is_there: true,
        is_ready,
        words,
        lines: if is_ready { Vec::new() } else { lines },
        name,
    }
}

fn example(has_a_mesh: bool) -> StartMacro {
    let lines = EXAMPLE
        .into_iter()
        .filter(|line| has_a_mesh || line.trim() != MESH)
        .zip(1..)
        .map(|(text, number)| changed(LineChange::Added, number, text))
        .collect();

    StartMacro {
        name: NAMES[0].to_owned(),
        path: None,
        is_there: false,
        is_ready: false,
        words: "There is no PRINT_START. Write one like this, and have the slicer's start G-code \
                call it: PRINT_START BED=... EXTRUDER=..."
            .to_owned(),
        lines,
    }
}

fn changed(change: LineChange, number: usize, text: &str) -> ChangedLine {
    ChangedLine {
        change,
        number,
        text: text.to_owned(),
    }
}

fn body_of(view: View<'_>, path: Option<&str>, section: &Section) -> Body {
    let as_written = path
        .and_then(|path| view.config.file(path))
        .zip(section.option(GCODE))
        .map(|(file, option)| {
            let text = String::from_utf8_lossy(&file.bytes).into_owned();
            let count = option.last_line + 1 - option.first_line;

            Body {
                first_number: option.first_line,
                lines: lines_of(&text)
                    .skip(option.first_line - 1)
                    .take(count)
                    .map(|line| line.text.to_owned())
                    .collect(),
            }
        });

    as_written.unwrap_or_else(|| Body {
        first_number: 1,
        lines: std::iter::once("gcode:".to_owned())
            .chain(
                section
                    .option(GCODE)
                    .into_iter()
                    .flat_map(|option| &option.lines)
                    .filter(|line| !line.is_empty())
                    .map(|line| format!("  {line}")),
            )
            .collect(),
    })
}

fn with_ours(body: &Body, commands: &[String], has_a_mesh: bool) -> Vec<ChangedLine> {
    let is_called = |name: &str| commands.iter().any(|command| command == name);
    let is_replaced_by = |ours: &str| {
        REPLACED
            .into_iter()
            .any(|(theirs, by)| by == ours && is_called(theirs))
    };

    let is_new = |ours: &str| !is_called(PURGE) && !is_called(ours) && !is_replaced_by(ours);

    let last = |wanted: &[&str]| {
        body.lines.iter().rposition(|line| {
            command_on(line).is_some_and(|command| wanted.contains(&command.as_str()))
        })
    };

    let mesh_after =
        last(&BEFORE_A_MESH).filter(|_| has_a_mesh && is_new(MESH) && !is_called(ANOTHER_MESH));
    let park_before = last(&[HEAT_THE_NOZZLE]).filter(|_| is_new(PARK));

    let mut lines = Vec::new();
    let mut number = body.first_number;

    let mut push = |lines: &mut Vec<ChangedLine>, change, text: &str| {
        lines.push(changed(change, number, text));
        number += 1;
    };

    for (index, line) in body.lines.iter().enumerate() {
        let indent = &line[..line.len() - line.trim_start().len()];

        if park_before == Some(index) {
            push(&mut lines, LineChange::Added, &format!("{indent}{PARK}"));
        }

        let ours = command_on(line)
            .and_then(|command| REPLACED.into_iter().find(|(theirs, _)| *theirs == command))
            .filter(|(theirs, _)| *theirs != PROBE_THE_BED || (has_a_mesh && !is_called(PURGE)))
            .map(|(_, ours)| ours);

        match ours {
            Some(ours) => {
                lines.push(changed(
                    LineChange::Removed,
                    body.first_number + index,
                    line,
                ));
                push(&mut lines, LineChange::Added, &format!("{indent}{ours}"));
            }

            None => push(&mut lines, LineChange::Kept, line),
        }

        if mesh_after == Some(index) {
            push(&mut lines, LineChange::Added, &format!("{indent}{MESH}"));
        }
    }

    if is_new(PURGE) {
        let indent = body
            .lines
            .iter()
            .skip(1)
            .find(|line| !line.trim().is_empty())
            .map_or("  ", |line| &line[..line.len() - line.trim_start().len()]);

        push(&mut lines, LineChange::Added, &format!("{indent}{PURGE}"));
    }

    lines
}

fn command_on(line: &str) -> Option<String> {
    Some(
        without_comment(line)
            .split_whitespace()
            .next()?
            .to_uppercase(),
    )
}
