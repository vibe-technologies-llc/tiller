use std::time::Duration;

use serde_json::{Map, Value, json};
use tiller_client::{
    ConsoleKind, Heater, Reading, Sensor, SensorReading, Session, ShownCheck, TemperatureHistory,
};
use tiller_gcode::language::{
    Entry, Explanation, LineState, OwnInstruction, OwnParameter, ParameterHere, Reference,
};
use tiller_protocol::{
    KlippyState,
    calls::{
        checks::{FileCheck, FindingCertainty, GcodeFinding},
        files::{GcodeDetails, GcodeMetadata, ListedFile},
        history::{AllTotals, HistoryJob, JobList},
        updates::GitRepository,
    },
    objects::{self, JobState},
};

use crate::{assistant::foreign::bounded, clock::written_out};

const LONGEST_NAME: usize = 200;
const LONGEST_LINE: usize = 500;
const LONGEST_EXPLANATION: usize = 1_000;
const LONGEST_MESSAGE: usize = 4_000;
const LARGEST_CONSOLE: usize = 24 * 1024;
const MOST_WARNINGS: usize = 20;
const MOST_POINTS: usize = 30;
const MOST_OTHER_SENSORS: usize = 64;
const KNOWN_ONCE_ALL_IS_READ: [&str; 6] = [
    "print",
    "head",
    "speed_percent",
    "flow_percent",
    "z_offset_mm",
    "heaters",
];
const MOST_EXPLAINED: usize = 20;
const MOST_FOUND: usize = 8;
const EXTRUDER: &str = "extruder";

pub fn state(session: &Session) -> Value {
    let summary = session.summary();
    let known = session.known();
    let printer = known.printer;
    let toolhead = printer.toolhead();
    let position = printer.gcode_move().gcode_position;

    let mut told = json!({
        "state": summary.headline,
        "message": bounded(&summary.words, LONGEST_MESSAGE),
        "advice": summary.advice,
        "klipper": {
            "state": klippy(printer.klippy().state),
            "message": bounded(&printer.klippy().message, LONGEST_MESSAGE)
        },
        "print": job(session),
        "head": {
            "homed_axes": toolhead.homed_axes,
            "x_mm": rounded(position[0], 3),
            "y_mm": rounded(position[1], 3),
            "z_mm": rounded(position[2], 3),
            "lowest_mm": toolhead.axis_minimum[..3],
            "highest_mm": toolhead.axis_maximum[..3]
        },
        "speed_percent": rounded(printer.speed_factor() * 100.0, 1),
        "flow_percent": rounded(printer.flow() * 100.0, 1),
        "z_offset_mm": rounded(printer.z_offset(), 3),
        "heaters": printer.heaters().iter().map(heater_now).collect::<Vec<_>>(),
        "warnings": warnings(session)
    });

    if !session.knows_everything() {
        for unread in KNOWN_ONCE_ALL_IS_READ {
            told.as_object_mut().map(|told| told.remove(unread));
        }
    }

    if let Some(since) = known.old_since {
        told["out_of_reach_since"] = json!(written_out(since));
    }

    let filament: Vec<_> = printer
        .filament_sensors()
        .iter()
        .map(|sensor| json!({"name": sensor.name, "says": sensor.words()}))
        .collect();

    if !filament.is_empty() {
        told["filament_sensors"] = json!(filament);
    }

    told
}

fn job(session: &Session) -> Value {
    let printer = session.known().printer;
    let job = printer.job();

    if job.file.is_empty() {
        return Value::Null;
    }

    json!({
        "file": bounded(&job.file, LONGEST_NAME),
        "state": words_of(printer.job_state()),
        "message": bounded(&job.message, LONGEST_MESSAGE),
        "display": bounded(&job.display_message, LONGEST_LINE),
        "progress_percent": rounded(job.progress * 100.0, 1),
        "layer": job.layer.map(|layer| layer.current),
        "layers": job.layer.and_then(|layer| layer.total),
        "printing_for_seconds": job.elapsed.as_secs(),
        "with_pauses_seconds": job.elapsed_with_pauses.as_secs(),
        "time_left_seconds": job.time_left.best().map(|left| left.as_secs()),
        "filament_used_mm": rounded(job.filament_used, 0),
        "filament_needed_mm": job.filament_needed.map(|length| rounded(length, 0))
    })
}

