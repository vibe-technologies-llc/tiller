use std::fmt::{self, Display, Formatter};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{Call, Secret};

const MINUTES_IN_AN_HOUR: u16 = 60;
const HOURS_IN_A_DAY: u16 = 24;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeEvent {
    Finished,
    Failed,
    Cancelled,
    Paused,
    FirstLayer,
    Share,
    Shutdown,
    QueueWaits,
}

impl NoticeEvent {
    pub const ALL: [Self; 8] = [
        Self::Finished,
        Self::Failed,
        Self::Cancelled,
        Self::Paused,
        Self::FirstLayer,
        Self::Share,
        Self::Shutdown,
        Self::QueueWaits,
    ];
    pub const UNLESS_CHOSEN: [Self; 4] =
        [Self::Finished, Self::Failed, Self::Paused, Self::Shutdown];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeService {
    #[default]
    Ntfy,
    Webhook,
    Discord,
    Telegram,
    Matrix,
    AppriseJson,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticePicture {
    #[default]
    None,
    Preview,
    Camera,
}

#[derive(Debug, Error)]
#[error("Invalid time of day: {0}. It is written as 22:00")]
pub struct NotATimeOfDay(String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
#[serde(try_from = "String", into = "String")]
pub struct TimeOfDay {
    minutes: u16,
}

impl TimeOfDay {
    pub const fn at(hour: u16, minute: u16) -> Self {
        Self {
            minutes: (hour % HOURS_IN_A_DAY) * MINUTES_IN_AN_HOUR + minute % MINUTES_IN_AN_HOUR,
        }
    }
}

impl TryFrom<String> for TimeOfDay {
    type Error = NotATimeOfDay;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let number = |digits: &str, below: u16| {
            let is_written_in_digits =
                (1..=2).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());

            digits
                .parse::<u16>()
                .ok()
                .filter(|number| is_written_in_digits && *number < below)
        };

        let read = text.trim().split_once(':').and_then(|(hour, minute)| {
            Some(Self::at(
                number(hour, HOURS_IN_A_DAY)?,
                number(minute, MINUTES_IN_AN_HOUR)?,
            ))
        });

        read.ok_or(NotATimeOfDay(text))
    }
}

impl Display for TimeOfDay {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let (hour, minute) = (
            self.minutes / MINUTES_IN_AN_HOUR,
            self.minutes % MINUTES_IN_AN_HOUR,
        );

        write!(formatter, "{hour:02}:{minute:02}")
    }
}

