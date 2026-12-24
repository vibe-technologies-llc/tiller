use std::collections::BTreeMap;

use tiller_config::{StreamerPath, StreamerSection};
use tiller_protocol::Secret;

use super::{
    address::with_hls_token,
    streamers::{AtStreamer, named_path},
};
use crate::access::CameraSeen;

pub const LARGEST: usize = 256 * 1024;
const MOST_REFERENCES: usize = 256;
const LONGEST_ADDRESS: usize = 4096;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Resource {
    Playlist,
    Media,
    Key,
}

impl Resource {
    pub fn name(self) -> &'static str {
        match self {
            Self::Playlist => "playlist",
            Self::Media => "media",
            Self::Key => "key",
        }
    }

    pub fn of(token: &Secret) -> Option<Self> {
        let (_, kind) = token.reveal().rsplit_once('.')?;

        [Self::Playlist, Self::Media, Self::Key]
            .into_iter()
            .find(|resource| resource.name() == kind)
    }
}

pub fn with_reload(mut target: AtStreamer, behind: &str, resource: Resource) -> Option<AtStreamer> {
    if behind.is_empty() {
        return Some(target);
    }

    if resource != Resource::Playlist {
        return None;
    }

    for directive in behind.split('&') {
        let (name, value) = directive.split_once('=')?;

        let valid = match name {
            "_HLS_msn" | "_HLS_part" => {
                !value.is_empty() && value.len() <= 20 && value.bytes().all(|b| b.is_ascii_digit())
            }

            "_HLS_skip" => matches!(value, "YES" | "v2"),
            _ => false,
        };

        if !valid {
            return None;
        }
    }

    let query = &mut target.path_and_query;

    query.push(if query.contains('?') { '&' } else { '?' });
    query.push_str(behind);
    Some(target)
}

pub fn safe_path(path: &str) -> bool {
    path.len() <= LONGEST_ADDRESS
        && path.strip_prefix('/').is_some_and(|path| {
            path.split('/').all(|name| {
                !matches!(name, "" | "." | "..")
                    && name
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-_.~".contains(&b))
            })
        })
}

