use std::fmt::Write as _;

use serde_json::Value;

const HIDDEN: &str = "⟨hidden by tiller⟩";
const HOME: &str = "~";
const HOMES: [&str; 3] = ["/home/", "/Users/", "/var/home/"];
const SHORTEST_SECRET: usize = 4;
const PLAIN_SCHEMES: [&str; 8] = [
    "http", "https", "ws", "wss", "rtsp", "rtsps", "mqtt", "file",
];
const SIGNS_OF_A_WEBHOOK: [&str; 2] = ["webhook", "hooks."];
const NAMES_OF_SECRETS: [&str; 9] = [
    "password",
    "passwd",
    "secret",
    "token",
    "api_key",
    "apikey",
    "api-key",
    "access_key",
    "private_key",
];

pub fn shown(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());

    for letter in text.chars() {
        if is_unseen(letter) {
            let _a_string_takes_everything = write!(shown, "⟨U+{:04X}⟩", u32::from(letter));
        } else {
            shown.push(letter);
        }
    }

    shown
}

pub fn is_unseen(letter: char) -> bool {
    match letter {
        '\n' | '\t' => false,

        '\u{ad}'
        | '\u{34f}'
        | '\u{61c}'
        | '\u{115f}'..='\u{1160}'
        | '\u{17b4}'..='\u{17b5}'
        | '\u{180b}'..='\u{180f}'
        | '\u{200b}'..='\u{200f}'
        | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}'
        | '\u{2800}'
        | '\u{3164}'
        | '\u{fe00}'..='\u{fe0f}'
        | '\u{feff}'
        | '\u{ffa0}'
        | '\u{fff0}'..='\u{fffb}'
        | '\u{e0000}'..='\u{e0fff}' => true,

        _ => letter.is_control(),
    }
}

pub fn bounded(text: &str, most: usize) -> String {
    let mut letters = text.chars();

    let kept: String = letters.by_ref().take(most).collect();
    let left = letters.count();

    if left == 0 {
        kept
    } else {
        format!("{kept}… ({left} more characters)")
    }
}

pub fn cleaned(data: Value, secrets: &[String]) -> Value {
    match data {
        Value::String(text) => Value::String(clean_text(&text, secrets)),

        Value::Array(items) => items
            .into_iter()
            .map(|item| cleaned(item, secrets))
            .collect(),

        Value::Object(fields) => fields
            .into_iter()
            .map(|(name, value)| (clean_text(&name, secrets), cleaned(value, secrets)))
            .collect(),

        plain => plain,
    }
}

pub fn clean_text(text: &str, secrets: &[String]) -> String {
    let mut is_inside_a_secret = false;
    let mut lines = Vec::new();

    for line in text.split('\n') {
        let is_blank = line.trim().is_empty();

        if is_inside_a_secret && !is_blank && line.starts_with([' ', '\t']) {
            lines.push(format!("  {HIDDEN}"));
            continue;
        }

        let (kept, names_one) = without_a_named_secret(line);

        is_inside_a_secret = names_one || (is_inside_a_secret && is_blank);
        lines.push(kept);
    }

    shown(&without_secrets(&lines.join("\n"), secrets))
}

pub fn without_secrets(text: &str, secrets: &[String]) -> String {
    secrets
        .iter()
        .filter(|secret| secret.len() >= SHORTEST_SECRET)
        .fold(text.to_owned(), |text, secret| text.replace(secret, HIDDEN))
}

fn without_a_named_secret(line: &str) -> (String, bool) {
    let line = without_homes(&without_logins(line));
    let lowered = line.to_ascii_lowercase();

    let named_at = NAMES_OF_SECRETS
        .iter()
        .filter_map(|name| lowered.find(name).map(|start| start + name.len()))
        .min();
    let value_at = named_at.and_then(|end| {
        let after = &line[end..];

        after
            .find([':', '='])
            .filter(|gap| {
                after[..*gap]
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || "_-\"' ".contains(letter))
            })
            .map(|gap| end + gap + 1)
    });

    match value_at {
        Some(start) if !line[start..].trim().is_empty() => {
            (format!("{} {HIDDEN}", &line[..start]), true)
        }

        Some(_) => (line, true),
        None => (line, false),
    }
}

