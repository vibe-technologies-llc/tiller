use std::fmt::Display;

use hyper::Uri;
use serde::{Deserialize, Serialize};
use tiller_protocol::calls::notices::{
    AddReceiver, ChangeReceiver, NoticeEvent, NoticePicture, NoticeReceiver, QuietTime, TimeOfDay,
};
use uuid::Uuid;

use super::{
    NoticeError,
    happening::Happening,
    services::{Service, Wanted},
};
use crate::ApiError;

const LONGEST_NAME: usize = 100;
const LONGEST_LINK: usize = 1024;
const MOST_SHARES: usize = 10;
const SHARE_UNLESS_CHOSEN: u8 = 50;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Receiver {
    pub id: String,
    pub added: f64,
    pub name: String,
    pub enabled: bool,
    pub events: Vec<NoticeEvent>,
    pub shares: Vec<u8>,
    pub quiet: QuietTime,
    pub picture: NoticePicture,
    pub opens: Option<String>,
    pub service: Service,
}

impl Receiver {
    pub fn add(asked: AddReceiver, others: &[Self], now: f64) -> Result<Self, ApiError> {
        let service = Service::make(
            asked.service,
            Wanted {
                address: asked.address,
                token: asked.token,
                to: asked.to,
            },
        )?;

        let name = match asked.name {
            Some(name) => fit_name(&name, others)?,
            None => free_name(service.label(), others),
        };

        Ok(Self {
            id: Uuid::new_v4().to_string(),
            added: now,
            name,
            enabled: asked.enabled.unwrap_or(true),
            events: in_order(
                &asked
                    .events
                    .unwrap_or_else(|| NoticeEvent::UNLESS_CHOSEN.to_vec()),
            ),
            shares: fit_shares(asked.shares.unwrap_or_else(|| vec![SHARE_UNLESS_CHOSEN]))?,
            quiet: fit_quiet_time(asked.quiet.unwrap_or_default())?,
            picture: asked.picture.unwrap_or_default(),
            opens: asked.opens.as_deref().map(fit_link).transpose()?.flatten(),
            service,
        })
    }

    pub fn brought(
        name: &str,
        added: f64,
        service: Service,
        events: &[NoticeEvent],
    ) -> Result<Self, NoticeError> {
        let id = Uuid::new_v5(&Uuid::NAMESPACE_OID, format!("notifier.{name}").as_bytes());

        Ok(Self {
            id: id.to_string(),
            added,
            name: fit_name(name, &[])?,
            enabled: true,
            events: in_order(events),
            shares: vec![SHARE_UNLESS_CHOSEN],
            quiet: QuietTime::default(),
            picture: NoticePicture::default(),
            opens: None,
            service,
        })
    }

    pub fn changed(&self, asked: ChangeReceiver, all: &[Self]) -> Result<Self, ApiError> {
        let others = all
            .iter()
            .filter(|receiver| receiver.id != self.id)
            .cloned()
            .collect::<Vec<_>>();

        let mut changed = Self {
            service: self.service.changed(Wanted {
                address: asked.address,
                token: asked.token,
                to: asked.to,
            })?,
            ..self.clone()
        };

        if let Some(name) = asked.name {
            changed.name = fit_name(&name, &others)?;
        }

        if let Some(events) = asked.events {
            changed.events = in_order(&events);
        }

        if let Some(shares) = asked.shares {
            changed.shares = fit_shares(shares)?;
        }

        if let Some(quiet) = asked.quiet {
            changed.quiet = fit_quiet_time(quiet)?;
        }

        if let Some(opens) = asked.opens {
            changed.opens = fit_link(&opens)?;
        }

        changed.enabled = asked.enabled.unwrap_or(changed.enabled);
        changed.picture = asked.picture.unwrap_or(changed.picture);

        Ok(changed)
    }

    pub fn is_sent_the_same_way_as(&self, other: &Self) -> bool {
        self.service.origin() == other.service.origin()
    }

    pub fn wants(&self, happening: &Happening, now: TimeOfDay) -> bool {
        let is_asked_for = match happening {
            Happening::MacroSays { receiver, .. } => *receiver == self.name,

            Happening::ShareReached { above, now_at, .. } => {
                self.listens_to(NoticeEvent::Share)
                    && self.share_passed_between(*above, *now_at).is_some()
            }

            told => told.events().iter().any(|event| self.listens_to(*event)),
        };

        self.enabled && is_asked_for && (happening.is_heard_at_night() || !self.quiet.holds_at(now))
    }

    pub fn listens_to(&self, event: NoticeEvent) -> bool {
        self.enabled && self.events.contains(&event)
    }

    pub fn share_passed_between(&self, above: u8, now_at: u8) -> Option<u8> {
        self.shares
            .iter()
            .copied()
            .filter(|share| (above + 1..=now_at).contains(share))
            .max()
    }

