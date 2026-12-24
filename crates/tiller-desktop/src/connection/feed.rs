use tiller_client::{Changes, Topic};
use tiller_protocol::objects;

const MEANT_FOR_EVERY_VIEW: [Topic; 5] = [
    Topic::Phase,
    Topic::Klippy,
    Topic::PrintedFile,
    Topic::Power,
    Topic::Units,
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Feed {
    Printer,
    Object(String),
    Topic(Topic),
    Lights,
}

impl Feed {
    pub fn is_touched_by(&self, changes: &Changes) -> bool {
        let is_everyones = changes.touches(objects::CONFIGFILE)
            || MEANT_FOR_EVERY_VIEW
                .into_iter()
                .any(|topic| changes.is_about(topic));

        match self {
            Self::Printer => {
                is_everyones
                    || !changes.objects.is_empty()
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

            Self::Object(name) => is_everyones || changes.touches(name),
            Self::Lights => is_everyones || changes.is_about(Topic::Lights),
            Self::Topic(topic) => changes.is_about(*topic) || changes.is_about(Topic::Units),
        }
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
    }

    #[test]
    fn what_changes_every_answer_wakes_every_view_of_the_printer() {
        let bed = Feed::Object("heater_bed".to_owned());

        for topic in MEANT_FOR_EVERY_VIEW {
            assert!(bed.is_touched_by(&about(topic)), "{topic:?}");
        }

        assert!(Feed::Printer.is_touched_by(&about(Topic::Machine)));
        assert!(Feed::Topic(Topic::Prints).is_touched_by(&about(Topic::Units)));
        assert!(!Feed::Printer.is_touched_by(&about(Topic::Load)));
        assert!(bed.is_touched_by(&moved(&["configfile"])));
        assert!(!bed.is_touched_by(&about(Topic::Temperatures)));
        assert!(!Feed::Printer.is_touched_by(&about(Topic::Console)));
        assert!(Feed::Printer.is_touched_by(&about(Topic::Timelapse)));
        assert!(Feed::Printer.is_touched_by(&about(Topic::Cameras)));
        assert!(Feed::Topic(Topic::Console).is_touched_by(&about(Topic::Console)));
        assert!(!Feed::Topic(Topic::Console).is_touched_by(&moved(&["extruder"])));
    }
}
