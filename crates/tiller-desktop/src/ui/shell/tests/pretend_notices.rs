use serde_json::{Value, json};

const TOPIC: &str = "aTopicNobodyGuesses";

#[derive(Default)]
pub struct PretendNotices {
    receiver: Option<Value>,
}

impl PretendNotices {
    pub const PART: &str = "tiller";

    pub fn answer(&mut self, method: &str, params: &Value) -> Option<Value> {
        Some(match method {
            "tiller.notices.list" => json!({
                "receivers": self.receiver.iter().collect::<Vec<_>>(),
                "opens_unless_chosen": "http://printer.lan"
            }),

            "tiller.notices.add" => {
                let receiver = json!({
                    "id": "id1", "name": "ntfy", "service": "ntfy", "enabled": true,
                    "events": ["finished", "failed"], "shares": [],
                    "quiet": {"enabled": false, "from": "22:00", "until": "07:00"},
                    "picture": "none", "opens": null, "address": "https://ntfy.sh",
                    "to": null, "has_token": false
                });
                let address = format!("https://ntfy.sh/{TOPIC}");

                self.receiver = Some(receiver.clone());

                json!({
                    "receiver": receiver,
                    "subscription": {
                        "server": "https://ntfy.sh",
                        "topic": TOPIC,
                        "address": address.clone(),
                        "qr_code_for_android": format!("ntfy://ntfy.sh/{TOPIC}"),
                        "qr_code_for_iphone": address,
                        "warnings": ["Whoever knows this address reads the notices."]
                    }
                })
            }

            "tiller.notices.change" => {
                let receiver = self.receiver.as_mut()?;

                for field in ["name", "enabled"] {
                    if !params[field].is_null() {
                        receiver[field] = params[field].clone();
                    }
                }

                json!({"receiver": receiver})
            }

            "tiller.notices.remove" => json!({"receiver": self.receiver.take()}),

            "tiller.notices.test" => json!({
                "id": "id1", "arrived": false, "outcome": "ntfy.sh did not answer"
            }),

            _ => return None,
        })
    }
}