fn klippy(state: KlippyState) -> &'static str {
    match state {
        KlippyState::Disconnected => "not running",
        KlippyState::Startup => "starting",
        KlippyState::Ready => "ready",
        KlippyState::Shutdown => "shut down",
        KlippyState::Error => "error",
    }
}

fn words_of(state: JobState) -> String {
    serde_json::to_value(state)
        .ok()
        .and_then(|state| state.as_str().map(str::to_owned))
        .unwrap_or_default()
}

fn warnings(session: &Session) -> Vec<String> {
    let from_the_server = session.server().into_iter().flat_map(|server| {
        let failed = server
            .failed_components
            .iter()
            .map(|component| format!("The server's part {component} did not start"));

        server
            .warnings
            .iter()
            .filter(|warning| !GitRepository::went_wrong_in(warning))
            .cloned()
            .chain(failed)
    });
    let from_klipper = session
        .known()
        .printer
        .raw(objects::CONFIGFILE)
        .and_then(|configuration| configuration["warnings"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|warning| warning["message"].as_str().map(str::to_owned));

    from_klipper
        .chain(from_the_server)
        .take(MOST_WARNINGS)
        .map(|warning| bounded(&warning, LONGEST_LINE))
        .collect()
}

fn heater_now(heater: &Heater) -> Value {
    json!({
        "object": heater.object,
        "name": heater.name,
        "celsius": rounded(heater.temperature, 1),
        "target_celsius": rounded(heater.target, 1),
        "power_percent": rounded(heater.power * 100.0, 0)
    })
}

pub fn temperatures(session: &Session, minutes: usize) -> Value {
    let printer = session.known().printer;
    let history = session.temperatures();
    let seconds = minutes * 60;
    let step = seconds.div_ceil(MOST_POINTS).max(1);

    let past = |object: &str| -> Vec<Value> {
        history
            .readings(object)
            .map_or_default(|readings| thinned(readings, seconds, step))
    };
    let heaters: Vec<_> = printer
        .heaters()
        .iter()
        .map(|heater| {
            let mut told = heater_now(heater);

            told["lowest_celsius"] = json!(heater.lowest);
            told["highest_celsius"] = json!(heater.highest);
            told["past_celsius"] = past(&heater.object).into();
            told
        })
        .collect();
    let sensors: Vec<_> = printer
        .sensors()
        .iter()
        .map(|sensor: &Sensor| {
            json!({
                "object": sensor.object,
                "name": sensor.name,
                "celsius": sensor.temperature.map(|celsius| rounded(celsius, 1)),
                "target_celsius": sensor.target,
                "past_celsius": past(&sensor.object)
            })
        })
        .collect();

    let others: Vec<_> = SensorReading::all(session)
        .into_iter()
        .take(MOST_OTHER_SENSORS)
        .map(|reading| {
            json!({
                "name": bounded(&reading.name, LONGEST_NAME),
                "value": reading.value.map(|value| rounded(value, 3)),
                "unit": reading.unit
            })
        })
        .collect();

    json!({
        "heaters": heaters,
        "sensors": sensors,
        "other_sensors": others,
        "past_seconds_between_points": step as u64 * TemperatureHistory::INTERVAL.as_secs(),
        "past_ends_at": history.newest_at().and_then(written_out)
    })
}

fn thinned<'a>(
    readings: impl DoubleEndedIterator<Item = &'a Reading>,
    most: usize,
    step: usize,
) -> Vec<Value> {
    let mut points: Vec<Value> = readings
        .rev()
        .take(most)
        .step_by(step)
        .map(|reading| json!(reading.temperature.map(|celsius| rounded(celsius, 1))))
        .collect();

    points.reverse();
    points
}

pub fn console(session: &Session, count: usize, before: Option<u64>) -> Value {
    let mut size = 0;
    let mut lines = Vec::new();
    let mut earliest = None;
    let mut are_there_more = false;

    let entries = session
        .console()
        .entries()
        .rev()
        .filter(|entry| before.is_none_or(|before| entry.serial < before));

    for entry in entries {
        let text = bounded(&entry.text, LONGEST_LINE);

        if lines.len() == count || size + text.len() > LARGEST_CONSOLE {
            are_there_more = true;
            break;
        }

        size += text.len();
        earliest = Some(entry.serial);
        lines.push(json!({
            "at": written_out(entry.at),
            "kind": match entry.kind {
                ConsoleKind::Command => "command",
                ConsoleKind::Response => "answer",
                ConsoleKind::Error => "error",
                ConsoleKind::Echo => "echo",
            },
            "text": text
        }));
    }

    lines.reverse();

    json!({
        "lines": lines,
        "earlier_before": earliest.filter(|_| are_there_more)
    })
}