    pub fn told(&self) -> NoticeReceiver {
        NoticeReceiver {
            id: self.id.clone(),
            name: self.name.clone(),
            service: self.service.kind(),
            enabled: self.enabled,
            events: self.events.clone(),
            shares: self.shares.clone(),
            quiet: self.quiet,
            picture: self.picture,
            opens: self.opens.clone(),
            address: self.service.origin().to_string(),
            to: self.service.to().map(str::to_owned),
            has_token: self.service.has_token(),
        }
    }
}

fn in_order(events: &[NoticeEvent]) -> Vec<NoticeEvent> {
    NoticeEvent::ALL
        .into_iter()
        .filter(|event| events.contains(event))
        .collect()
}

fn fit_name(name: &str, others: &[Receiver]) -> Result<String, NoticeError> {
    let name = name.trim();
    let is_fit = !name.is_empty()
        && name.chars().count() <= LONGEST_NAME
        && !name.contains(char::is_control);

    if !is_fit {
        Err(NoticeError::UnfitName {
            limit: LONGEST_NAME,
        })
    } else if is_taken(&name, others) {
        Err(NoticeError::NameTaken(name.to_owned()))
    } else {
        Ok(name.to_owned())
    }
}

fn free_name(label: &str, others: &[Receiver]) -> String {
    if !is_taken(&label, others) {
        return label.to_owned();
    }

    let mut number = 2_usize;

    while is_taken(&format_args!("{label} {number}"), others) {
        number += 1;
    }

    format!("{label} {number}")
}

fn is_taken(name: &impl Display, others: &[Receiver]) -> bool {
    let name = name.to_string();

    others.iter().any(|receiver| receiver.name == name)
}

fn fit_shares(mut shares: Vec<u8>) -> Result<Vec<u8>, NoticeError> {
    if let Some(share) = shares.iter().find(|share| !(1..=99).contains(*share)) {
        return Err(NoticeError::UnfitShare(*share));
    }

    shares.sort_unstable();
    shares.dedup();

    if shares.len() > MOST_SHARES {
        return Err(NoticeError::TooManyShares { limit: MOST_SHARES });
    }

    Ok(shares)
}

fn fit_quiet_time(quiet: QuietTime) -> Result<QuietTime, NoticeError> {
    if quiet.enabled && quiet.from == quiet.until {
        Err(NoticeError::QuietTimeWithoutEnd)
    } else {
        Ok(quiet)
    }
}

