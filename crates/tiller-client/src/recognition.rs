use std::collections::BTreeSet;

use serde::de::DeserializeOwned;
use serde_json::Value;
use tiller_protocol::{
    Call, ErrorCode, Id, Incoming, Request,
    calls::{machine::GetSystemInfo, printer::GetPrinterInfo},
};

use crate::{Likeness, SessionError, Stranger, session::UNAUTHORIZED};

const HARDWARE: i64 = -1;
const HOSTNAME: i64 = -2;
const WHAT_IS_ASKED: [i64; 2] = [HARDWARE, HOSTNAME];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    MayBe,
    AnotherPrinter,
    TellsNothing,
}

#[derive(Debug)]
pub struct Recognition {
    known: Likeness,
    seen: Likeness,
    unanswered: Vec<i64>,
    refusals: usize,
}

impl Recognition {
    pub fn of(known: Likeness) -> Self {
        Self {
            known,
            seen: Likeness::default(),
            unanswered: WHAT_IS_ASKED.to_vec(),
            refusals: 0,
        }
    }

    pub fn frames(&self) -> Result<[String; 2], SessionError> {
        Ok([
            frame(&GetSystemInfo {}, HARDWARE)?,
            frame(&GetPrinterInfo {}, HOSTNAME)?,
        ])
    }

    pub fn is_proven(&self) -> bool {
        self.seen.shows(&self.known)
    }

    pub fn so_far(&self) -> Option<Verdict> {
        let has_told_something = self.unanswered.len() < WHAT_IS_ASKED.len();

        has_told_something.then(|| self.verdict())
    }

    pub fn into_stranger(self) -> Stranger {
        Stranger {
            seen: Likeness {
                needs_no_key: self.refusals == 0,
                ..self.seen
            },
            was_shown_the_key: false,
        }
    }

    pub fn received(&mut self, text: &str) -> Result<Option<Verdict>, SessionError> {
        let Incoming::Response(response) = Incoming::parse(text)? else {
            return Ok(None);
        };
        let Some(Id::Number(id)) = response.id else {
            return Ok(None);
        };

        if !self.unanswered.contains(&id) {
            return Ok(None);
        }

        self.unanswered.retain(|waiting| *waiting != id);

        match response.into_result() {
            Ok(answer) if id == HARDWARE => {
                self.seen.hardware = told::<GetSystemInfo>(answer)
                    .map_or_else(BTreeSet::new, |reply| {
                        Likeness::hardware_of(&reply.system_info)
                    });
            }

            Ok(answer) => {
                self.seen.hostname = told::<GetPrinterInfo>(answer)
                    .map(|info| info.hostname)
                    .filter(|hostname| !hostname.is_empty());
            }

            Err(refusal) => {
                let asks_who_we_are =
                    [UNAUTHORIZED, ErrorCode::INVALID_PARAMS].contains(&refusal.code);

                self.refusals += usize::from(asks_who_we_are);
            }
        }

        let shows_its_hardware = !self.unanswered.contains(&HARDWARE) && self.is_proven();
        let is_over = self.unanswered.is_empty() || shows_its_hardware;

        Ok(is_over.then(|| self.verdict()))
    }

    fn verdict(&self) -> Verdict {
        if self.refusals > 0 && self.seen.is_unknown() {
            Verdict::TellsNothing
        } else if self.known.may_be(&self.seen) {
            Verdict::MayBe
        } else {
            Verdict::AnotherPrinter
        }
    }
}

fn frame<C: Call>(call: &C, id: i64) -> Result<String, SessionError> {
    Request::of(call, Id::Number(id))
        .and_then(|request| serde_json::to_string(&request))
        .map_err(SessionError::Unwritable)
}

fn told<C: Call>(answer: Value) -> Option<C::Reply>
where
    C::Reply: DeserializeOwned,
{
    serde_json::from_value(answer).ok()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn known() -> Likeness {
        Likeness {
            hostname: Some("mainsailos".to_owned()),
            hardware: ["b8:27:eb:00:00:01".to_owned()].into(),
            needs_no_key: false,
        }
    }

    fn answer(id: i64, answer: &Value) -> String {
        let mut frame = json!({"jsonrpc": "2.0", "id": id});

        frame
            .as_object_mut()
            .unwrap()
            .extend(answer.as_object().unwrap().clone());
        frame.to_string()
    }

    fn verdict_on(hardware: &Value, hostname: &Value) -> Option<Verdict> {
        let mut recognition = Recognition::of(known());

        assert_eq!(recognition.received(&answer(77, hostname)).unwrap(), None);

        let first = recognition.received(&answer(HARDWARE, hardware)).unwrap();

        if first.is_some() {
            return first;
        }

        recognition.received(&answer(HOSTNAME, hostname)).unwrap()
    }

    fn with_the_card(address: &str) -> Value {
        json!({"result": {"system_info": {"network": {
            "eth0": {"mac_address": address, "ip_addresses": []},
            "docker0": {"mac_address": "02:42:00:00:00:01", "ip_addresses": []}
        }}}})
    }

    fn named(hostname: &str) -> Value {
        json!({"result": {"state": "ready", "state_message": "", "hostname": hostname}})
    }

    #[test]
    fn a_friends_printer_with_the_same_name_at_the_same_address_is_not_ours() {
        let ours = verdict_on(&with_the_card("B8:27:EB:00:00:01"), &named("mainsailos"));
        let a_friends = verdict_on(&with_the_card("dc:a6:32:00:00:09"), &named("mainsailos"));

        assert_eq!(ours, Some(Verdict::MayBe));
        assert_eq!(a_friends, Some(Verdict::AnotherPrinter));
    }

    #[test]
    fn a_server_that_asks_for_a_key_first_tells_nothing_and_one_without_klipper_little() {
        let refused = json!({"error": {"code": 401, "message": "Unauthorized"}});
        let without_klipper =
            json!({"error": {"code": 503, "message": "Klippy Host not connected"}});

        assert_eq!(verdict_on(&refused, &refused), Some(Verdict::TellsNothing));
        assert_eq!(
            verdict_on(&without_klipper, &without_klipper),
            Some(Verdict::MayBe)
        );
        assert_eq!(
            verdict_on(&without_klipper, &named("ender")),
            Some(Verdict::AnotherPrinter)
        );
    }

    #[test]
    fn a_printer_that_shows_its_hardware_is_not_kept_waiting_for_klipper() {
        let mut ours = Recognition::of(known());
        let mut a_friends = Recognition::of(known());

        assert_eq!(ours.so_far(), None);

        let shown = ours
            .received(&answer(HARDWARE, &with_the_card("b8:27:eb:00:00:01")))
            .unwrap();
        let another = a_friends
            .received(&answer(HARDWARE, &with_the_card("dc:a6:32:00:00:09")))
            .unwrap();

        assert_eq!(shown, Some(Verdict::MayBe));
        assert_eq!(another, None);
        assert_eq!(a_friends.so_far(), Some(Verdict::AnotherPrinter));
    }

    #[test]
    fn what_is_asked_of_a_stranger_says_nothing_of_who_asks() {
        let frames = Recognition::of(known()).frames().unwrap().join("");

        assert!(!frames.contains("mainsailos"));
        assert!(!frames.contains("b8:27"));
    }
}
