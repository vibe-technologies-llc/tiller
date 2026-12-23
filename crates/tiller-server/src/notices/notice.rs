use std::time::Duration;

use serde::Serialize;
use tiller_store::Ending;

use super::{
    happening::{Happening, Spent, WhyPaused},
    picture::Picture,
};

const LONGEST_TITLE: usize = 200;
const LONGEST_TEXT: usize = 1000;
const LONGEST_WORDS_OF_KLIPPER: usize = 600;

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
const METRE: f64 = 1000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Urgency {
    Normal,
    High,
    Urgent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Finished,
    Failed,
    Cancelled,
    Paused,
    FirstLayer,
    Share,
    Shutdown,
    QueueWaits,
    Macro,
    Test,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Notice {
    pub id: String,
    pub at: f64,
    pub kind: Kind,
    pub urgency: Urgency,
    pub title: String,
    pub text: String,
    pub file: Option<String>,
    pub spent: Option<Spent>,
    pub share: Option<u8>,
    pub opens: Option<String>,
}

pub struct ToDeliver<'a> {
    pub notice: &'a Notice,
    pub picture: Option<&'a Picture>,
}

impl ToDeliver<'_> {
    pub fn as_plain_text(&self) -> String {
        [
            Some(self.notice.title.as_str()),
            Some(self.notice.text.as_str()),
            self.notice.opens.as_deref(),
        ]
        .into_iter()
        .flatten()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
    }
}

impl Notice {
    pub fn of(
        happening: &Happening,
        share: Option<u8>,
        id: String,
        at: f64,
        opens: Option<String>,
    ) -> Self {
        let kind = kind_of(happening);

        Self {
            id,
            at,
            kind,
            urgency: urgency_of(kind),
            title: cut(&on_one_line(&title_of(happening, share)), LONGEST_TITLE),
            text: cut(&text_of(happening), LONGEST_TEXT),
            file: happening.file().map(str::to_owned),
            spent: happening.spent(),
            share,
            opens,
        }
    }
}

fn kind_of(happening: &Happening) -> Kind {
    match happening {
        Happening::Ended { how, .. } => match how {
            Ending::Completed => Kind::Finished,
            Ending::Cancelled => Kind::Cancelled,

            Ending::Error
            | Ending::KlippyShutdown
            | Ending::KlippyDisconnect
            | Ending::Interrupted => Kind::Failed,
        },

        Happening::Paused { .. } => Kind::Paused,
        Happening::FirstLayerDone { .. } => Kind::FirstLayer,
        Happening::ShareReached { .. } => Kind::Share,
        Happening::KlipperShutDown { .. } => Kind::Shutdown,
        Happening::QueueWaits { .. } => Kind::QueueWaits,
        Happening::MacroSays { .. } => Kind::Macro,
        Happening::Tried => Kind::Test,
    }
}

fn urgency_of(kind: Kind) -> Urgency {
    match kind {
        Kind::Failed | Kind::Shutdown => Urgency::Urgent,
        Kind::Paused | Kind::QueueWaits => Urgency::High,

        Kind::Finished
        | Kind::Cancelled
        | Kind::FirstLayer
        | Kind::Share
        | Kind::Macro
        | Kind::Test => Urgency::Normal,
    }
}

fn title_of(happening: &Happening, share: Option<u8>) -> String {
    let named = |what: &str| {
        let file = happening.file().unwrap_or_default();

        format!("{what}: {}", without_folders(file))
    };

    match happening {
        Happening::Ended {
            how: Ending::Interrupted,
            ..
        } => named("No longer printing"),

        Happening::Ended { .. } => named(match kind_of(happening) {
            Kind::Finished => "Finished",
            Kind::Cancelled => "Cancelled",
            _ => "Failed",
        }),

        Happening::Paused { .. } => named("Paused"),
        Happening::FirstLayerDone { .. } => named("First layer done"),

        Happening::ShareReached { now_at, .. } => {
            named(&format!("{} % done", share.unwrap_or(*now_at)))
        }

        Happening::KlipperShutDown { .. } => "Klipper shut down".to_owned(),
        Happening::QueueWaits { .. } => "The job queue waits for you".to_owned(),
        Happening::MacroSays { .. } => "Message from the printer".to_owned(),
        Happening::Tried => "Test from tiller".to_owned(),
    }
}

fn text_of(happening: &Happening) -> String {
    match happening {
        Happening::Ended {
            how,
            klippers_words,
            spent,
            ago,
            ..
        } => {
            let ago = ago.map(|ago| format!("That was {} ago.", duration(ago)));

            [Some(how_it_ended(*how, klippers_words, *spent)), ago]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join("\n")
        }

        Happening::Paused { why, spent, .. } => {
            let why = match why {
                WhyPaused::FilamentOut { sensor } => {
                    format!("The filament ran out, says the sensor {sensor}.")
                }

                WhyPaused::DisplaySays(message) => format!("The printer says: {message}"),
                WhyPaused::NotTold => "It waits for you to resume it.".to_owned(),
            };

            format!("{why}\nPaused after {}.", duration(spent.time))
        }

        Happening::FirstLayerDone { spent, .. } | Happening::ShareReached { spent, .. } => {
            format!("After {}.", duration(spent.time))
        }

        Happening::KlipperShutDown { klippers_words } => klippers_words.clone(),
        Happening::QueueWaits { why } => format!("It paused: {why}."),
        Happening::MacroSays { message, .. } => message.clone(),

        Happening::Tried => {
            "This is what a notice looks like. Nothing happened at the printer.".to_owned()
        }
    }
}