pub fn history(list: &JobList, start: u32) -> Value {
    let jobs: Vec<_> = list.jobs.iter().map(past_job).collect();
    let next = start as usize + jobs.len();

    json!({
        "prints": jobs,
        "in_all": list.count,
        "next_start": (next < list.count).then_some(next)
    })
}

fn past_job(job: &HistoryJob) -> Value {
    json!({
        "file": bounded(&job.filename, LONGEST_NAME),
        "file_still_exists": job.exists,
        "ended": serde_json::to_value(job.status).unwrap_or_default(),
        "started_at": moment(job.start_time),
        "ended_at": job.end_time.and_then(moment),
        "printing_for_seconds": rounded(job.print_duration, 0),
        "with_pauses_seconds": rounded(job.total_duration, 0),
        "filament_used_mm": rounded(job.filament_used, 0)
    })
}

pub fn totals(totals: &AllTotals) -> Value {
    let totals = totals.job_totals;

    json!({
        "prints": totals.total_jobs,
        "printing_for_seconds": rounded(totals.total_print_time, 0),
        "with_pauses_seconds": rounded(totals.total_time, 0),
        "filament_used_mm": rounded(totals.total_filament_used, 0),
        "longest_print_seconds": rounded(totals.longest_print, 0)
    })
}

pub fn files(listed: Vec<ListedFile>, containing: &str, start: usize, count: usize) -> Value {
    let wanted = containing.to_lowercase();
    let mut found: Vec<_> = listed
        .into_iter()
        .filter(|file| file.path.split('/').all(|part| !part.starts_with('.')))
        .filter(|file| file.path.to_lowercase().contains(&wanted))
        .collect();

    found.sort_by(|one, other| {
        other
            .modified
            .total_cmp(&one.modified)
            .then_with(|| one.path.cmp(&other.path))
    });

    let in_all = found.len();
    let page: Vec<_> = found
        .into_iter()
        .skip(start)
        .take(count)
        .map(|file| {
            json!({
                "file": file.path,
                "bytes": file.size,
                "changed_at": moment(file.modified)
            })
        })
        .collect();
    let next = start + page.len();

    json!({
        "files": page,
        "in_all": in_all,
        "next_start": (next < in_all).then_some(next)
    })
}

pub fn details(session: &Session, metadata: &GcodeMetadata) -> Value {
    let GcodeMetadata {
        filename,
        size,
        modified,
        details,
    } = metadata;
    let comparison = compared(session, details);
    let misfits: Vec<_> = comparison
        .iter()
        .filter(|line| line["fits"] == false)
        .map(|line| line["what"].clone())
        .collect();

    json!({
        "file": filename,
        "bytes": size,
        "changed_at": moment(*modified),
        "slicer": details.slicer,
        "made_for_printer": details.printer_model,
        "made_for_variant": details.printer_variant,
        "estimated_seconds": details.estimated_time.map(|time| rounded(time, 0)),
        "object_height_mm": details.object_height,
        "layer_height_mm": details.layer_height,
        "first_layer_height_mm": details.first_layer_height,
        "layers": details.layer_count,
        "nozzle_mm": details.nozzle_diameter,
        "first_layer_nozzle_celsius": details.first_layer_extr_temp,
        "first_layer_bed_celsius": details.first_layer_bed_temp,
        "chamber_celsius": details.chamber_temp,
        "filament": details.filament_type,
        "filament_name": details.filament_name,
        "filament_mm": details.filament_total.map(|length| rounded(length, 0)),
        "filament_grams": details.filament_weight_total.map(|weight| rounded(weight, 1)),
        "last_printed_at": details.print_start_time.and_then(moment),
        "compared_with_the_printer": comparison,
        "does_not_fit": misfits
    })
}

