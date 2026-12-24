use super::Onlooker;

const PLAIN: &str = "http://";
const PROTECTED: &str = "https://";
const LETS_IN: &str = "camera_token=";

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum CameraPlace {
    AtTheServer(String),
    Elsewhere(String),
}

impl CameraPlace {
    pub(super) fn of(written: &str, passed_on: &[String], onlooker: &Onlooker) -> Option<Self> {
        let written = written.trim();

        if written.is_empty() || written.chars().any(char::is_control) {
            return None;
        }

        if is_whole(written) {
            return Some(
                told_by_the_server(written, passed_on, onlooker)
                    .map_or_else(|| Self::Elsewhere(written.to_owned()), Self::AtTheServer),
            );
        }

        if written.contains("://") || written.starts_with("//") {
            return None;
        }

        let path = format!("/{}", written.trim_start_matches('/'));

        Some(if passed_on.iter().any(|name| is_below(&path, name)) {
            Self::AtTheServer(path)
        } else {
            Self::Elsewhere(format!("{PLAIN}{}{path}", onlooker.host))
        })
    }

    pub fn address(&self) -> &str {
        match self {
            Self::AtTheServer(address) | Self::Elsewhere(address) => address,
        }
    }

    pub fn is_at_the_server(&self) -> bool {
        matches!(self, Self::AtTheServer(_))
    }

    pub fn host(&self) -> &str {
        match self {
            Self::AtTheServer(_) => "",

            Self::Elsewhere(address) => address
                .split_once("://")
                .map(|(_, rest)| rest)
                .and_then(|rest| rest.split(['/', '?', '#']).next())
                .unwrap_or_default(),
        }
    }

    pub fn asked_anew(&self, count: u64) -> String {
        let address = self.address();
        let joint = if address.contains('?') { '&' } else { '?' };

        format!("{address}{joint}at={count}")
    }

    pub(super) fn is_kept_from(&self, onlooker: &Onlooker) -> bool {
        onlooker.is_protected
            && matches!(self, Self::Elsewhere(address) if starts_with(address, PLAIN))
    }
}

pub(super) fn needs_the_paths(written: &str) -> bool {
    let written = written.trim();

    !written.is_empty() && (!written.contains("://") || written.contains(LETS_IN))
}

fn told_by_the_server(written: &str, passed_on: &[String], onlooker: &Onlooker) -> Option<String> {
    let (_, rest) = written.split_once("://")?;
    let (host, path) = rest.split_at(rest.find('/')?);
    let (place, query) = path.split_once('?')?;

    let is_told = query.split('&').any(|said| said.starts_with(LETS_IN));
    let is_here = name_in(host).eq_ignore_ascii_case(name_in(&onlooker.host));

    if !is_told || !is_here || !passed_on.iter().any(|name| is_below(path, name)) {
        return None;
    }

    let kept = query
        .split('&')
        .filter(|said| !said.starts_with(LETS_IN))
        .collect::<Vec<_>>();

    Some(if kept.is_empty() {
        place.to_owned()
    } else {
        format!("{place}?{}", kept.join("&"))
    })
}

fn name_in(host: &str) -> &str {
    if let Some(bracketed) = host.strip_prefix('[') {
        return bracketed.split(']').next().unwrap_or_default();
    }

    match host.split_once(':') {
        Some((name, port)) if !port.contains(':') => name,
        _ => host,
    }
}

fn is_whole(written: &str) -> bool {
    starts_with(written, PLAIN) || starts_with(written, PROTECTED)
}

fn starts_with(written: &str, scheme: &str) -> bool {
    written
        .get(..scheme.len())
        .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
}

fn is_below(path: &str, name: &str) -> bool {
    path.strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(['/', '?']))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at_home() -> Onlooker {
        Onlooker {
            host: "printer.local".to_owned(),
            ..Onlooker::default()
        }
    }

    fn place(written: &str) -> Option<CameraPlace> {
        CameraPlace::of(written, &["/webcam".to_owned()], &at_home())
    }

    #[test]
    fn an_address_without_a_host_is_the_servers_only_below_a_path_it_passes_on() {
        assert_eq!(
            place("/webcam/?action=stream"),
            Some(CameraPlace::AtTheServer(
                "/webcam/?action=stream".to_owned()
            ))
        );
        assert_eq!(
            place("webcam2/?action=stream"),
            Some(CameraPlace::Elsewhere(
                "http://printer.local/webcam2/?action=stream".to_owned()
            ))
        );
    }

    #[test]
    fn a_whole_address_the_server_told_with_a_token_is_asked_for_with_our_own_login() {
        for (told, path) in [
            (
                "https://printer.local/webcam/?action=stream&camera_token=k.1.s",
                "/webcam/?action=stream",
            ),
            (
                "http://Printer.local:7125/webcam/?camera_token=k.1.s",
                "/webcam/",
            ),
        ] {
            assert_eq!(
                place(told),
                Some(CameraPlace::AtTheServer(path.to_owned())),
                "{told}"
            );
            assert!(needs_the_paths(told));
        }

        for elsewhere in [
            "http://camera.lan/webcam/?action=stream&camera_token=k.1.s",
            "http://printer.local/webcam2/?action=stream&camera_token=k.1.s",
            "http://printer.local:7125/webcam/?action=stream",
        ] {
            assert_eq!(
                place(elsewhere),
                Some(CameraPlace::Elsewhere(elsewhere.to_owned()))
            );
        }
    }

    #[test]
    fn an_address_of_ipv6_is_known_with_and_without_its_port() {
        for host in ["[fe80::1]:7125", "[fe80::1]"] {
            assert_eq!(name_in(host), "fe80::1");
        }

        assert_eq!(name_in("fe80::a:1"), "fe80::a:1");
        assert_eq!(name_in("printer.local:80"), "printer.local");
    }

    #[test]
    fn only_addresses_a_browser_asks_the_web_for_are_taken() {
        for written in [
            "",
            "javascript://x/%0aalert(1)",
            "//elsewhere.lan/stream",
            "rtsp://camera.lan/live",
            "http://camera.lan/\nx",
        ] {
            assert_eq!(place(written), None, "{written:?}");
        }

        assert_eq!(
            place("HTTP://camera.lan:8080/stream").unwrap().host(),
            "camera.lan:8080"
        );
    }

    #[test]
    fn a_protected_page_is_kept_from_an_address_that_is_not() {
        let away = Onlooker {
            is_protected: true,
            ..at_home()
        };

        assert!(place("http://camera.lan/").unwrap().is_kept_from(&away));
        assert!(
            !place("http://camera.lan/")
                .unwrap()
                .is_kept_from(&at_home())
        );
        assert!(!place("https://camera.lan/").unwrap().is_kept_from(&away));
        assert!(!place("/webcam/").unwrap().is_kept_from(&away));
    }

    #[test]
    fn each_picture_is_asked_for_at_an_address_of_its_own() {
        let still = place("/webcam/?action=snapshot").unwrap();

        assert_eq!(still.asked_anew(3), "/webcam/?action=snapshot&at=3");
        assert_eq!(place("/webcam/").unwrap().asked_anew(3), "/webcam/?at=3");
    }
}
