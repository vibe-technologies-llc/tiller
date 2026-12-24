use std::path::Path;

use serde_json::{Value, json};

use super::{Host, Installation, Presence, SimulatedPrinter};
use crate::{
    connection::{ConnectionId, Fields, Query, Subscription},
    klippy::{Asker, Klippy},
    refusal::Refusal,
    request::Request,
    sight::fields_of,
    version::SOFTWARE_VERSION,
};

const USUAL_CONFIG_FILE: &str = "/home/pi/printer_data/config/printer.cfg";

const EARLY_ENDPOINTS: [&str; 12] = [
    "list_endpoints",
    "info",
    "emergency_stop",
    "register_remote_method",
    "gcode/help",
    "gcode/script",
    "gcode/restart",
    "gcode/firmware_restart",
    "gcode/subscribe_output",
    "objects/list",
    "objects/query",
    "objects/subscribe",
];
const CONFIGURED_ENDPOINTS: [&str; 4] = [
    "pause_resume/cancel",
    "pause_resume/pause",
    "pause_resume/resume",
    "query_endstops/status",
];

impl SimulatedPrinter {
    pub(super) fn handle(
        &mut self,
        connection: ConnectionId,
        request: &Request,
        asker: Asker,
    ) -> Result<Option<Value>, Refusal> {
        let now = self.now.as_secs_f64();
        let method = request.method.as_str();
        let host = self.host;
        let (Presence::Here(klippy), Some(known)) =
            (&mut self.presence, self.connections.get_mut(&connection))
        else {
            return Ok(None);
        };

        if !endpoints(klippy).any(|endpoint| endpoint == method) {
            return Err(Refusal::UnknownEndpoint {
                path: method.to_owned(),
            });
        }

        if let Some(script) = script_behind(method) {
            klippy.run_script(script, asker);
            return Ok(None);
        }

        match method {
            "list_endpoints" => {
                let endpoints: Vec<&str> = endpoints(klippy).collect();

                return Ok(Some(json!({"endpoints": endpoints})));
            }

            "info" => {
                request.optional_dictionary("client_info")?;

                return Ok(Some(info(
                    klippy,
                    host,
                    &self.installation,
                    self.plant.config_file.as_deref(),
                )));
            }

            "emergency_stop" => klippy.shut_down("Shutdown due to webhooks request"),

            "register_remote_method" => {
                let template = request.dictionary("response_template")?;
                let name = request.text("remote_method")?;

                known
                    .remote_methods
                    .insert(name.to_owned(), template.clone());
            }

            "gcode/help" => return Ok(Some(Value::Object(klippy.command_help()))),

            "gcode/script" => {
                let script = request.text("script")?;

                self.scripts.push(script.to_owned());
                klippy.run_script(script, asker);
                return Ok(None);
            }

            "query_endstops/status" => {
                klippy.query_endstops(asker);
                return Ok(None);
            }

            "gcode/subscribe_output" => known.output = Some(template_of(request)?),
            "objects/list" => return Ok(Some(json!({"objects": klippy.object_names()}))),

            _ => {
                let query = Query::parse(request.dictionary("objects")?)?;
                let template = template_of(request)?;
                let status = query.answer(|name| fields_of(klippy, name));
                let answer = json!({"eventtime": now, "status": status});

                if method == "objects/subscribe" {
                    known.subscription = Some(Subscription::new(query, template, status));
                }

                return Ok(Some(answer));
            }
        }

        Ok(Some(json!({})))
    }
}

fn script_behind(method: &str) -> Option<&'static str> {
    match method {
        "gcode/restart" => Some("RESTART"),
        "gcode/firmware_restart" => Some("FIRMWARE_RESTART"),
        "pause_resume/cancel" => Some("CANCEL_PRINT"),
        "pause_resume/pause" => Some("PAUSE"),
        "pause_resume/resume" => Some("RESUME"),
        _ => None,
    }
}

fn endpoints(klippy: &Klippy) -> impl Iterator<Item = &'static str> {
    let configured: &[&str] = if klippy.has_loaded() {
        &CONFIGURED_ENDPOINTS
    } else {
        &[]
    };

    EARLY_ENDPOINTS
        .into_iter()
        .chain(configured.iter().copied())
}

fn template_of(request: &Request) -> Result<Fields, Refusal> {
    Ok(request
        .optional_dictionary("response_template")?
        .cloned()
        .unwrap_or_default())
}

fn info(
    klippy: &Klippy,
    host: Host,
    installation: &Installation,
    config_file: Option<&Path>,
) -> Value {
    json!({
        "state": klippy.state(),
        "state_message": klippy.state_message(),
        "hostname": "tiller-sim",
        "klipper_path": installation.klipper_path,
        "python_path": "/home/pi/klippy-env/bin/python",
        "process_id": host.process,
        "user_id": host.user,
        "group_id": host.group,
        "log_file": installation.log_file,
        "config_file": config_file.unwrap_or(Path::new(USUAL_CONFIG_FILE)),
        "software_version": SOFTWARE_VERSION,
        "cpu_info": "4 core tiller-sim"
    })
}