pub fn check(check: &FileCheck, start: usize, count: usize) -> Value {
    let mut told = json!({
        "file": bounded(&check.filename, LONGEST_NAME),
        "standing": check.standing,
        "in_words": bounded(&ShownCheck::in_words(check), LONGEST_MESSAGE)
    });

    let Some(report) = &check.report else {
        return told;
    };

    let findings = ShownCheck::worst_first(report);
    let page: Vec<_> = findings
        .iter()
        .skip(start)
        .take(count)
        .copied()
        .map(finding)
        .collect();
    let next = start + page.len();
    let looked_at: Vec<_> = report
        .looked_at
        .iter()
        .map(|looked| json!({"for": looked.title, "is_checked": looked.is_checked, "in_words": looked.words}))
        .collect();

    told["findings"] = page.into();
    told["in_all"] = json!(findings.len());
    told["next_start"] = json!((next < findings.len()).then_some(next));
    told["found_but_not_kept"] = json!(report.left_out);
    told["looked_at"] = looked_at.into();
    told
}

fn finding(finding: &GcodeFinding) -> Value {
    json!({
        "what_happens": ShownCheck::what_happens(finding),
        "is_certain": finding.certainty == FindingCertainty::Certain,
        "title": bounded(&finding.title, LONGEST_LINE),
        "explanation": bounded(&finding.explanation, LONGEST_EXPLANATION),
        "first_line": finding.place.map(|place| place.line),
        "first_line_begins_at_byte": finding.place.map(|place| place.line_starts_at),
        "times": finding.count
    })
}

fn compared(session: &Session, details: &GcodeDetails) -> Vec<Value> {
    let printer = session.printer();
    let toolhead = printer.toolhead();
    let nozzle = printer
        .status()
        .setting::<Value>(EXTRUDER)
        .and_then(|settings| settings["nozzle_diameter"].as_f64());
    let highest = |object: &str| printer.heater(object).and_then(|heater| heater.highest);
    let line = |what: &str, file: Value, printer: Value, fits: bool| json!({"what": what, "file": file, "printer": printer, "fits": fits});
    let mut lines = Vec::new();

    if let (Some(file), Some(printer)) = (details.nozzle_diameter, nozzle) {
        let is_the_same = (file - printer).abs() < 0.01;

        lines.push(line("nozzle_mm", json!(file), json!(printer), is_the_same));
    }

    for (what, wanted, highest) in [
        (
            "nozzle_celsius",
            details.first_layer_extr_temp,
            highest(EXTRUDER),
        ),
        (
            "bed_celsius",
            details.first_layer_bed_temp,
            highest(objects::HEATER_BED),
        ),
    ] {
        match (wanted, highest) {
            (Some(wanted), Some(highest)) => lines.push(line(
                what,
                json!(wanted),
                json!({"highest": highest}),
                wanted <= highest,
            )),

            (Some(wanted), None) if wanted > 0.0 && !printer.heaters().is_empty() => {
                lines.push(line(what, json!(wanted), json!("not known"), true));
            }

            _ => {}
        }
    }

    if let Some(height) = details.object_height
        && toolhead.axis_maximum[2] > 0.0
    {
        lines.push(line(
            "height_mm",
            json!(height),
            json!({"highest": toolhead.axis_maximum[2]}),
            height <= toolhead.axis_maximum[2],
        ));
    }

    if let Some(bounds) = details.first_layer_bounds
        && toolhead.axis_maximum[0] > 0.0
    {
        let is_inside = (0..2).all(|axis| {
            bounds.minimum[axis] >= toolhead.axis_minimum[axis]
                && bounds.maximum[axis] <= toolhead.axis_maximum[axis]
        });

        lines.push(line(
            "first_layer_mm",
            json!({"from": bounds.minimum, "to": bounds.maximum}),
            json!({"from": toolhead.axis_minimum[..2], "to": toolhead.axis_maximum[..2]}),
            is_inside,
        ));
    }

    lines
}

pub fn mesh(session: &Session) -> Option<Value> {
    let mesh = session.known().printer.bed_mesh();
    let (lowest, highest) = mesh.heights()?;
    let rows: Vec<Vec<f64>> = mesh
        .probed_matrix
        .iter()
        .map(|row| row.iter().map(|height| rounded(*height, 3)).collect())
        .collect();

    Some(json!({
        "profile": mesh.profile_name,
        "from_mm": mesh.mesh_min,
        "to_mm": mesh.mesh_max,
        "lowest_mm": rounded(lowest, 3),
        "highest_mm": rounded(highest, 3),
        "range_mm": rounded(highest - lowest, 3),
        "heights_mm": rows,
        "profiles": mesh.profiles.keys().collect::<Vec<_>>()
    }))
}

