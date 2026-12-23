use serde_json::Value;
use tiller_protocol::calls::{
    machine::{IpFamily, SystemInfo},
    server::ServerConfig,
};

use crate::likeness::is_built_in;

const USUAL_PORT: u16 = 7125;
const PORT_THAT_GOES_WITHOUT_SAYING: u16 = 80;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ways {
    pub away: Option<String>,
    pub home: Option<String>,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Port(Option<u16>);

impl Ways {
    pub(crate) fn learn_the_one_away(&mut self, config: &ServerConfig) -> Port {
        self.away =
            text_at(&config.config, "cloudflare", "host").map(|host| format!("https://{host}"));

        let port = config
            .config
            .get("server")
            .and_then(|server| server.get("port"))
            .and_then(Value::as_u64)
            .and_then(|port| u16::try_from(port).ok());

        Port(port)
    }

    pub(crate) fn learn_the_one_at_home(&mut self, system: &SystemInfo, Port(port): Port) {
        let address = system
            .network
            .iter()
            .filter(|(name, _)| is_built_in(name))
            .flat_map(|(_, interface)| &interface.ip_addresses)
            .find(|address| address.family == IpFamily::Ipv4 && !address.is_link_local);

        self.home = address.map(|address| {
            let port = port.unwrap_or(USUAL_PORT);

            format!("http://{}:{port}", address.address)
        });
    }

    pub fn page_at_home(&self) -> Option<String> {
        let suffix = format!(":{PORT_THAT_GOES_WITHOUT_SAYING}");

        self.home
            .as_ref()
            .map(|home| format!("{}/", home.strip_suffix(&suffix).unwrap_or(home)))
    }

    pub fn leads_away(&self, host: &str) -> bool {
        self.away
            .as_deref()
            .and_then(|away| away.strip_prefix("https://"))
            .is_some_and(|away| away.eq_ignore_ascii_case(host))
    }
}

fn text_at(config: &serde_json::Map<String, Value>, section: &str, key: &str) -> Option<String> {
    let text = config.get(section)?.get(key)?.as_str()?.trim();

    (!text.is_empty()).then(|| text.to_owned())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn both_ways_are_read_from_what_the_server_says_of_itself() {
        let config = serde_json::from_value(json!({
            "config": {
                "server": {"port": 80},
                "cloudflare": {"host": "printer.example.com", "team": "workshop"}
            },
            "orig": {}, "files": []
        }))
        .unwrap();
        let system = serde_json::from_value(json!({"network": {
            "docker0": {"mac_address": "", "ip_addresses": [
                {"family": "ipv4", "address": "172.17.0.1", "is_link_local": false}
            ]},
            "eth0": {"mac_address": "", "ip_addresses": [
                {"family": "ipv6", "address": "2001:db8::7", "is_link_local": false},
                {"family": "ipv4", "address": "169.254.3.4", "is_link_local": true},
                {"family": "ipv4", "address": "192.168.1.20", "is_link_local": false}
            ]}
        }}))
        .unwrap();
        let mut ways = Ways::default();

        let port = ways.learn_the_one_away(&config);

        ways.learn_the_one_at_home(&system, port);

        assert_eq!(ways.away.as_deref(), Some("https://printer.example.com"));
        assert_eq!(ways.home.as_deref(), Some("http://192.168.1.20:80"));
        assert_eq!(ways.page_at_home().unwrap(), "http://192.168.1.20/");
        assert!(ways.leads_away("Printer.example.com"));
        assert!(!ways.leads_away("192.168.1.20"));
    }

    #[test]
    fn a_server_without_a_tunnel_leads_nowhere_else() {
        let config = serde_json::from_value(json!({
            "config": {"server": {}}, "orig": {}, "files": []
        }))
        .unwrap();
        let mut ways = Ways::default();

        ways.learn_the_one_away(&config);

        assert_eq!(ways, Ways::default());
        assert!(!ways.leads_away(""));
    }
}
