use percent_encoding::percent_decode_str;
use serde_json::Value;
use tiller_protocol::{
    Secret,
    calls::notices::{NoticeEvent, NoticeService},
};
use tiller_store::StoreError;

use super::{conf::Options, secrets::Secrets};
use crate::notices::{Receiver, Service, Wanted};

const HOSTED_NTFY: &str = "ntfy.sh";
const BOTH_WAYS: &str = "one address is taken, without a login and without `?`";
const JSON_WITHOUT_OPTIONS: &str =
    "an address that posts JSON is taken without `?` and what follows it";
const WORDS_OF_OURS: &str = "tillerd words its notices itself";

type NotTaken = Vec<(String, String)>;

pub struct Notifier {
    pub id: String,
    pub name: String,
    pub record: Value,
}

impl TryFrom<Receiver> for Notifier {
    type Error = StoreError;

    fn try_from(receiver: Receiver) -> Result<Self, Self::Error> {
        Ok(Self {
            record: serde_json::to_value(&receiver)?,
            id: receiver.id,
            name: receiver.name,
        })
    }
}

pub fn read(
    name: &str,
    before_it: usize,
    options: &Options,
    secrets: &Secrets,
) -> Result<(Notifier, NotTaken), String> {
    let url = options.get("url").ok_or("it names no url")?;
    let url = secrets.put_into(url.trim()).map_err(|no| no.why())?;
    let service = service_of(&url)?;

    let place = u32::try_from(before_it).unwrap_or(u32::MAX).into();
    let mut not_taken = NotTaken::new();

    let events = events_of(
        options.get("events").map_or("", String::as_str),
        &mut not_taken,
    );

    for option in options.keys() {
        let why = match option.as_str() {
            "url" | "events" => continue,

            "attach" => {
                "a receiver of tillerd's sends a picture when its `picture` is `camera` (docs/notices.md)"
            }

            "body" | "title" | "body_format" => WORDS_OF_OURS,
            _ => "tillerd has no such option",
        };

        not_taken.push((option.clone(), why.to_owned()));
    }

    let notifier = Receiver::brought(name, place, service, &events)
        .map_err(|error| error.to_string())
        .and_then(|receiver| Notifier::try_from(receiver).map_err(|error| error.to_string()))?;

    Ok((notifier, not_taken))
}

fn events_of(written: &str, not_taken: &mut NotTaken) -> Vec<NoticeEvent> {
    let mut events = Vec::new();

    for event in written.split([',', '\n']).map(str::trim) {
        match event {
            "*" => events.extend([
                NoticeEvent::Finished,
                NoticeEvent::Failed,
                NoticeEvent::Cancelled,
                NoticeEvent::Paused,
            ]),
            "complete" => events.push(NoticeEvent::Finished),
            "error" => events.push(NoticeEvent::Failed),
            "cancelled" => events.push(NoticeEvent::Cancelled),
            "paused" => events.push(NoticeEvent::Paused),
            "" | "gcode" | "remote_action" => {}
            other => not_taken.push((
                "events".to_owned(),
                format!("tillerd sends no notice of \"{other}\""),
            )),
        }
    }

    events
}

fn service_of(url: &str) -> Result<Service, String> {
    let (scheme, rest) = url.split_once("://").ok_or("its url names no service")?;
    let scheme = scheme.to_lowercase();

    if matches!(scheme.as_str(), "json" | "jsons") {
        return json(scheme == "jsons", rest);
    }

    let rest = rest.trim_end_matches('/');

    if rest.contains(['?', '#']) && scheme != "matrix" && scheme != "matrixs" {
        return Err(BOTH_WAYS.to_owned());
    }

    let parts = rest.split('/').collect::<Vec<_>>();

    let read = match scheme.as_str() {
        "ntfy" | "ntfys" => ntfy(scheme == "ntfys", &parts)?,
        "discord" => match parts[..] {
            [id, token] => made(
                NoticeService::Discord,
                Wanted {
                    address: Some(Secret::new(format!(
                        "https://discord.com/api/webhooks/{}/{token}",
                        id.rsplit('@').next().unwrap_or(id)
                    ))),
                    ..Wanted::default()
                },
            )?,
            _ => return Err(BOTH_WAYS.to_owned()),
        },
        "tgram" => match parts[..] {
            [token, chat] => made(
                NoticeService::Telegram,
                Wanted {
                    token: Some(Secret::new(token.strip_prefix("bot").unwrap_or(token))),
                    to: Some(chat.to_owned()),
                    address: None,
                },
            )?,
            _ => return Err("tillerd writes to one chat for each receiver".to_owned()),
        },
        "matrix" | "matrixs" => matrix(scheme == "matrixs", &parts)?,
        "https" if rest.starts_with("discord.com/") || rest.starts_with("discordapp.com/") => made(
            NoticeService::Discord,
            Wanted {
                address: Some(Secret::new(url)),
                ..Wanted::default()
            },
        )?,
        "https" if parts.first() == Some(&HOSTED_NTFY) => ntfy(true, &parts)?,

        "form" | "forms" | "xml" | "xmls" => {
            return Err(
                "a webhook of tillerd's is told in other fields: add it anew (docs/notices.md)"
                    .to_owned(),
            );
        }

        other => return Err(format!("notices over {other} are not built into tillerd")),
    };

    Ok(read)
}

fn made(kind: NoticeService, wanted: Wanted) -> Result<Service, String> {
    Service::make(kind, wanted).map_err(|error| error.to_string())
}