pub fn macros(session: &Session, containing: &str, start: usize, count: usize) -> Value {
    let wanted = containing.to_lowercase();
    let is_wanted = |text: &str| text.to_lowercase().contains(&wanted);
    let found: Vec<_> = session
        .known()
        .printer
        .macros()
        .iter()
        .filter(|known| !known.is_hidden)
        .filter(|known| {
            is_wanted(&known.name) || known.description.as_deref().is_some_and(is_wanted)
        })
        .collect();
    let page: Vec<_> = found
        .iter()
        .skip(start)
        .take(count)
        .map(|known| {
            let parameters: Map<String, Value> = known
                .parameters
                .iter()
                .map(|parameter| {
                    let default = parameter
                        .default
                        .as_deref()
                        .map(|default| bounded(default, LONGEST_NAME));

                    (parameter.name.clone(), json!({"default": default}))
                })
                .collect();

            json!({
                "name": known.name,
                "description": known.description.as_deref().map(|words| bounded(words, LONGEST_LINE)),
                "parameters": parameters
            })
        })
        .collect();
    let next = start + page.len();

    json!({
        "macros": page,
        "in_all": found.len(),
        "next_start": (next < found.len()).then_some(next)
    })
}

pub fn reference(session: Option<&Session>) -> Reference {
    let own = session.into_iter().flat_map(|session| {
        session
            .known()
            .printer
            .macros()
            .iter()
            .filter(|known| !known.is_hidden)
            .map(|known| OwnInstruction {
                name: known.name.clone(),
                help: known.description.clone(),
                parameters: known
                    .parameters
                    .iter()
                    .map(|parameter| OwnParameter {
                        name: parameter.name.clone(),
                        default: parameter.default.clone(),
                    })
                    .collect(),
            })
    });

    Reference::new(own)
}

pub fn explained(reference: &Reference, gcode: &str) -> Value {
    let mut state = LineState::FILE;
    let mut lines = Vec::new();

    for line in gcode.lines() {
        let begins_at = line.len() - line.trim_start().len();

        if let Some(explanation) = reference.explain(line.as_bytes(), state, begins_at) {
            lines.push(json!({"line": line, "means": explanation_of(&explanation)}));
        }

        state = state.after(line.as_bytes());

        if lines.len() == MOST_EXPLAINED {
            break;
        }
    }

    json!({"lines": lines})
}

fn explanation_of(explanation: &Explanation) -> Value {
    let parameters: Vec<_> = explanation.parameters.iter().map(parameter_here).collect();

    json!({
        "title": explanation.title,
        "summary": explanation.summary,
        "here": explanation.here,
        "details": explanation.details,
        "instead": explanation.instead,
        "needs": explanation.needs,
        "trouble": explanation.trouble,
        "parameters": parameters,
        "is_known": explanation.is_known
    })
}

fn parameter_here(parameter: &ParameterHere) -> Value {
    json!({
        "name": parameter.name,
        "meaning": parameter.meaning,
        "unit": parameter.unit.label(),
        "value": parameter.value,
        "in_words": parameter.in_words,
        "without_it": parameter.without_it,
        "is_known": parameter.is_known
    })
}

pub fn found(reference: &Reference, words: &str) -> Value {
    let commands: Vec<_> = reference
        .find(words, MOST_FOUND)
        .iter()
        .map(|entry| {
            json!({
                "name": entry.name(),
                "summary": bounded(entry.summary(), LONGEST_LINE),
                "example": entry.example(),
                "is_a_macro_of_the_printer": matches!(entry, Entry::Own(_))
            })
        })
        .collect();

    json!({"commands": commands})
}

fn moment(seconds: f64) -> Option<String> {
    Duration::try_from_secs_f64(seconds)
        .ok()
        .and_then(written_out)
}

fn rounded(value: f64, places: i32) -> f64 {
    let scale = 10_f64.powi(places);

    (value * scale).round() / scale
}
