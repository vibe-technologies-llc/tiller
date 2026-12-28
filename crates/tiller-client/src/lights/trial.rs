use std::{collections::BTreeMap, time::Duration};

use tiller_protocol::calls::lights::{LightsStatus, PreviewLights, StripFollows};

use super::words::strip_called;

const LASTS: Duration = Duration::from_secs(20);
const AS_GOOD_AS_OVER: Duration = Duration::from_secs(19);
const LOOKED_AT_AFTER: Duration = Duration::from_secs(21);
const LOOKED_AT_AGAIN_AFTER: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum TrialEnd {
    RanOut,
    Replaced,
    LinkLost,
    Refused(String),
}

#[derive(Clone, Debug)]
pub(crate) enum TrialErrand {
    Show(Box<PreviewLights>),
    End(String),
}

struct Seen {
    call: PreviewLights,
    since: Duration,
    look_at: Duration,
}

#[derive(Default)]
pub(super) struct Trial {
    wants: BTreeMap<String, PreviewLights>,
    seen: BTreeMap<String, Seen>,
    under_way: Option<TrialErrand>,
    ended: Option<TrialEnd>,
    answers: u64,
}

impl Trial {
    pub fn is_wanted(&self) -> bool {
        !self.wants.is_empty()
    }

    pub fn is_seen(&self) -> bool {
        self.is_wanted() && self.wants.keys().all(|strip| self.seen.contains_key(strip))
    }

    pub fn is_ours(&self, strip: &str) -> bool {
        self.wants.contains_key(strip) || self.seen.contains_key(strip)
    }

    pub fn ended(&self) -> Option<&TrialEnd> {
        self.ended.as_ref()
    }

    pub fn answers(&self) -> u64 {
        self.answers
    }

    pub fn follow(&mut self, calls: Vec<PreviewLights>) {
        self.ended = None;
        self.wants = calls
            .into_iter()
            .map(|call| (call.strip.clone(), call))
            .collect();
    }

    pub fn stop(&mut self) {
        self.wants.clear();
        self.ended = None;
    }

    pub fn lost(&mut self) {
        let was_on = self.is_wanted();

        self.wants.clear();
        self.seen.clear();
        self.under_way = None;

        if was_on {
            self.ended = Some(TrialEnd::LinkLost);
        }
    }

    pub fn next_errand(&mut self) -> Option<TrialErrand> {
        if self.under_way.is_some() {
            return None;
        }

        let errand = self
            .seen
            .keys()
            .find(|strip| !self.wants.contains_key(*strip))
            .map(|strip| TrialErrand::End(strip.clone()))
            .or_else(|| {
                self.wants
                    .values()
                    .find(|call| {
                        self.seen
                            .get(&call.strip)
                            .is_none_or(|seen| !shows_the_same(&seen.call, call))
                    })
                    .map(|call| TrialErrand::Show(Box::new(call.clone())))
            })?;

        self.under_way = Some(errand.clone());
        Some(errand)
    }

    pub fn was_answered(&mut self, refusal: Option<&str>, now: Duration) {
        self.answers += 1;

        match (self.under_way.take(), refusal) {
            (Some(TrialErrand::End(strip)), _) => {
                self.seen.remove(&strip);
            }

            (Some(TrialErrand::Show(call)), None) => {
                self.seen.insert(
                    call.strip.clone(),
                    Seen {
                        call: *call,
                        since: now,
                        look_at: now + LOOKED_AT_AFTER,
                    },
                );
            }

            (Some(TrialErrand::Show(_)), Some(words)) => {
                self.end_with(TrialEnd::Refused(words.to_owned()));
            }

            (None, _) => {}
        }
    }

    pub fn doubts(&self, status: &LightsStatus) -> bool {
        self.under_way.is_none() && self.over_on(status).is_some()
    }

    pub fn believe(&mut self, status: &LightsStatus, now: Duration) -> bool {
        if self.under_way.is_some() {
            return false;
        }

        let mut has_changed = false;

        while let Some(strip) = self.over_on(status) {
            has_changed = true;

            let since = self.seen.remove(&strip).map_or(now, |seen| seen.since);

            if self.wants.contains_key(&strip) {
                self.end_with(if now >= since + AS_GOOD_AS_OVER {
                    TrialEnd::RanOut
                } else {
                    TrialEnd::Replaced
                });
            }
        }

        has_changed
    }

    pub fn next_look(&self) -> Option<Duration> {
        self.seen.values().map(|seen| seen.look_at).min()
    }

    pub fn is_time_to_look(&mut self, now: Duration) -> bool {
        let mut is_time = false;

        for seen in self.seen.values_mut().filter(|seen| now >= seen.look_at) {
            seen.look_at = now + LOOKED_AT_AGAIN_AFTER;
            is_time = true;
        }

        is_time
    }

    fn over_on(&self, status: &LightsStatus) -> Option<String> {
        self.seen
            .keys()
            .find(|strip| {
                strip_called(status, strip)
                    .is_none_or(|strip| strip.follows != StripFollows::Preview)
            })
            .cloned()
    }

    fn end_with(&mut self, end: TrialEnd) {
        self.wants.clear();
        self.ended = Some(end);
    }
}

impl TrialEnd {
    pub fn in_words(&self) -> String {
        match self {
            Self::RanOut => format!(
                "The preview ended by itself after {} seconds.",
                LASTS.as_secs()
            ),

            Self::Replaced => {
                "The preview ended, since something else changed the lights.".to_owned()
            }

            Self::LinkLost => {
                "The connection was lost, and the preview with it. It ends by itself \
                               within 20 seconds."
                    .to_owned()
            }

            Self::Refused(words) => format!("There is no preview: {words}"),
        }
    }
}

fn shows_the_same(one: &PreviewLights, other: &PreviewLights) -> bool {
    let looks_the_same = one.stage == other.stage
        && one.progress.to_bits() == other.progress.to_bits()
        && one.looks == other.looks
        && one.settings.brightness == other.settings.brightness
        && one.settings.is_reversed == other.settings.is_reversed
        && one.settings.parts.len() == other.settings.parts.len();

    looks_the_same
        && one
            .settings
            .parts
            .iter()
            .zip(&other.settings.parts)
            .all(|(one, other)| {
                one.first == other.first
                    && one.last == other.last
                    && one.is_reversed == other.is_reversed
                    && one.brightness == other.brightness
                    && one.always == other.always
                    && one.looks == other.looks
            })
}
