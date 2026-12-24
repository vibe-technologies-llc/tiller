use tiller_protocol::{KlippyState, objects::JobState};

use crate::{Action, Phase, Session, SigningIn, format};

const NOT_RUNNING: &str = "The server answers, but Klipper does not. Its service may be stopped, or \
                           still loading.";

const FIRMWARE_RESTART: &str = "FIRMWARE_RESTART";

static FIRMWARE_FIRST: [Action; 2] = [Action::RestartFirmware, Action::RestartKlipper];
static KLIPPER_FIRST: [Action; 2] = [Action::RestartKlipper, Action::RestartFirmware];

#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    pub tone: Tone,
    pub headline: &'static str,
    pub words: String,
    pub advice: &'static str,
    pub remedies: &'static [Action],
    pub is_trouble: bool,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Tone {
    Quiet,
    Good,
    Warning,
    Danger,
}

impl Session {
    pub fn summary(&self) -> Summary {
        let klippy = self.printer().klippy();

        let trouble = |tone, headline, words: &str| Summary {
            tone,
            headline,
            words: words.trim().to_owned(),
            advice: "",
            remedies: &[],
            is_trouble: true,
        };

        match self.phase() {
            Phase::Offline => return trouble(Tone::Warning, Phase::Offline.headline(), ""),
            Phase::Opening => return trouble(Tone::Quiet, Phase::Opening.headline(), ""),

            Phase::Refused if self.wants_a_key() => {
                return Summary {
                    advice: match self.rejection() {
                        Some(rejection) => rejection.advice(),

                        None if self.asks_for_a_key_all_of_a_sudden() => {
                            SigningIn::WANTED_ALL_OF_A_SUDDEN
                        }

                        None => SigningIn::WANTED,
                    },
                    ..trouble(Tone::Warning, SigningIn::HEADLINE, "")
                };
            }

            Phase::Refused => {
                let words = self.refusal().map_or("", |refusal| &refusal.message);

                return trouble(Tone::Danger, Phase::Refused.headline(), words);
            }

            Phase::Waiting | Phase::Live => {}
        }

        match klippy.state {
            KlippyState::Disconnected => Summary {
                advice: NOT_RUNNING,
                ..trouble(Tone::Danger, klippy.headline(), "")
            },

            KlippyState::Startup => trouble(Tone::Warning, klippy.headline(), &klippy.message),

            KlippyState::Shutdown | KlippyState::Error => Summary {
                remedies: if klippy.message.contains(FIRMWARE_RESTART) {
                    &FIRMWARE_FIRST
                } else {
                    &KLIPPER_FIRST
                },
                ..trouble(Tone::Danger, klippy.headline(), &klippy.message)
            },

            KlippyState::Ready if self.phase() == Phase::Waiting => {
                trouble(Tone::Warning, Phase::Waiting.headline(), "")
            }

            KlippyState::Ready => self.job_summary(),
        }
    }

    pub fn title(&self, printer_name: &str) -> String {
        let summary = self.summary();
        let job = self.printer().job();
        let is_under_way = !summary.is_trouble && self.printer().has_a_job();

        if is_under_way {
            let progress = format::whole_progress(job.progress);

            format!("{progress} · {} · {printer_name}", summary.headline)
        } else {
            format!("{} · {printer_name}", summary.headline)
        }
    }

    fn job_summary(&self) -> Summary {
        let job = self.printer().job();
        let (tone, headline) = match self.printer().job_state() {
            JobState::Standby => (Tone::Quiet, "Ready"),
            JobState::Paused => (Tone::Warning, "Paused"),
            JobState::Printing | JobState::Complete => (Tone::Good, job.state_words()),
            JobState::Cancelled => (Tone::Quiet, job.state_words()),
            JobState::Error => (Tone::Danger, job.state_words()),
        };

        Summary {
            tone,
            headline,
            words: job.message.trim().to_owned(),
            advice: "",
            remedies: &[],
            is_trouble: false,
        }
    }
}
