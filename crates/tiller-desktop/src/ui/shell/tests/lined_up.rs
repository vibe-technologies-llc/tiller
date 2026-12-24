use serde_json::{Value, json};

#[derive(Default)]
pub struct LinedUp {
    jobs: Vec<(String, String)>,
    state: Option<&'static str>,
    last_id: usize,
    told: (Vec<String>, Option<&'static str>),
}

impl LinedUp {
    pub fn of(files: &[&str]) -> Self {
        let mut queue = Self::default();

        for file in files {
            queue.add(file);
        }

        queue.told = (queue.ids(), queue.state);
        queue
    }

    pub fn add(&mut self, file: &str) {
        self.last_id += 1;
        self.jobs
            .push((format!("id{}", self.last_id), file.to_owned()));
    }

    pub fn answer(&mut self, method: &str, asked: &Value) -> Result<Value, &'static str> {
        match method {
            "tiller.queue.people" => return Ok(json!({"people": {"id1": "ann"}})),

            "tiller.queue.order" => {
                if words(&asked["seen"]) != self.ids() {
                    return Err("The queue has changed");
                }

                let wanted = words(&asked["wanted"]);

                self.jobs
                    .sort_by_key(|(id, _)| wanted.iter().position(|there| there == id));
            }

            "server.job_queue.post_job" => {
                for file in words(&asked["filenames"]) {
                    self.add(&file);
                }
            }

            "server.job_queue.delete_job" => {
                let gone = words(&asked["job_ids"]);

                self.jobs.retain(|(id, _)| !gone.contains(id));
            }

            "server.job_queue.pause" => self.state = Some("paused"),
            "server.job_queue.start" => self.state = Some("loading"),
            _ => {}
        }

        Ok(self.status())
    }

    pub fn has_changed(&mut self) -> bool {
        let now = (self.ids(), self.state);
        let has_changed = self.told != now;

        self.told = now;
        has_changed
    }

    pub fn change(&self) -> Value {
        json!({
            "jsonrpc": "2.0",
            "method": "notify_job_queue_changed",
            "params": [{
                "action": "state_changed",
                "updated_queue": self.status()["queued_jobs"],
                "queue_state": self.state()
            }]
        })
    }

    pub fn files(&self) -> Vec<String> {
        self.jobs.iter().map(|(_, file)| file.clone()).collect()
    }

    fn ids(&self) -> Vec<String> {
        self.jobs.iter().map(|(id, _)| id.clone()).collect()
    }

    fn state(&self) -> &'static str {
        self.state.unwrap_or("paused")
    }

    fn status(&self) -> Value {
        let jobs: Value = self
            .jobs
            .iter()
            .map(|(id, file)| {
                json!({
                    "filename": file, "job_id": id, "time_added": 1.0, "time_in_queue": 1.0
                })
            })
            .collect();

        json!({"queued_jobs": jobs, "queue_state": self.state()})
    }
}

fn words(listed: &Value) -> Vec<String> {
    listed
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|word| word.as_str().map(str::to_owned))
        .collect()
}
