use serde_json::{Value, json};

#[derive(Default)]
pub struct PretendSpools {
    active: Option<i64>,
}

impl PretendSpools {
    pub const PART: &str = "spoolman";

    pub fn answer(&mut self, method: &str, params: &Value) -> Option<Value> {
        Some(match method {
            "server.spoolman.status" => json!({
                "spoolman_connected": true,
                "pending_reports": [],
                "spool_id": self.active
            }),

            "server.spoolman.post_spool_id" => {
                self.active = params["spool_id"].as_i64();
                json!({"spool_id": self.active})
            }

            "server.spoolman.proxy" => {
                let path = params["path"].as_str().unwrap();
                let response = match path.strip_prefix("/v1/spool/") {
                    Some(id) => spool(id.parse().unwrap()),
                    None => json!([spool(3), spool(7)]),
                };

                json!({"response": response, "error": null})
            }

            _ => return None,
        })
    }
}

fn spool(id: i64) -> Value {
    let (name, colour) = if id == 3 {
        ("Galaxy Black", "1b1b1f")
    } else {
        ("Signal Red", "c0392b")
    };

    json!({
        "id": id,
        "remaining_weight": 620.0,
        "initial_weight": 1000.0,
        "filament": {
            "name": name, "material": "PLA", "color_hex": colour,
            "vendor": {"name": "Prusament"}
        }
    })
}
