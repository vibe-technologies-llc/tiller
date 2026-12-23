use std::path::PathBuf;

use crate::Config;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Overrides {
    pub port: Option<u16>,
    pub socket: Option<PathBuf>,
    pub data: Option<PathBuf>,
}

impl Overrides {
    pub fn apply_to(self, config: &mut Config) {
        let Self { port, socket, data } = self;

        config.server.port = port.unwrap_or(config.server.port);
        config.klippy.socket = socket.or(config.klippy.socket.take());
        config.files.data = data.or(config.files.data.take());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_at_the_start_wins_and_the_rest_stays_as_written() {
        let mut config = Config::default();

        config.server.port = 7200;
        config.klippy.socket = Some("/run/klippy.sock".into());

        let written = config.clone();

        Overrides::default().apply_to(&mut config);

        assert_eq!(config, written);

        Overrides {
            port: Some(7126),
            data: Some("/srv/printer".into()),
            ..Overrides::default()
        }
        .apply_to(&mut config);

        assert_eq!(config.server.port, 7126);
        assert_eq!(config.klippy.socket, written.klippy.socket);
        assert_eq!(config.files.data, Some("/srv/printer".into()));
    }
}