fn without_logins(line: &str) -> String {
    let mut kept = String::with_capacity(line.len());
    let mut rest = line;

    while let Some(start) = rest.find("://") {
        let (before, after) = rest.split_at(start + 3);
        let end = after
            .find(|letter: char| letter.is_whitespace() || "/\"'?#".contains(letter))
            .unwrap_or(after.len());

        kept.push_str(before);

        if is_a_secret_itself(before, after) {
            let end = after
                .find(|letter: char| letter.is_whitespace() || "\"'".contains(letter))
                .unwrap_or(after.len());

            kept.push_str(HIDDEN);
            rest = &after[end..];
            continue;
        }

        rest = match after[..end].rfind('@') {
            Some(at) => {
                kept.push_str(HIDDEN);
                &after[at..]
            }

            None => after,
        };
    }

    kept.push_str(rest);
    kept
}

fn is_a_secret_itself(before: &str, after: &str) -> bool {
    let scheme = before
        .trim_end_matches("://")
        .rsplit(|letter: char| !(letter.is_ascii_alphanumeric() || "+-.".contains(letter)))
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let address = after
        .split(|letter: char| letter.is_whitespace() || "\"'".contains(letter))
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();

    !PLAIN_SCHEMES.contains(&scheme.as_str())
        || SIGNS_OF_A_WEBHOOK.iter().any(|sign| address.contains(sign))
}

fn without_homes(line: &str) -> String {
    HOMES.iter().fold(line.to_owned(), |line, home| {
        let mut kept = String::with_capacity(line.len());
        let mut rest = line.as_str();

        while let Some(start) = rest.find(home) {
            let after = &rest[start + home.len()..];
            let end = after
                .find(|letter: char| letter.is_whitespace() || "/\"':,;".contains(letter))
                .unwrap_or(after.len());

            kept.push_str(&rest[..start]);
            kept.push_str(HOME);
            rest = &after[end..];
        }

        kept.push_str(rest);
        kept
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn clean(text: &str) -> String {
        cleaned(json!(text), &["k3y-of-the-desk".to_owned()])
            .as_str()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn what_cannot_be_seen_is_shown_as_such() {
        assert_eq!(
            shown("a\u{200b}b\u{202e}c\u{1b}[2J"),
            "a⟨U+200B⟩b⟨U+202E⟩c⟨U+001B⟩[2J"
        );
        assert_eq!(shown("\u{e0041}"), "⟨U+E0041⟩");
        assert_eq!(shown("Zürich\tG28 ; 层\n"), "Zürich\tG28 ; 层\n");
    }

    #[test]
    fn secrets_never_leave() {
        let hidden = [
            ("password: hunter2", "password: ⟨hidden by tiller⟩"),
            (
                "  mqtt_password = hunter2",
                "  mqtt_password = ⟨hidden by tiller⟩",
            ),
            (r#"{"api_key": "abc"}"#, r#"{"api_key": ⟨hidden by tiller⟩"#),
            (
                "stream: http://anna:hunter2@cam.local/live",
                "stream: http://⟨hidden by tiller⟩@cam.local/live",
            ),
            (
                "url: tgram://123:abc/456 # me",
                "url: tgram://⟨hidden by tiller⟩ # me",
            ),
            (
                r#"url = "https://discord.com/api/webhooks/1/abc""#,
                r#"url = "https://⟨hidden by tiller⟩""#,
            ),
            ("X k3y-of-the-desk Y", "X ⟨hidden by tiller⟩ Y"),
            (
                "api_key:\n  one\n\n  two\nport: 80",
                "api_key:\n  ⟨hidden by tiller⟩\n\n  ⟨hidden by tiller⟩\nport: 80",
            ),
            ("/home/anna/printer_data/x", "~/printer_data/x"),
        ];

        for (written, left) in hidden {
            assert_eq!(clean(written), left);
        }
    }

    #[test]
    fn what_is_no_secret_stays_as_it_is() {
        for text in [
            "G1 X10 Y10 ; no secret here",
            "https://example.org/a@b",
            "[gcode_macro TOKEN]",
            "password:",
        ] {
            assert_eq!(clean(text), text);
        }
    }

    #[test]
    fn a_long_text_is_cut_and_says_so() {
        assert_eq!(bounded("abcdef", 6), "abcdef");
        assert_eq!(bounded("äöüß", 2), "äö… (2 more characters)");
    }
}
