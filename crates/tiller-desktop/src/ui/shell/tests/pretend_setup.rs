use serde_json::{Value, json};

const TOLD: &str = include_str!("../../../../../tiller-client/fixtures/setup.json");

pub struct PretendSetup {
    now: Value,
    is_done: bool,
}

impl PretendSetup {
    pub fn bare() -> Self {
        Self {
            now: told("bare"),
            is_done: false,
        }
    }

    pub fn answer(&mut self, method: &str, params: &Value) -> Option<Value> {
        match method {
            "tiller.macros.look" => Some(self.look(&params["steps"])),

            "tiller.macros.set_up" => {
                let done = told("done");

                self.now = done["setup"].clone();
                self.is_done = true;
                Some(done)
            }

            "printer.restart" if self.is_done => {
                self.now = told("running");
                Some(json!("ok"))
            }

            _ => None,
        }
    }

    pub fn asks_before_the_first_step(&mut self) {
        self.now["steps"][0]["step"]["kind"] = json!("replace_edited");
        self.now["steps"][0]["needs_a_yes"] = json!(true);
    }

    pub fn refuses_the_second_step(&mut self, why: &str) {
        self.now["steps"][1]["refused"] = json!(why);
    }

    fn look(&self, asked: &Value) -> Value {
        let mut now = self.now.clone();

        let Some(asked) = asked.as_array() else {
            return now;
        };

        for offered in now["steps"].as_array_mut().unwrap() {
            let is_chosen = asked.contains(&offered["step"]);

            offered["is_chosen"] = json!(is_chosen);
        }

        if asked.is_empty() {
            now["changes"] = json!([]);
        }

        now
    }
}

fn told(which: &str) -> Value {
    let all: Value = serde_json::from_str(TOLD).unwrap();

    all[which].clone()
}