fn fit_link(link: &str) -> Result<Option<String>, NoticeError> {
    if link.trim().is_empty() {
        return Ok(None);
    }

    let uri = Some(link.trim())
        .filter(|link| link.len() <= LONGEST_LINK)
        .and_then(|link| link.parse::<Uri>().ok())
        .filter(|uri| matches!(uri.scheme_str(), Some("http" | "https")))
        .ok_or(NoticeError::UnfitAddress)?;
    let authority = uri.authority().ok_or(NoticeError::UnfitAddress)?;

    if authority.as_str().contains('@') {
        Err(NoticeError::CredentialsInAddress)
    } else {
        Ok(Some(link.trim().to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::{
        super::happening::{Spent, WhyPaused},
        *,
    };

    const NOON: TimeOfDay = TimeOfDay::at(12, 0);
    const NIGHT: TimeOfDay = TimeOfDay::at(3, 0);

    fn add(asked: Value, others: &[Receiver]) -> Result<Receiver, String> {
        Receiver::add(serde_json::from_value(asked).unwrap(), others, 1.0)
            .map_err(|error| error.to_string())
    }

    fn change(receiver: &Receiver, asked: Value) -> Result<Receiver, String> {
        let mut asked = asked;

        asked["id"] = json!(receiver.id);

        receiver
            .changed(serde_json::from_value(asked).unwrap(), &[])
            .map_err(|error| error.to_string())
    }

    fn token_of(receiver: &Receiver) -> Value {
        serde_json::to_value(&receiver.service).unwrap()["token"].clone()
    }

    #[test]
    fn a_yes_alone_makes_a_receiver_with_a_topic_nobody_guesses() {
        let first = add(json!({}), &[]).unwrap();
        let second = add(json!({}), std::slice::from_ref(&first)).unwrap();

        let topic = |receiver: &Receiver| {
            receiver
                .service
                .subscription("")
                .unwrap()
                .topic
                .reveal()
                .to_owned()
        };

        assert_eq!(
            (first.name.as_str(), second.name.as_str()),
            ("ntfy", "ntfy 2")
        );
        assert_eq!(first.service.origin().to_string(), "https://ntfy.sh");
        assert_eq!(first.events, NoticeEvent::UNLESS_CHOSEN);
        assert_eq!(topic(&first).len(), 26);
        assert!(
            topic(&first)
                .bytes()
                .all(|byte| matches!(byte, b'a'..=b'z' | b'2'..=b'7'))
        );
        assert_ne!(topic(&first), topic(&second));
    }

    #[test]
    fn a_token_does_not_follow_to_another_address() {
        for (asked, moved_to) in [
            (
                json!({"address": "https://ntfy.example", "token": "tk_1"}),
                "https://elsewhere.example",
            ),
            (
                json!({"service": "webhook", "address": "https://a.example/x", "token": "tk_1"}),
                "https://b.example/x",
            ),
        ] {
            let receiver = add(asked, &[]).unwrap();
            let renamed = change(&receiver, json!({"name": "other"})).unwrap();
            let moved = change(&receiver, json!({"address": moved_to})).unwrap();
            let cleared = change(&receiver, json!({"token": ""})).unwrap();

            assert_eq!(token_of(&receiver), "tk_1");
            assert_eq!(token_of(&renamed), "tk_1");
            assert_eq!(token_of(&moved), Value::Null);
            assert_eq!(token_of(&cleared), Value::Null);
        }

        let matrix = add(
            json!({
                "service": "matrix",
                "address": "https://matrix.example",
                "token": "tk_1",
                "to": "!room:matrix.example"
            }),
            &[],
        )
        .unwrap();

        assert_eq!(
            change(&matrix, json!({"address": "https://elsewhere.example"})).unwrap_err(),
            "Matrix needs a token"
        );
    }

    #[test]
    fn what_makes_no_sense_is_refused() {
        for (asked, refusal) in [
            (json!({"service": "webhook"}), "Webhook needs an address"),
            (
                json!({"service": "discord", "address": "https://example.com/api/webhooks/1/x"}),
                "that is not the address of a Discord webhook, which begins with \
                 https://discord.com/api/webhooks/",
            ),
            (
                json!({"service": "discord", "address": "http://discord.com/api/webhooks/1/x"}),
                "that is not the address of a Discord webhook, which begins with \
                 https://discord.com/api/webhooks/",
            ),
            (
                json!({"service": "telegram", "token": "1:a/../b", "to": "5"}),
                "that is not a token of the kind Telegram gives out",
            ),
            (
                json!({"service": "telegram", "token": "1:ab", "to": "me"}),
                "a chat of Telegram is a number such as -1001234567890, or a name such as \
                 @printers",
            ),
            (json!({"to": "somebody"}), "Ntfy has no use for 'to'"),
            (
                json!({"token": "a\r\nb"}),
                "that is not a token of the kind Ntfy gives out",
            ),
            (
                json!({"address": "https://ntfy.example/topic"}),
                "only the server is needed here, without anything after its name",
            ),
            (
                json!({"shares": [50, 100]}),
                "a share of the print lies between 1 and 99 percent, 100 does not",
            ),
            (
                json!({"quiet": {"enabled": true, "from": "22:00", "until": "22:00"}}),
                "a quiet time ends at another time than it begins",
            ),
            (
                json!({"opens": "javascript:alert(1)"}),
                "that is not an address, which looks like https://ntfy.example.com",
            ),
        ] {
            assert_eq!(add(asked.clone(), &[]).unwrap_err(), refusal, "{asked}");
        }
    }

    #[test]
    fn a_receiver_hears_what_it_chose_and_at_night_only_failures() {
        let spent = Spent::default();
        let file = "a.gcode".to_owned();

        let paused = Happening::Paused {
            file: file.clone(),
            why: WhyPaused::NotTold,
            spent,
        };
        let first_layer = Happening::FirstLayerDone {
            file: file.clone(),
            spent,
        };
        let shut_down = Happening::KlipperShutDown {
            klippers_words: String::new(),
        };
        let share = Happening::ShareReached {
            file,
            above: 20,
            now_at: 80,
            spent,
        };

        let receiver = add(
            json!({
                "events": ["paused", "shutdown", "share"],
                "shares": [75, 20, 50],
                "quiet": {"enabled": true, "from": "22:00", "until": "07:00"}
            }),
            &[],
        )
        .unwrap();
        let switched_off = change(&receiver, json!({"enabled": false})).unwrap();

        assert!(receiver.wants(&paused, NOON));
        assert!(!receiver.wants(&paused, NIGHT));
        assert!(receiver.wants(&shut_down, NIGHT));
        assert!(!receiver.wants(&first_layer, NOON));
        assert!(receiver.wants(&share, NOON));
        assert_eq!(receiver.share_passed_between(20, 80), Some(75));
        assert_eq!(receiver.share_passed_between(75, 80), None);
        assert!(!switched_off.wants(&shut_down, NOON));
    }
}