pub fn rewritten(
    text: &str,
    base: &str,
    paths: &BTreeMap<StreamerPath, StreamerSection>,
    sign: impl Fn(CameraSeen<'_>) -> Secret,
) -> Option<String> {
    if text.lines().next()? != "#EXTM3U" || text.contains("{$") || !safe_path(base) {
        return None;
    }

    let (folder, _) = base.rsplit_once('/')?;
    let folder = format!("{folder}/");
    let named = named_path(paths, base)?;
    let mut left = MOST_REFERENCES;
    let mut output = String::with_capacity(text.len());
    let mut next = Resource::Media;

    let mut signed = |reference: &str, resource| {
        left = left.checked_sub(1)?;

        let (path, query) = reference.split_once('?').unwrap_or((reference, ""));
        let path = path.strip_prefix("./").unwrap_or(path);
        let path = if path.starts_with('/') {
            path.to_owned()
        } else {
            format!("{folder}{path}")
        };

        if !path.starts_with(&folder)
            || !safe_path(&path)
            || named_path(paths, &path)? != named
            || reference.len() > LONGEST_ADDRESS
            || !safe_query(query)
        {
            return None;
        }

        let target = AtStreamer::of(paths, &path, Some(query))?;
        let token = sign(CameraSeen::Hls(resource, &path, &target));
        let address = if query.is_empty() {
            path
        } else {
            format!("{path}?{query}")
        };

        Some(with_hls_token(&address, &token))
    };

    for line in text.split_inclusive('\n') {
        let body = line.strip_suffix('\n').unwrap_or(line);
        let body = body.strip_suffix('\r').unwrap_or(body);

        if body.chars().any(char::is_control) {
            return None;
        }

        if body.starts_with('#') {
            let (tag, attributes) = body.split_once(':').unwrap_or((body, ""));
            let kind = match tag {
                "#EXT-X-STREAM-INF" => {
                    next = Resource::Playlist;
                    None
                }

                "#EXT-X-MEDIA" | "#EXT-X-I-FRAME-STREAM-INF" | "#EXT-X-RENDITION-REPORT" => {
                    Some(Resource::Playlist)
                }

                "#EXT-X-KEY" | "#EXT-X-SESSION-KEY" => Some(Resource::Key),
                "#EXT-X-MAP" | "#EXT-X-PART" | "#EXT-X-PRELOAD-HINT" => Some(Resource::Media),
                "#EXT-X-DEFINE" | "#EXT-X-CONTENT-STEERING" => return None,
                _ => None,
            };

            if let Some(kind) = kind
                && let Attribute::Uri(before, reference, after) = uri_in(attributes)?
            {
                output.push_str(tag);
                output.push(':');
                output.push_str(before);
                output.push_str(&signed(reference, kind)?);
                output.push_str(after);
            } else {
                output.push_str(body);
            }
        } else if !body.is_empty() {
            output.push_str(&signed(body, next)?);
            next = Resource::Media;
        }

        output.push_str(&line[body.len()..]);

        if output.len() > 2 * LARGEST {
            return None;
        }
    }

    Some(output)
}

pub fn safe_query(query: &str) -> bool {
    query
        .bytes()
        .all(|byte| byte.is_ascii_graphic() && !b"#\"\\'<>".contains(&byte))
        && !form_urlencoded::parse(query.as_bytes()).any(|(name, _)| {
            matches!(
                name.to_ascii_lowercase().as_str(),
                "action"
                    | "command"
                    | "cmd"
                    | "token"
                    | "access_token"
                    | "camera_token"
                    | "hls_token"
            )
        })
}

enum Attribute<'a> {
    Uri(&'a str, &'a str, &'a str),
    WithoutUri,
}

fn uri_in(attributes: &str) -> Option<Attribute<'_>> {
    let mut rest = attributes;
    let mut found = Attribute::WithoutUri;

    while !rest.is_empty() {
        let (name, value) = rest.split_once('=')?;

        if let Some(quoted) = value.strip_prefix('"') {
            let (text, after) = quoted.split_once('"')?;

            if name.trim() == "URI" {
                if matches!(found, Attribute::Uri(..)) {
                    return None;
                }

                let start = attributes.len() - quoted.len();

                found = Attribute::Uri(
                    &attributes[..start],
                    text,
                    &attributes[start + text.len()..],
                );
            }

            rest = if after.is_empty() {
                ""
            } else {
                after.strip_prefix(',')?
            };
        } else {
            if name.trim() == "URI" {
                return None;
            }

            rest = value.split_once(',').map_or("", |(_, after)| after);
        }
    }

    Some(found)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn rewrite(body: &str) -> Option<String> {
        let paths = serde_json::from_value(json!({
            "/webcam": {"port": 8080, "path": "/api"},
            "/webcam/bed/nested": {"port": 8081},
            "/webcam/bed/other": {"port": 8080}
        }))
        .unwrap();

        rewritten(body, "/webcam/bed/main.m3u8", &paths, |seen| {
            let CameraSeen::Hls(kind, path, target) = seen else {
                panic!()
            };

            assert!(path.starts_with("/webcam/bed/"));
            assert!(target.path_and_query.starts_with("/api/bed/"));
            assert_eq!(target.port.get(), 8080);

            Secret::new(kind.name())
        })
    }

    #[test]
    fn each_uri_gets_the_right_kind_of_token_and_other_attributes_stay_as_written() {
        for (tag, kind) in [
            ("MEDIA", "playlist"),
            ("I-FRAME-STREAM-INF", "playlist"),
            ("RENDITION-REPORT", "playlist"),
            ("MAP", "media"),
            ("PART", "media"),
            ("PRELOAD-HINT", "media"),
            ("KEY", "key"),
            ("SESSION-KEY", "key"),
        ] {
            let before = format!("#EXTM3U\r\n#EXT-X-{tag}:NAME=\"a,b\",URI=\"");
            let after = "\",LAST-MSN=42\r\n#EXT-X-KEY:METHOD=NONE";
            let body = format!("{before}sub/file?id=21{after}");
            let expected = format!("{before}/webcam/bed/sub/file?id=21&hls_token={kind}{after}");

            assert_eq!(rewrite(&body), Some(expected), "{tag}");
        }
    }

    #[test]
    fn only_a_file_below_this_playlist_at_the_same_named_path_gets_a_token() {
        for reference in [
            "https://camera.example/segment.ts",
            "//camera.example/segment.ts",
            "/webcam/door/segment.ts",
            "/webcam/bedroom/segment.ts",
            "other/file",
            "nested/file",
            "../segment.ts",
            "x/../segment.ts",
            "%2e%2e/segment.ts",
            "%252e%252e/segment.ts",
            "x%2f..%2fsegment.ts",
            "x\\..\\segment.ts",
            "x%5c..%5csegment.ts",
            "x\t.ts",
            "x\r.ts",
            "x?action=command",
            "x?%61ction=command",
            "x?camera_token=a",
            "x?hls_token=a",
            "x?token=bogus",
            "{$address}",
        ] {
            assert!(
                rewrite(&format!("#EXTM3U\n{reference}")).is_none(),
                "{reference}"
            );
            assert!(
                rewrite(&format!("#EXTM3U\n#EXT-X-KEY:URI=\"{reference}\"")).is_none(),
                "{reference}"
            );
        }

        assert_eq!(
            rewrite("#EXTM3U\n/webcam/bed/segment.ts\n"),
            Some("#EXTM3U\n/webcam/bed/segment.ts?hls_token=media\n".to_owned())
        );
    }

    #[test]
    fn a_bad_header_an_unfinished_address_or_too_many_pieces_are_refused() {
        for body in [
            "segment.ts",
            "#EXTM3U\n#EXT-X-KEY:URI=\"key",
            "#EXTM3U\n#EXT-X-KEY:URI=\"key\",URI=\"another\"",
            "#EXTM3U\n#EXT-X-DEFINE:QUERYPARAM=\"hls_token\"",
            &format!("#EXTM3U\n{}", "x.ts\n".repeat(MOST_REFERENCES + 1)),
        ] {
            assert!(rewrite(body).is_none());
        }
    }
}