fn how_it_ended(how: Ending, klippers_words: &str, spent: Spent) -> String {
    let klippers_words = cut(klippers_words, LONGEST_WORDS_OF_KLIPPER);
    let used = format!(
        "{} and {} of filament",
        duration(spent.time),
        length(spent.filament)
    );
    let why = match how {
        Ending::Completed => return format!("It took {used}."),
        Ending::Cancelled => return format!("After {used}."),

        Ending::Error if klippers_words.is_empty() => {
            "Klipper gave up the print and did not say why.".to_owned()
        }

        Ending::Error => format!("Klipper says: {klippers_words}"),
        Ending::KlippyShutdown if klippers_words.is_empty() => "Klipper shut down.".to_owned(),
        Ending::KlippyShutdown => format!("Klipper shut down: {klippers_words}"),
        Ending::KlippyDisconnect => "Klipper went away in the middle of it.".to_owned(),

        Ending::Interrupted => {
            "Klipper does not know how it ended, as after a power cut or a restart.".to_owned()
        }
    };

    format!("{why}\nAfter {used}.")
}

fn without_folders(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

fn duration(span: Duration) -> String {
    let seconds = span.as_secs();

    match seconds {
        DAY.. => format!("{} d {} h", seconds / DAY, seconds % DAY / HOUR),
        HOUR.. => format!("{} h {} min", seconds / HOUR, seconds % HOUR / MINUTE),
        MINUTE.. => format!("{} min", seconds / MINUTE),
        _ => format!("{seconds} s"),
    }
}

fn length(millimetres: f64) -> String {
    if millimetres >= METRE {
        format!("{:.1} m", millimetres / METRE)
    } else {
        format!("{millimetres:.0} mm")
    }
}

fn on_one_line(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect()
}

fn cut(text: &str, longest: usize) -> String {
    let text = text.trim();

    if text.chars().count() <= longest {
        return text.to_owned();
    }

    let kept = text.chars().take(longest - 1).collect::<String>();

    format!("{}…", kept.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPENT: Spent = Spent {
        time: Duration::from_secs(3 * 3600 + 12 * 60 + 5),
        filament: 14_230.0,
    };

    fn ended(how: Ending, words: &str, ago: Option<Duration>) -> Happening {
        Happening::Ended {
            file: "parts/benchy.gcode".to_owned(),
            how,
            klippers_words: words.to_owned(),
            spent: SPENT,
            ago,
        }
    }

    fn notice(happening: &Happening, share: Option<u8>) -> (Urgency, String, String) {
        let notice = Notice::of(happening, share, String::new(), 0.0, None);

        (notice.urgency, notice.title, notice.text)
    }

    fn said(urgency: Urgency, title: &str, text: &str) -> (Urgency, String, String) {
        (urgency, title.to_owned(), text.to_owned())
    }

    #[test]
    fn an_ended_print_is_told_with_its_time_its_filament_and_klippers_words() {
        assert_eq!(
            notice(&ended(Ending::Completed, "", None), None),
            said(
                Urgency::Normal,
                "Finished: benchy.gcode",
                "It took 3 h 12 min and 14.2 m of filament."
            )
        );
        assert_eq!(
            notice(&ended(Ending::Error, "Move out of range", None), None),
            said(
                Urgency::Urgent,
                "Failed: benchy.gcode",
                "Klipper says: Move out of range\nAfter 3 h 12 min and 14.2 m of filament."
            )
        );
        assert_eq!(
            notice(
                &ended(Ending::Cancelled, "", Some(Duration::from_mins(130))),
                None
            ),
            said(
                Urgency::Normal,
                "Cancelled: benchy.gcode",
                "After 3 h 12 min and 14.2 m of filament.\nThat was 2 h 10 min ago."
            )
        );
    }

    #[test]
    fn a_pause_is_told_with_its_reason_and_a_share_as_it_was_asked_for() {
        let paused = Happening::Paused {
            file: "a.gcode".to_owned(),
            why: WhyPaused::FilamentOut {
                sensor: "runout".to_owned(),
            },
            spent: Spent {
                time: Duration::from_secs(50),
                filament: 830.0,
            },
        };
        let share = Happening::ShareReached {
            file: "a.gcode".to_owned(),
            above: 40,
            now_at: 53,
            spent: SPENT,
        };

        assert_eq!(
            notice(&paused, None),
            said(
                Urgency::High,
                "Paused: a.gcode",
                "The filament ran out, says the sensor runout.\nPaused after 50 s."
            )
        );
        assert_eq!(
            notice(&share, Some(50)),
            said(Urgency::Normal, "50 % done: a.gcode", "After 3 h 12 min.")
        );
    }

    #[test]
    fn long_words_are_cut_and_a_title_stays_on_one_line() {
        let long = Happening::Ended {
            file: format!("a\nb{}", "é".repeat(400)),
            how: Ending::Error,
            klippers_words: "x".repeat(5000),
            spent: SPENT,
            ago: None,
        };

        let (_, title, text) = notice(&long, None);

        assert!(title.starts_with("Failed: a bé"));
        assert_eq!(title.chars().count(), LONGEST_TITLE);
        assert!(text.ends_with("x…\nAfter 3 h 12 min and 14.2 m of filament."));
    }
}
