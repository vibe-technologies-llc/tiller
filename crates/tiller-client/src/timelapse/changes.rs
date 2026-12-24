use std::mem;

use serde_json::{Map, Value};
use tiller_protocol::calls::timelapse::TimelapseSettings;

use crate::ticket::Settle;

pub struct Waiting {
    pub id: i64,
    pub caller: Box<dyn Settle>,
}

#[derive(Default)]
struct Post {
    changed: Map<String, Value>,
    callers: Vec<Waiting>,
}

#[derive(Default)]
pub struct SettingChanges {
    on_its_way: Option<Post>,
    next: Option<Post>,
}

impl SettingChanges {
    pub fn over(&self, told: &TimelapseSettings) -> TimelapseSettings {
        let posts = [&self.on_its_way, &self.next];

        if posts.iter().all(|post| post.is_none()) {
            return told.clone();
        }

        posts
            .into_iter()
            .flatten()
            .fold(told.clone(), |settings, post| {
                with(&settings, post.changed.clone())
            })
    }

    pub fn add(&mut self, setting: &str, value: Value, waiting: Waiting) {
        let post = self.next.get_or_insert_default();

        post.changed.insert(setting.to_owned(), value);
        post.callers.push(waiting);
    }

    pub fn begin_the_next(&mut self) -> Option<Map<String, Value>> {
        if self.on_its_way.is_some() {
            return None;
        }

        self.on_its_way = self.next.take();
        self.on_its_way.as_ref().map(|post| post.changed.clone())
    }

    pub fn is_answered(&mut self) -> Vec<Waiting> {
        self.on_its_way.take().map_or_default(|post| post.callers)
    }

    pub fn lost(&mut self) -> Vec<Waiting> {
        let Self { on_its_way, next } = mem::take(self);

        [on_its_way, next]
            .into_iter()
            .flatten()
            .flat_map(|post| post.callers)
            .collect()
    }
}

pub fn with(settings: &TimelapseSettings, changed: Map<String, Value>) -> TimelapseSettings {
    let Ok(Value::Object(mut whole)) = serde_json::to_value(settings) else {
        return settings.clone();
    };

    whole.extend(changed);
    serde_json::from_value(Value::Object(whole)).unwrap_or_else(|_| settings.clone())
}
