use std::collections::HashMap;

use leptos::prelude::{ArcTrigger, Notify as _};
use tiller_client::{Changes, EditorKnowledge, Topic};
use tiller_protocol::objects;

const MEANT_FOR_EVERY_VIEW: [Topic; 5] = [
    Topic::Phase,
    Topic::Klippy,
    Topic::PrintedFile,
    Topic::Power,
    Topic::Units,
];

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum Feed {
    Printer,
    Object(String),
    Topic(Topic),
    Lights,
    Answers,
    Knowledge,
}

#[derive(Default)]
pub struct Feeds {
    triggers: HashMap<Feed, ArcTrigger>,
}

impl Feed {
    fn is_touched_by(&self, changes: &Changes) -> bool {
        let is_everyones = || {
            changes.touches(objects::CONFIGFILE)
                || MEANT_FOR_EVERY_VIEW
                    .into_iter()
                    .any(|topic| changes.is_about(topic))
        };

        match self {
            Self::Printer => {
                is_everyones()
                    || !changes.objects.is_empty()
                    || changes.is_about(Topic::Files)
                    || changes.is_about(Topic::Queue)
                    || changes.is_about(Topic::Setup)
                    || changes.is_about(Topic::Machine)
                    || changes.is_about(Topic::Timelapse)
                    || changes.is_about(Topic::Cameras)
                    || changes.is_about(Topic::Spools)
                    || changes.is_about(Topic::Lights)
                    || changes.is_about(Topic::Receivers)
                    || changes.is_about(Topic::Users)
                    || changes.is_about(Topic::Settings)
                    || changes.is_about(Topic::Updates)
            }

            Self::Object(name) => is_everyones() || changes.touches(name),
            Self::Topic(topic) => changes.is_about(*topic) || changes.is_about(Topic::Units),
            Self::Lights => is_everyones() || changes.is_about(Topic::Lights),
            Self::Answers => !changes.answers.is_empty(),
            Self::Knowledge => EditorKnowledge::is_outdated_by(changes),
        }
    }
}

impl Feeds {
    pub fn trigger(&mut self, feed: Feed) -> ArcTrigger {
        self.triggers.entry(feed).or_default().clone()
    }

    pub fn touched_by(&self, changes: &Changes) -> Vec<ArcTrigger> {
        self.triggers
            .iter()
            .filter(|(feed, _)| feed.is_touched_by(changes))
            .map(|(_, trigger)| trigger.clone())
            .collect()
    }
}

pub fn announce(triggers: Vec<ArcTrigger>) {
    for trigger in triggers {
        trigger.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(objects: &[&str]) -> Changes {
        Changes {
            objects: objects.iter().map(ToString::to_string).collect(),
            ..Changes::default()
        }
    }

    fn about(topic: Topic) -> Changes {
        Changes {
            topics: [topic].into(),
            ..Changes::default()
        }
    }

    #[test]
    fn a_temperature_wakes_its_own_views_and_no_others() {
        let changes = moved(&["extruder"]);

        assert!(Feed::Object("extruder".to_owned()).is_touched_by(&changes));
        assert!(Feed::Printer.is_touched_by(&changes));
        assert!(!Feed::Object("heater_bed".to_owned()).is_touched_by(&changes));
        assert!(!Feed::Topic(Topic::Console).is_touched_by(&changes));
        assert!(!Feed::Answers.is_touched_by(&changes));
    }

    #[test]
    fn what_changes_every_answer_wakes_every_view_of_the_printer() {
        let bed = Feed::Object("heater_bed".to_owned());

        for topic in MEANT_FOR_EVERY_VIEW {
            assert!(bed.is_touched_by(&about(topic)), "{topic:?}");
        }

        assert!(Feed::Topic(Topic::Prints).is_touched_by(&about(Topic::Units)));
        assert!(bed.is_touched_by(&moved(&["configfile"])));
        assert!(!bed.is_touched_by(&about(Topic::Temperatures)));
        assert!(!Feed::Printer.is_touched_by(&about(Topic::Console)));
        assert!(!Feed::Printer.is_touched_by(&about(Topic::Load)));
        assert!(Feed::Lights.is_touched_by(&about(Topic::Lights)));
        assert!(Feed::Lights.is_touched_by(&about(Topic::Klippy)));
        assert!(!Feed::Lights.is_touched_by(&moved(&["extruder"])));
    }
}
