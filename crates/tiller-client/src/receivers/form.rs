use std::fmt::{self, Debug, Formatter};

use tiller_protocol::{
    Secret,
    calls::notices::{
        AddReceiver, ChangeReceiver, NoticeEvent, NoticePicture, NoticeReceiver, NoticeService,
        QuietTime, TimeOfDay,
    },
};

use super::{
    ReceiverDeed,
    events::{event_name, service_name},
};
use crate::{Action, Session};

const LONGEST_NAME: usize = 100;
const MOST_SHARES: usize = 10;
const USUAL_SHARE: u8 = 50;
const DISCORD_WEBHOOKS: [&str; 4] = [
    "https://discord.com/api/webhooks/",
    "https://discordapp.com/api/webhooks/",
    "https://canary.discord.com/api/webhooks/",
    "https://ptb.discord.com/api/webhooks/",
];
const SERVICES: [NoticeService; 6] = [
    NoticeService::Ntfy,
    NoticeService::Discord,
    NoticeService::Telegram,
    NoticeService::Matrix,
    NoticeService::AppriseJson,
    NoticeService::Webhook,
];
const PICTURES: [NoticePicture; 3] = [
    NoticePicture::None,
    NoticePicture::Preview,
    NoticePicture::Camera,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReceiverText {
    Name,
    Address,
    Token,
    To,
    Shares,
    From,
    Until,
    Opens,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ReceiverField {
    pub label: &'static str,
    pub example: String,
    pub is_secret: bool,
    pub help: Option<&'static str>,
}

#[derive(Clone, PartialEq, Eq)]
pub struct ReceiverForm {
    kept: Option<NoticeReceiver>,
    taken: Vec<String>,
    opens_unless_chosen: Option<String>,
    service: NoticeService,
    name: String,
    address: String,
    token: String,
    to: String,
    events: Vec<NoticeEvent>,
    shares: String,
    is_quiet: bool,
    from: String,
    until: String,
    picture: NoticePicture,
    opens: String,
    was_entered: bool,
}

impl ReceiverForm {
    pub const SERVICE: &str = "Service";
    pub const EVENTS: &str = "Tell me when";
    pub const QUIET: &str = "Quiet time";
    pub const QUIET_HELP: &str =
        "Only failures and shutdowns come through then. The rest is not sent later.";
    pub const PICTURE: &str = "Picture";
    pub const PICTURE_HELP: &str = "A picture leaves your home with the notice.";
    pub const SAVE: &str = "Save";
    pub const ADD: &str = "Add";
    pub const BACK: &str = "Back";

    pub fn new(session: &Session) -> Self {
        let quiet = QuietTime::default();

        Self {
            kept: None,
            taken: names_but(session, None),
            opens_unless_chosen: session.receivers().opens_unless_chosen().map(str::to_owned),
            service: NoticeService::default(),
            name: String::new(),
            address: String::new(),
            token: String::new(),
            to: String::new(),
            events: NoticeEvent::UNLESS_CHOSEN.to_vec(),
            shares: USUAL_SHARE.to_string(),
            is_quiet: quiet.enabled,
            from: quiet.from.to_string(),
            until: quiet.until.to_string(),
            picture: NoticePicture::default(),
            opens: String::new(),
            was_entered: false,
        }
    }

    pub fn of(session: &Session, receiver: &NoticeReceiver) -> Self {
        let shares: Vec<_> = receiver.shares.iter().map(u8::to_string).collect();

        Self {
            taken: names_but(session, Some(&receiver.id)),
            service: receiver.service,
            name: receiver.name.clone(),
            to: receiver.to.clone().unwrap_or_default(),
            events: receiver.events.clone(),
            shares: shares.join(", "),
            is_quiet: receiver.quiet.enabled,
            from: receiver.quiet.from.to_string(),
            until: receiver.quiet.until.to_string(),
            picture: receiver.picture,
            opens: receiver.opens.clone().unwrap_or_default(),
            kept: Some(receiver.clone()),
            ..Self::new(session)
        }
    }

    pub fn title(&self) -> String {
        match &self.kept {
            Some(kept) => format!("Change {}", kept.name),
            None => "Another service".to_owned(),
        }
    }

    pub fn save_words(&self) -> &'static str {
        if self.kept.is_some() {
            Self::SAVE
        } else {
            Self::ADD
        }
    }

    pub fn services(&self) -> Option<Vec<&'static str>> {
        self.kept
            .is_none()
            .then(|| SERVICES.into_iter().map(service_name).collect())
    }

    pub fn service(&self) -> usize {
        SERVICES
            .into_iter()
            .position(|service| service == self.service)
            .unwrap_or_default()
    }

    pub fn choose_service(&mut self, index: usize) {
        if self.kept.is_none()
            && let Some(service) = SERVICES.get(index)
        {
            self.service = *service;
            self.address.clear();
            self.token.clear();
            self.to.clear();
            self.was_entered = false;
        }
    }

    pub fn service_texts(&self) -> Vec<ReceiverText> {
        use ReceiverText::{Address, To, Token};

        match self.service {
            NoticeService::Ntfy | NoticeService::Webhook | NoticeService::AppriseJson => {
                vec![Address, Token]
            }

            NoticeService::Discord => vec![Address],
            NoticeService::Telegram => vec![Token, To],
            NoticeService::Matrix => vec![Address, Token, To],
        }
    }

    pub fn events(&self) -> Vec<(&'static str, bool)> {
        NoticeEvent::ALL
            .into_iter()
            .map(|event| (event_name(event), self.events.contains(&event)))
            .collect()
    }

    pub fn tick_event(&mut self, index: usize, is_on: bool) {
        let Some(&ticked) = NoticeEvent::ALL.get(index) else {
            return;
        };

        self.events = NoticeEvent::ALL
            .into_iter()
            .filter(|&event| {
                if event == ticked {
                    is_on
                } else {
                    self.events.contains(&event)
                }
            })
            .collect();
        self.was_entered = false;
    }

    pub fn tells_shares(&self) -> bool {
        self.events.contains(&NoticeEvent::Share)
    }

    pub fn is_quiet(&self) -> bool {
        self.is_quiet
    }

    pub fn set_quiet(&mut self, is_quiet: bool) {
        self.is_quiet = is_quiet;
        self.was_entered = false;
    }

    pub fn pictures() -> [&'static str; 3] {
        ["None", "Preview", "Camera"]
    }

    pub fn picture(&self) -> usize {
        PICTURES
            .into_iter()
            .position(|picture| picture == self.picture)
            .unwrap_or_default()
    }

    pub fn choose_picture(&mut self, index: usize) {
        if let Some(picture) = PICTURES.get(index) {
            self.picture = *picture;
        }
    }

    pub fn text(&self, slot: ReceiverText) -> &str {
        match slot {
            ReceiverText::Name => &self.name,
            ReceiverText::Address => &self.address,
            ReceiverText::Token => &self.token,
            ReceiverText::To => &self.to,
            ReceiverText::Shares => &self.shares,
            ReceiverText::From => &self.from,
            ReceiverText::Until => &self.until,
            ReceiverText::Opens => &self.opens,
        }
    }

    pub fn type_text(&mut self, slot: ReceiverText, text: String) {
        let field = match slot {
            ReceiverText::Name => &mut self.name,
            ReceiverText::Address => &mut self.address,
            ReceiverText::Token => &mut self.token,
            ReceiverText::To => &mut self.to,
            ReceiverText::Shares => &mut self.shares,
            ReceiverText::From => &mut self.from,
            ReceiverText::Until => &mut self.until,
            ReceiverText::Opens => &mut self.opens,
        };

        *field = text;
        self.was_entered = false;
    }

    pub fn field(&self, slot: ReceiverText) -> ReceiverField {
        let plain = |label, example: &str, help| ReceiverField {
            label,
            example: example.to_owned(),
            is_secret: false,
            help,
        };

        match slot {
            ReceiverText::Name => plain("Name", self.example_of_a_name(), None),
            ReceiverText::Address => self.address_field(),
            ReceiverText::Token => self.token_field(),
            ReceiverText::To if self.service == NoticeService::Telegram => plain(
                "Chat number",
                "123456789",
                Some("Write to the bot first, or it may not send to you."),
            ),
            ReceiverText::To => plain(
                "Room",
                "!room:example.com",
                Some("A room without encryption."),
            ),
            ReceiverText::Shares => plain("At which shares, in percent", "50, 90", None),
            ReceiverText::From => plain("From", "22:00", None),
            ReceiverText::Until => plain("Until", "07:00", None),
            ReceiverText::Opens => ReceiverField {
                label: "A press opens",
                example: self.opens_unless_chosen.as_ref().map_or_else(
                    || "Left empty, your printer's page".to_owned(),
                    |opens| format!("Left empty, {opens}"),
                ),
                is_secret: false,
                help: None,
            },
        }
    }

    pub fn problem(&self, slot: ReceiverText) -> Option<String> {
        if !self.was_entered {
            return None;
        }

        match slot {
            ReceiverText::Name => self.name_problem(),
            ReceiverText::Address => self.address_problem(),
            ReceiverText::Token => self.token_problem(),
            ReceiverText::To => self.to_problem(),
            ReceiverText::Shares => self
                .tells_shares()
                .then(|| self.read_shares().err())
                .flatten(),
            ReceiverText::From => self.time_problem(&self.from),
            ReceiverText::Until => self.time_problem(&self.until).or_else(|| {
                (self.is_quiet && read_time(&self.from) == read_time(&self.until))
                    .then(|| "It ends at another time than it begins".to_owned())
            }),

            ReceiverText::Opens => {
                let opens = self.opens.trim();
                let is_fit = opens.is_empty() || has_a_scheme(opens);

                (!is_fit).then(|| "It begins with http:// or https://".to_owned())
            }
        }
    }

    pub fn enter(&mut self, _session: &Session) -> Option<Action> {
        self.was_entered = true;

        if self.has_a_problem() {
            return None;
        }

        let deed = match &self.kept {
            Some(kept) => ReceiverDeed::Change(Box::new(self.changes(kept))),
            None => ReceiverDeed::Add(Box::new(self.addition())),
        };

        Some(deed.into())
    }

    pub fn shown_texts(&self) -> Vec<ReceiverText> {
        let shares = self.tells_shares().then_some(ReceiverText::Shares);
        let quiet = self
            .is_quiet
            .then_some([ReceiverText::From, ReceiverText::Until]);

        std::iter::once(ReceiverText::Name)
            .chain(self.service_texts())
            .chain(shares)
            .chain(quiet.into_iter().flatten())
            .chain([ReceiverText::Opens])
            .collect()
    }

    fn has_a_problem(&self) -> bool {
        self.shown_texts()
            .into_iter()
            .any(|slot| self.problem(slot).is_some())
    }

    fn addition(&self) -> AddReceiver {
        let quiet = self.quiet();

        AddReceiver {
            service: self.service,
            name: filled(&self.name),
            events: Some(self.events.clone()),
            shares: self.shares_told(),
            quiet: Some(quiet).filter(|quiet| quiet.enabled),
            picture: Some(self.picture),
            opens: filled(&self.opens),
            address: self.secret_of(ReceiverText::Address),
            token: self.secret_of(ReceiverText::Token),
            to: self.to_of_the_service(),
            enabled: None,
        }
    }

    fn changes(&self, kept: &NoticeReceiver) -> ChangeReceiver {
        let opens = self.opens.trim();
        let name = self.name.trim();

        ChangeReceiver {
            id: kept.id.clone(),
            name: (name != kept.name).then(|| name.to_owned()),
            events: (self.events != kept.events).then(|| self.events.clone()),
            shares: self.shares_told().filter(|shares| *shares != kept.shares),
            quiet: Some(self.quiet()).filter(|quiet| *quiet != kept.quiet),
            picture: (self.picture != kept.picture).then_some(self.picture),
            opens: (opens != kept.opens.as_deref().unwrap_or_default()).then(|| opens.to_owned()),
            address: self.secret_of(ReceiverText::Address),
            token: self.secret_of(ReceiverText::Token),
            to: self
                .to_of_the_service()
                .filter(|to| Some(to) != kept.to.as_ref()),
            enabled: None,
        }
    }

    fn secret_of(&self, slot: ReceiverText) -> Option<Secret> {
        self.service_texts()
            .contains(&slot)
            .then(|| filled(self.text(slot)))
            .flatten()
            .map(Secret::new)
    }

    fn to_of_the_service(&self) -> Option<String> {
        self.service_texts()
            .contains(&ReceiverText::To)
            .then(|| filled(&self.to))
            .flatten()
    }

    fn shares_told(&self) -> Option<Vec<u8>> {
        self.tells_shares()
            .then(|| self.read_shares().ok())
            .flatten()
    }

    fn quiet(&self) -> QuietTime {
        let kept = self.kept.as_ref().map_or_default(|kept| kept.quiet);

        QuietTime {
            enabled: self.is_quiet,
            from: read_time(&self.from).unwrap_or(kept.from),
            until: read_time(&self.until).unwrap_or(kept.until),
        }
    }

    fn time_problem(&self, text: &str) -> Option<String> {
        (self.is_quiet && read_time(text).is_none()).then(|| "A time, like 22:00".to_owned())
    }

    fn read_shares(&self) -> Result<Vec<u8>, String> {
        let mut shares = Vec::new();

        for word in self
            .shares
            .split([',', ' ', ';'])
            .map(|word| word.trim_end_matches('%'))
            .filter(|word| !word.is_empty())
        {
            let share = word
                .parse::<u8>()
                .ok()
                .filter(|share| (1..=99).contains(share))
                .ok_or_else(|| format!("{word} is not between 1 and 99"))?;

            shares.push(share);
        }

        shares.sort_unstable();
        shares.dedup();

        match shares.len() {
            0 => Err("Give at least one, like 50".to_owned()),
            count if count > MOST_SHARES => Err(format!("At most {MOST_SHARES}")),
            _ => Ok(shares),
        }
    }

    fn example_of_a_name(&self) -> &'static str {
        service_name(self.service)
    }

    fn address_field(&self) -> ReceiverField {
        let (label, example, help) = match self.service {
            NoticeService::Ntfy => (
                "Server",
                "Left empty, https://ntfy.sh",
                self.kept
                    .as_ref()
                    .map(|_| "Another server makes a new topic, which is shown once."),
            ),
            NoticeService::Matrix => ("Server", "https://matrix.example.com", None),
            NoticeService::Discord => (
                "Webhook address",
                "https://discord.com/api/webhooks/…",
                Some("From the channel's settings, Integrations."),
            ),

            NoticeService::Webhook | NoticeService::AppriseJson | NoticeService::Telegram => {
                ("Address", "https://example.com/hook", None)
            }
        };
        let example = self.kept.as_ref().map_or_else(
            || example.to_owned(),
            |_| "Kept. Type to give another".to_owned(),
        );

        ReceiverField {
            label,
            example,
            is_secret: false,
            help,
        }
    }

    fn token_field(&self) -> ReceiverField {
        let has_one = self.kept.as_ref().is_some_and(|kept| kept.has_token);
        let takes_it_along = matches!(self.service, NoticeService::Telegram);

        let (label, example, help) = match self.service {
            NoticeService::Telegram => ("Bot token", "123456:ABC…", Some("From @BotFather.")),
            NoticeService::Matrix => ("Access token", "Of the account that sends", None),
            _ => ("Token", "Only if it wants one", None),
        };

        ReceiverField {
            label,
            example: if has_one {
                "Kept. Type to give another".to_owned()
            } else {
                example.to_owned()
            },
            is_secret: true,
            help: if has_one && !takes_it_along {
                Some("The kept one is not taken to another address.")
            } else {
                help
            },
        }
    }

    fn name_problem(&self) -> Option<String> {
        let name = self.name.trim();

        if name.is_empty() {
            return self.kept.is_some().then(|| "It needs a name".to_owned());
        }

        if name.chars().count() > LONGEST_NAME {
            Some(format!("At most {LONGEST_NAME} letters"))
        } else if name.contains(char::is_control) {
            Some("It cannot be a name".to_owned())
        } else {
            self.taken
                .iter()
                .any(|taken| taken == name)
                .then(|| format!("There is one called {name} already"))
        }
    }

    fn address_problem(&self) -> Option<String> {
        let address = self.address.trim();

        if address.is_empty() {
            let is_wanted = self.kept.is_none() && self.service != NoticeService::Ntfy;

            return is_wanted.then(|| "It needs an address".to_owned());
        }

        if self.service == NoticeService::Discord {
            return (!DISCORD_WEBHOOKS
                .iter()
                .any(|start| address.starts_with(start)))
            .then(|| {
                "A webhook of Discord begins with https://discord.com/api/webhooks/".to_owned()
            });
        }

        let (scheme, rest) = address.split_once("://").unwrap_or(("https", address));
        let (authority, path) = rest.split_once('/').unwrap_or((rest, ""));

        let is_a_server = matches!(self.service, NoticeService::Ntfy | NoticeService::Matrix);

        let problem = if !matches!(scheme, "http" | "https") {
            "It begins with http:// or https://"
        } else if address.contains(char::is_whitespace) || authority.is_empty() {
            "That is not an address, which looks like https://ntfy.example.com"
        } else if authority.contains('@') {
            "A user and a password have no place in it, use a token"
        } else if is_a_server && !path.is_empty() {
            "Only the server, without anything after its name"
        } else {
            return None;
        };

        Some(problem.to_owned())
    }

    fn token_problem(&self) -> Option<String> {
        let token = self.token.trim();

        if token.is_empty() {
            let is_wanted = self.kept.is_none()
                && matches!(
                    self.service,
                    NoticeService::Telegram | NoticeService::Matrix
                );

            return is_wanted.then(|| "It needs a token".to_owned());
        }

        let is_fit = if self.service == NoticeService::Telegram {
            is_a_bot_token(token)
        } else {
            token.bytes().all(|byte| byte.is_ascii_graphic())
        };

        (!is_fit).then(|| "That is not a token of the kind it gives out".to_owned())
    }

    fn to_problem(&self) -> Option<String> {
        let to = self.to.trim();

        let problem = match self.service {
            NoticeService::Telegram if !is_a_chat(to) => {
                "A number such as -1001234567890, or a name such as @printers"
            }

            NoticeService::Matrix if !is_a_room(to) => {
                "The room's id, which begins with an exclamation mark"
            }

            _ => return None,
        };

        Some(problem.to_owned())
    }
}

