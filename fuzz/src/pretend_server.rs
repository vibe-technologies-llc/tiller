use arbitrary::Unstructured;
use serde_json::{Map, Value, json};

use crate::{every_recorded_reply, recorded_reply};

const CODES: [i32; 6] = [-32601, -32602, -32603, 400, 401, 503];
const NOTIFICATIONS: [&str; 24] = [
    "notify_klippy_ready",
    "notify_klippy_shutdown",
    "notify_klippy_disconnected",
    "notify_status_update",
    "notify_gcode_response",
    "notify_filelist_changed",
    "notify_history_changed",
    "notify_job_queue_changed",
    "notify_power_changed",
    "notify_cpu_throttled",
    "notify_proc_stat_update",
    "notify_service_state_changed",
    "notify_user_deleted",
    "notify_user_logged_out",
    "notify_webcams_changed",
    "notify_tiller_cameras_changed",
    "notify_tiller_file_checked",
    "notify_tiller_power_waiting_changed",
    "notify_timelapse_event",
    "notify_update_refreshed",
    "notify_update_response",
    "notify_sensor_update",
    "notify_announcement_update",
    "notify_something_newer",
];
const WORDS: [&str; 21] = [
    "",
    "ok",
    "ready",
    "shutdown",
    "printing",
    "paused",
    "complete",
    "error",
    "cube.gcode",
    "gcodes",
    "klipper",
    "extruder",
    "fan_generic aux",
    "gcode_macro PRINT",
    "output_pin beeper",
    "neopixel case",
    "M112",
    "a\nb",
    "\u{202e}gpj.\u{0}",
    "Klipper state: Ready",
    "5110bf2d-58e2-4709-a527-318da76c0e3c",
];

pub fn some_text(input: &mut Unstructured<'_>) -> arbitrary::Result<String> {
    if input.ratio(3, 4)? {
        Ok((*input.choose(&WORDS)?).to_owned())
    } else {
        input.arbitrary()
    }
}

pub fn some_number(input: &mut Unstructured<'_>) -> arbitrary::Result<f64> {
    let usual = [0.0, 1.0, 50.0, 215.0, -1.0, f64::NAN, f64::INFINITY, 1e300];

    if input.ratio(3, 4)? {
        Ok(*input.choose(&usual)?)
    } else {
        input.arbitrary()
    }
}

fn some_value(input: &mut Unstructured<'_>) -> arbitrary::Result<Value> {
    Ok(match input.int_in_range(0..=7)? {
        0 => Value::Null,
        1 => Value::Bool(input.arbitrary()?),
        2 => json!(input.int_in_range(-2..=1000)?),
        3 => json!(some_number(input)?),
        4 => json!([some_text(input)?]),
        5 => json!([]),
        6 => json!({}),
        _ => Value::String(some_text(input)?),
    })
}

fn change_one_thing(input: &mut Unstructured<'_>, value: &mut Value) -> arbitrary::Result<()> {
    let goes_on = !input.ratio(1, 4)?;

    match value {
        Value::Object(fields) if goes_on && !fields.is_empty() => {
            let at = input.choose_index(fields.len())?;
            let key = fields.keys().nth(at).unwrap().clone();

            match input.int_in_range(0..=7)? {
                7 => {
                    fields.remove(&key);
                }

                6 => {
                    let taken = fields[&key].clone();

                    fields.insert(some_text(input)?, taken);
                }

                _ => change_one_thing(input, &mut fields[&key])?,
            }
        }

        Value::Array(items) if goes_on && !items.is_empty() => {
            let at = input.choose_index(items.len())?;

            match input.int_in_range(0..=7)? {
                7 => {
                    items.remove(at);
                }

                6 => items.push(items[at].clone()),
                _ => change_one_thing(input, &mut items[at])?,
            }
        }

        other => *other = some_value(input)?,
    }

    Ok(())
}

fn changed(input: &mut Unstructured<'_>, mut value: Value) -> arbitrary::Result<Value> {
    for _ in 0..input.int_in_range(1..=4)? {
        change_one_thing(input, &mut value)?;
    }

    Ok(value)
}

pub fn a_reply(
    input: &mut Unstructured<'_>,
    method: &str,
    id: &Value,
) -> arbitrary::Result<String> {
    let result = match input.int_in_range(0..=9)? {
        0 => {
            let code = *input.choose(&CODES)?;
            let message = some_text(input)?;

            return Ok(
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
                    .to_string(),
            );
        }

        1 => some_value(input)?,

        2 => {
            let others = every_recorded_reply().collect::<Vec<_>>();

            (*input.choose(&others)?).clone()
        }

        3 | 4 => changed(input, recorded_reply(method))?,
        _ => recorded_reply(method),
    };

    Ok(json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string())
}

fn params_of(input: &mut Unstructured<'_>, method: &str) -> arbitrary::Result<Value> {
    let status = || recorded_reply("printer.objects.subscribe")["status"].clone();
    let job = || recorded_reply("server.history.list")["jobs"][0].clone();
    let cube = || json!({"path": "cube.gcode", "root": "gcodes", "size": 1, "modified": 1.0});

    Ok(match method {
        "notify_status_update" => {
            let Value::Object(all) = status() else {
                return Ok(json!([]));
            };
            let at = input.choose_index(all.len())?;

            let (name, fields) = all.into_iter().nth(at).unwrap();
            let mut told = Map::new();

            told.insert(name, changed(input, fields)?);

            json!([told, 1.0])
        }

        "notify_gcode_response" => json!([some_text(input)?]),

        "notify_filelist_changed" => {
            let action = *input.choose(&[
                "create_file",
                "delete_file",
                "move_file",
                "modify_file",
                "create_dir",
                "delete_dir",
                "move_dir",
                "root_update",
            ])?;

            json!([changed(
                input,
                json!({"action": action, "item": cube(), "source_item": cube()})
            )?])
        }

        "notify_history_changed" => {
            json!([changed(input, json!({"action": "added", "job": job()}))?])
        }

        "notify_job_queue_changed" => {
            let queued = json!({"filename": "cube.gcode", "job_id": "1", "time_added": 1.0, "time_in_queue": 1.0});

            json!([changed(
                input,
                json!({"action": "jobs_added", "updated_queue": [queued], "queue_state": "paused"})
            )?])
        }

        "notify_webcams_changed" => {
            json!([changed(input, recorded_reply("server.webcams.list"))?])
        }

        "notify_tiller_cameras_changed" => {
            json!([changed(input, recorded_reply("tiller.cameras.list"))?])
        }

        "notify_update_refreshed" => {
            json!([changed(input, recorded_reply("machine.update.status"))?])
        }

        "notify_update_response" => {
            let run = json!({"application": "klipper", "proc_id": 1, "message": some_text(input)?, "complete": false});

            json!([changed(input, run)?])
        }

        _ => json!([some_value(input)?, some_value(input)?]),
    })
}

pub fn a_notification(input: &mut Unstructured<'_>) -> arbitrary::Result<String> {
    let method = *input.choose(&NOTIFICATIONS)?;
    let params = params_of(input, method)?;

    Ok(json!({"jsonrpc": "2.0", "method": method, "params": params}).to_string())
}
