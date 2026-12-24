use serde_json::{Value, json};

pub const CASE: &str = "neopixel case";

pub struct PretendLights {
    pub status: Value,
}

impl Default for PretendLights {
    fn default() -> Self {
        let look = |shows: &str, color: &str| json!({"shows": shows, "color": color, "background": "#000000"});

        let status = json!({
            "now": {"stage": "idle", "progress": 0.0},
            "strips": [{
                "strip": CASE, "name": "case", "kind": "klipper", "is_there": true, "leds": 300,
                "has_white": false, "follows": "print", "held": [], "pixels": ["#0078ff"],
                "parts_beyond_the_end": [], "trouble": null,
                "settings": {
                    "is_used": true, "is_reversed": false, "brightness": 100, "parts": []
                }
            }],
            "looks": {
                "idle": look("dark", "#000000"), "heating": look("bar", "#ff7800"),
                "printing": look("bar", "#0078ff"), "paused": look("breathe", "#ffb400"),
                "failed": look("blink", "#ff0000"), "done": look("still", "#00ff00")
            },
            "goes_out_after_minutes": 10,
            "scenes": [{
                "name": "Warm", "looks": [{"strip": CASE, "part": null, "look": look("still", "#ffb46b")}]
            }]
        });

        Self { status }
    }
}

impl PretendLights {
    pub const PART: &str = "tiller";

    pub fn answer(&mut self, method: &str, params: &Value) -> Option<Value> {
        let call = method.strip_prefix("tiller.lights.")?;
        let strip = &mut self.status["strips"][0];

        match call {
            "save_strip" => strip["settings"] = params["settings"].clone(),
            "preview" => strip["follows"] = json!("preview"),
            "end_preview" => strip["follows"] = json!("print"),

            "release" => {
                strip["follows"] = json!("print");
                strip["held"] = json!([]);
            }

            "set" | "apply_scene" => {
                strip["follows"] = json!("person");
                strip["held"] = json!([{"part": null, "look": {"shows": "dark"}}]);
            }

            _ => {}
        }

        Some(self.status.clone())
    }
}