impl Debug for ReceiverForm {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReceiverForm")
            .field("service", &self.service)
            .field("name", &self.name)
            .finish_non_exhaustive()
    }
}

fn read_time(text: &str) -> Option<TimeOfDay> {
    TimeOfDay::try_from(text.to_owned()).ok()
}

fn filled(text: &str) -> Option<String> {
    let text = text.trim();

    (!text.is_empty()).then(|| text.to_owned())
}

fn has_a_scheme(address: &str) -> bool {
    ["http://", "https://"]
        .iter()
        .any(|scheme| address.starts_with(scheme))
}

fn is_a_bot_token(token: &str) -> bool {
    token.split_once(':').is_some_and(|(bot, key)| {
        !bot.is_empty()
            && bot.bytes().all(|byte| byte.is_ascii_digit())
            && !key.is_empty()
            && key
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
    })
}

fn is_a_chat(chat: &str) -> bool {
    match chat.strip_prefix('@') {
        Some(name) => {
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        }

        None => chat.parse::<i64>().is_ok(),
    }
}

fn is_a_room(room: &str) -> bool {
    room.len() > 1
        && room.starts_with('!')
        && !room.contains(|character: char| character.is_control() || character == ' ')
}

fn names_but(session: &Session, id: Option<&str>) -> Vec<String> {
    session
        .receivers()
        .listed()
        .iter()
        .filter(|receiver| Some(receiver.id.as_str()) != id)
        .map(|receiver| receiver.name.clone())
        .collect()
}