impl From<TimeOfDay> for String {
    fn from(time: TimeOfDay) -> Self {
        time.to_string()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct QuietTime {
    pub enabled: bool,
    pub from: TimeOfDay,
    pub until: TimeOfDay,
}

impl QuietTime {
    pub fn holds_at(self, now: TimeOfDay) -> bool {
        let is_within = if self.from <= self.until {
            (self.from..self.until).contains(&now)
        } else {
            now >= self.from || now < self.until
        };

        self.enabled && is_within
    }
}

impl Default for QuietTime {
    fn default() -> Self {
        Self {
            enabled: false,
            from: TimeOfDay::at(22, 0),
            until: TimeOfDay::at(7, 0),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct NoticeReceiver {
    pub id: String,
    pub name: String,
    pub service: NoticeService,
    pub enabled: bool,
    pub events: Vec<NoticeEvent>,
    pub shares: Vec<u8>,
    pub quiet: QuietTime,
    pub picture: NoticePicture,
    pub opens: Option<String>,
    pub address: String,
    pub to: Option<String>,
    pub has_token: bool,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ListReceivers {}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct ReceiverList {
    pub receivers: Vec<NoticeReceiver>,
    pub opens_unless_chosen: Option<String>,
}

impl Call for ListReceivers {
    const METHOD: &'static str = "tiller.notices.list";

    type Reply = ReceiverList;
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Subscription {
    pub server: String,
    pub topic: Secret,
    pub address: Secret,
    pub qr_code_for_android: Secret,
    pub qr_code_for_iphone: Secret,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SavedReceiver {
    pub receiver: NoticeReceiver,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subscription: Option<Subscription>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct AddReceiver {
    #[serde(default)]
    pub service: NoticeService,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events: Option<Vec<NoticeEvent>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shares: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet: Option<QuietTime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<NoticePicture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<Secret>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<Secret>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

impl Call for AddReceiver {
    const METHOD: &'static str = "tiller.notices.add";

    type Reply = SavedReceiver;
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct ChangeReceiver {
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub events: Option<Vec<NoticeEvent>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shares: Option<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quiet: Option<QuietTime>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture: Option<NoticePicture>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opens: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub address: Option<Secret>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<Secret>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

impl Call for ChangeReceiver {
    const METHOD: &'static str = "tiller.notices.change";

    type Reply = SavedReceiver;
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct RemoveReceiver {
    pub id: String,
}

impl Call for RemoveReceiver {
    const METHOD: &'static str = "tiller.notices.remove";

    type Reply = SavedReceiver;
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct TestReceiver {
    pub id: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct ReceiverTest {
    pub id: String,
    pub arrived: bool,
    pub outcome: String,
}

impl Call for TestReceiver {
    const METHOD: &'static str = "tiller.notices.test";

    type Reply = ReceiverTest;
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ListNotifiers {}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct Notifier {
    pub name: String,
    pub url: String,
    pub events: Vec<String>,
    pub body: Option<String>,
    pub title: Option<String>,
    pub attach: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct NotifierList {
    pub notifiers: Vec<Notifier>,
}

impl Call for ListNotifiers {
    const METHOD: &'static str = "server.notifiers.list";

    type Reply = NotifierList;
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_time_of_day_is_read_and_written_as_people_write_it() {
        let read = |text: &str| TimeOfDay::try_from(text.to_owned());

        assert_eq!(read("22:00").unwrap(), TimeOfDay::at(22, 0));
        assert_eq!(read(" 7:05 ").unwrap().to_string(), "07:05");

        for text in ["", "24:00", "12:60", "12", "+1:00", "1:2:3", "012:00", ":"] {
            assert!(read(text).is_err(), "{text:?}");
        }
    }

    #[test]
    fn a_quiet_time_reaches_over_midnight_and_ends_when_it_says() {
        let night = QuietTime {
            enabled: true,
            ..QuietTime::default()
        };
        let noon = QuietTime {
            enabled: true,
            from: TimeOfDay::at(12, 0),
            until: TimeOfDay::at(13, 0),
        };

        assert!(night.holds_at(TimeOfDay::at(22, 0)));
        assert!(night.holds_at(TimeOfDay::at(3, 0)));
        assert!(!night.holds_at(TimeOfDay::at(7, 0)));
        assert!(!night.holds_at(TimeOfDay::at(21, 59)));
        assert!(noon.holds_at(TimeOfDay::at(12, 30)));
        assert!(!noon.holds_at(TimeOfDay::at(13, 0)));
        assert!(!QuietTime::default().holds_at(TimeOfDay::at(3, 0)));
    }

    #[test]
    fn a_subscription_travels_whole_and_prints_nothing_of_its_topic() {
        let said = json!({
            "server": "https://ntfy.sh",
            "topic": "k3b9q",
            "address": "https://ntfy.sh/k3b9q",
            "qr_code_for_android": "ntfy://ntfy.sh/k3b9q",
            "qr_code_for_iphone": "https://ntfy.sh/k3b9q",
            "warnings": []
        });

        let subscription: Subscription = serde_json::from_value(said.clone()).unwrap();

        assert!(!format!("{subscription:?}").contains("k3b9q"));
        assert_eq!(serde_json::to_value(&subscription).unwrap(), said);
    }
}
