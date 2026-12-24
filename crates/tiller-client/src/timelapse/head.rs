use std::time::Duration;

use tiller_protocol::calls::timelapse::{TimelapseMode, TimelapseSettings};

use super::{TimelapseDeed, film::playing_time};
use crate::{Deed, Fact, Phase, Session, Tone, format, printer::file_name};

const NEXT_PRINT: &str = "The next print is recorded by itself.";

#[derive(Clone, Debug, PartialEq)]
pub struct TimelapseHead {
    pub headline: String,
    pub tone: Tone,
    pub words: String,
    pub trouble: Option<String>,
    pub rendering: Option<Rendering>,
    pub facts: Vec<Fact>,
    pub picture: Option<String>,
    pub caption: String,
    pub deeds: Vec<Deed>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rendering {
    pub fraction: Option<f64>,
    pub words: String,
}

struct Told {
    headline: String,
    tone: Tone,
    words: String,
}

impl TimelapseHead {
    pub const TITLE: &str = "Recording";

    pub fn of(session: &Session) -> Option<Self> {
        let timelapse = session.timelapse();

        if !timelapse.is_known() {
            return None;
        }

        let Told {
            headline,
            tone,
            words,
        } = told(session);

        let has_pictures = timelapse.recorded().pictures > 0;
        let is_of_this_print = is_recording(session) || !session.printer().has_a_job();

        let shows_the_last = has_pictures && is_of_this_print;

        let picture = if shows_the_last {
            timelapse.picture()
        } else {
            None
        };
        let look = if picture.is_none() && timelapse.is_on() {
            timelapse.look_through_the_camera()
        } else {
            None
        };

        let caption = if picture.is_some() {
            format!("Picture {}", timelapse.recorded().pictures)
        } else if look.is_some() {
            "What the camera sees".to_owned()
        } else {
            "The first picture is shown here".to_owned()
        };

        let deeds = if has_pictures {
            vec![TimelapseDeed::Render, TimelapseDeed::SavePictures]
        } else {
            Vec::new()
        };

        Some(Self {
            headline,
            tone,
            words,
            trouble: trouble(session),
            rendering: rendering(session),
            facts: facts(session, shows_the_last),
            picture: picture.or(look),
            caption,
            deeds: deeds
                .into_iter()
                .map(|deed| Deed {
                    label: deed.label().to_owned(),
                    action: deed.into(),
                })
                .collect(),
        })
    }
}

pub(super) fn length_of(settings: &TimelapseSettings, pictures: u32) -> String {
    let rate = settings.frame_rate_for(pictures).max(1);
    let shown = pictures.saturating_add(settings.duplicatelastframe);

    playing_time(Duration::from_secs(shown.into()) / rate)
}

fn is_recording(session: &Session) -> bool {
    let timelapse = session.timelapse();
    let recorded = timelapse.recorded();

    session.printer().has_a_job()
        && timelapse.is_on()
        && recorded.is_recording.unwrap_or(recorded.pictures > 0)
}

fn told(session: &Session) -> Told {
    let timelapse = session.timelapse();
    let recorded = timelapse.recorded();
    let settings = timelapse.settings();
    let printer = session.printer();
    let summary = session.summary();

    let saying = |headline: &str, tone, words: &str| Told {
        headline: headline.to_owned(),
        tone,
        words: words.to_owned(),
    };

    if !matches!(session.phase(), Phase::Waiting | Phase::Live) {
        return saying(
            summary.headline,
            Tone::Quiet,
            "What is shown here is from before.",
        );
    }

    if timelapse.render().is_some() {
        return saying(
            "Making the video",
            Tone::Good,
            "It takes a while. It goes on without this page.",
        );
    }

    if !settings.enabled {
        return saying(
            "Off",
            Tone::Quiet,
            "Turn it on, and every print from then on becomes a short video.",
        );
    }

    if timelapse.cameras().is_some_and(<[_]>::is_empty) {
        return saying(
            "On, but there is no camera",
            Tone::Warning,
            "Nothing is recorded until the printer has one. docs/cameras.md tells how to add it.",
        );
    }

    if !recorded.is_known {
        return saying("On", Tone::Quiet, "");
    }

    if is_recording(session) {
        let words = match settings.mode {
            TimelapseMode::LayerMacro => "A picture is taken at every layer.".to_owned(),
            TimelapseMode::Hyperlapse => format!(
                "A picture is taken every {}.",
                format::duration(Duration::from_secs(settings.hyperlapse_cycle.into()))
            ),
        };

        return Told {
            headline: match printer.job().name() {
                "" => "Recording".to_owned(),
                name => format!("Recording {name}"),
            },
            tone: Tone::Good,
            words,
        };
    }

    if printer.has_a_job() {
        return saying(
            "Waiting for the first picture",
            Tone::Quiet,
            match settings.mode {
                TimelapseMode::LayerMacro => "It is taken when the next layer begins.",
                TimelapseMode::Hyperlapse => "It is taken in a moment.",
            },
        );
    }

    if recorded.waits_for_its_video {
        return saying(
            "The video is made soon",
            Tone::Good,
            "It begins once the printer has rested for a moment.",
        );
    }

    if summary.is_trouble {
        return saying(
            "On",
            Tone::Quiet,
            &format!(
                "{}. The next print is recorded once Klipper runs again.",
                summary.headline
            ),
        );
    }

    let print = recorded.print.as_deref().map(file_name);

    match (recorded.pictures, timelapse.is_ours(), print) {
        (0, _, _) | (_, false, _) => saying("Ready for the next print", Tone::Good, NEXT_PRINT),

        (_, true, print) => Told {
            headline: "Ready for the next print".to_owned(),
            tone: Tone::Good,
            words: format!(
                "The pictures of {} are kept until then, without a video so far.",
                print.unwrap_or("the last print")
            ),
        },
    }
}

fn trouble(session: &Session) -> Option<String> {
    let timelapse = session.timelapse();
    let wanted = &timelapse.settings().camera;

    let gone = timelapse
        .cameras()
        .is_some_and(|cameras| !cameras.is_empty())
        && timelapse.camera().is_none()
        && timelapse.is_on();

    if gone {
        return Some(format!(
            "The camera {wanted} is not there anymore. Choose another one below."
        ));
    }

    timelapse
        .recorded()
        .trouble
        .as_deref()
        .map(str::trim)
        .filter(|words| !words.is_empty())
        .map(|words| {
            if words.ends_with(['.', '!', '?']) {
                words.to_owned()
            } else {
                format::sentence(words)
            }
        })
}

fn rendering(session: &Session) -> Option<Rendering> {
    let render = session.timelapse().render()?;
    let fraction = render.percent.map(|percent| f64::from(percent) / 100.0);

    Some(Rendering {
        fraction,
        words: fraction.map_or_else(|| "Under way".to_owned(), format::whole_progress),
    })
}

fn facts(session: &Session, shows_the_last: bool) -> Vec<Fact> {
    let timelapse = session.timelapse();
    let recorded = timelapse.recorded();
    let settings = timelapse.settings();

    let counted = shows_the_last;
    let missed = recorded.missed.filter(|_| counted || is_recording(session));

    let facts = [
        (
            "Camera",
            timelapse.camera().map(|camera| camera.name.clone()),
        ),
        ("Pictures", counted.then(|| recorded.pictures.to_string())),
        ("Missed", missed.map(|missed| missed.to_string())),
        (
            "Video",
            counted.then(|| length_of(settings, recorded.pictures)),
        ),
    ];

    facts
        .into_iter()
        .filter_map(|(label, value)| value.map(|value| Fact { label, value }))
        .collect()
}
