use super::Onlooker;

const PLAIN: &str = "http://";
const PROTECTED: &str = "https://";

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
            return Some(Self::Elsewhere(written.to_owned()));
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

    !written.is_empty() && !written.contains("://")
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