fn ntfy(is_encrypted: bool, parts: &[&str]) -> Result<Service, String> {
    let (server, topic) = match *parts {
        [topic] => (HOSTED_NTFY, topic),
        [server, topic] => (server, topic),
        _ => return Err("tillerd writes to one topic for each receiver".to_owned()),
    };
    let (token, server) = match server.rsplit_once('@') {
        Some((login, _)) if login.contains(':') => {
            return Err("tillerd signs in to ntfy with a token, not with a password".to_owned());
        }

        Some((token, server)) => (Some(Secret::new(token)), server),
        None => (None, server),
    };
    let scheme = if is_encrypted || server == HOSTED_NTFY {
        "https"
    } else {
        "http"
    };

    Service::ntfy_at(&format!("{scheme}://{server}"), topic, token)
        .map_err(|error| error.to_string())
}

fn json(is_encrypted: bool, rest: &str) -> Result<Service, String> {
    if rest.contains(['?', '#']) {
        return Err(JSON_WITHOUT_OPTIONS.to_owned());
    }

    let (authority, path) = match rest.split_once('/') {
        Some((authority, path)) => (authority, format!("/{path}")),
        None => (rest, String::new()),
    };
    let (login, server) = match authority.rsplit_once('@') {
        Some((login, server)) => (Some(login_in(login)?), server),
        None => (None, authority),
    };
    let scheme = if is_encrypted { "https" } else { "http" };

    Service::apprise_json_at(&format!("{scheme}://{server}{path}"), login)
        .map_err(|error| error.to_string())
}

fn login_in(written: &str) -> Result<(Secret, Secret), String> {
    let (user, password) = written
        .split_once(':')
        .ok_or("a user is taken only together with a password")?;
    let read = |part: &str| {
        percent_decode_str(part)
            .decode_utf8()
            .map(Secret::new)
            .map_err(|_| "its login cannot be read".to_owned())
    };

    Ok((read(user)?, read(password)?))
}

fn matrix(is_encrypted: bool, parts: &[&str]) -> Result<Service, String> {
    let [server, room] = *parts else {
        return Err("tillerd writes to one room for each receiver".to_owned());
    };
    let (token, server) = server
        .rsplit_once('@')
        .filter(|(token, _)| !token.contains(':'))
        .ok_or("tillerd signs in to Matrix with a token, not with a password")?;
    let scheme = if is_encrypted { "https" } else { "http" };

    made(
        NoticeService::Matrix,
        Wanted {
            address: Some(Secret::new(format!("{scheme}://{server}"))),
            token: Some(Secret::new(token)),
            to: Some(room.to_owned()),
        },
    )
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use serde_json::json;

    use super::*;
    use crate::import::conf::Conf;

    fn read_url(url: &str) -> Result<Value, String> {
        let folder = tempfile::tempdir().unwrap();
        let (secrets, _) = Secrets::of(&Conf::default(), Path::new(folder.path())).unwrap();
        let options = Options::from([
            ("url".to_owned(), url.to_owned()),
            ("events".to_owned(), "complete, error, started".to_owned()),
        ]);

        read("phone", 0, &options, &secrets).map(|(notifier, not_taken)| {
            assert_eq!(not_taken.len(), 1);
            assert_eq!(notifier.record["events"], json!(["finished", "failed"]));

            notifier.record["service"].clone()
        })
    }

    #[test]
    fn an_address_of_apprise_becomes_a_service_of_ours() {
        for (url, wanted) in [
            (
                "ntfy://my-topic",
                json!({"kind": "ntfy", "server": "https://ntfy.sh/", "topic": "my-topic", "token": null}),
            ),
            (
                "ntfy://tk_abc@ntfy.lan:8080/printer",
                json!({"kind": "ntfy", "server": "http://ntfy.lan:8080/", "topic": "printer", "token": "tk_abc"}),
            ),
            (
                "tgram://123:abc/-42/",
                json!({"kind": "telegram", "token": "123:abc", "chat": "-42"}),
            ),
            (
                "discord://bot@12/ab-c",
                json!({"kind": "discord", "address": "https://discord.com/api/webhooks/12/ab-c"}),
            ),
            (
                "matrixs://secret@matrix.example.com/!room:example.com",
                json!({"kind": "matrix", "server": "https://matrix.example.com/", "token": "secret", "room": "!room:example.com"}),
            ),
            (
                "json://192.168.1.9:8123/api/hook/",
                json!({"kind": "apprise_json", "address": "http://192.168.1.9:8123/api/hook/", "credential": null}),
            ),
            (
                "jsons://ada:hunter%402@home.example",
                json!({
                    "kind": "apprise_json",
                    "address": "https://home.example/",
                    "credential": {"login": {"user": "ada", "password": "hunter@2"}}
                }),
            ),
        ] {
            assert_eq!(read_url(url), Ok(wanted), "{url}");
        }
    }

    #[test]
    fn what_cannot_be_sent_the_same_way_is_told_and_no_secret_with_it() {
        for url in [
            "json://hunter2@home.lan/hook",
            "json://home.lan/hook?+Authorization=hunter2",
            "json://ada:hunter2@1.1.1.1/hook",
            "xml://home.lan/hunter2",
            "mailto://ada:hunter2@example.com",
            "ntfy://ada:hunter2@ntfy.lan/topic",
            "ntfy://ntfy.lan/one/hunter2",
            "tgram://hunter2/42",
            "matrix://ada:hunter2@home.lan/#room",
            "hunter2",
        ] {
            let why = read_url(url).unwrap_err();

            assert!(!why.contains("hunter2"), "{url}: {why}");
        }
    }
}
