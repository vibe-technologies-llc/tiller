use serde_json::{Value, json};
use tiller_protocol::calls::timelapse::TimelapseSettings;

const PICTURES: u32 = 80;

pub struct Recorder {
    settings: Value,
}

impl Default for Recorder {
    fn default() -> Self {
        Self {
            settings: serde_json::to_value(TimelapseSettings::default()).unwrap(),
        }
    }
}

impl Recorder {
    pub fn settings(&self) -> &Value {
        &self.settings
    }

    pub fn answer(&mut self, method: &str, params: &Value) -> Option<Value> {
        match method {
            "machine.timelapse.get_settings" => Some(self.settings.clone()),

            "machine.timelapse.post_settings" => {
                self.settings
                    .as_object_mut()
                    .unwrap()
                    .extend(params.as_object().unwrap().clone());
                Some(self.settings.clone())
            }

            "tiller.timelapse.status" => Some(json!({
                "print": "benchy.gcode", "is_recording": false, "frames": PICTURES,
                "missed_frames": 2, "last_frame": null, "is_waiting_to_be_rendered": false,
                "render_progress": null, "trouble": null
            })),

            "server.webcams.list" => Some(json!({"webcams": []})),
            _ => None,
        }
    }
}
