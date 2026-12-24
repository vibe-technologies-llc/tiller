use leptos::prelude::window;
use tiller_client::{Likeness, Recognition, Verdict};
use tiller_protocol::WEBSOCKET_PATH;

use super::socket::Socket;
use crate::{
    browser::{keep_as, kept_as},
    error::LinkError,
};

pub struct Remote {
    address: String,
    known: Likeness,
    checking: Option<Recognition>,
    seen: Option<Likeness>,
}

pub fn saved_identity(address: &str) -> String {
    format!("tiller-identity-{address}")
}

impl Remote {
    pub fn at(address: &str) -> Self {
        Self {
            address: address.to_owned(),
            known: kept_as(&saved_identity(address))
                .as_deref()
                .and_then(Likeness::from_what_was_kept)
                .unwrap_or_default(),
            checking: None,
            seen: None,
        }
    }

    pub fn socket_url(&self) -> String {
        format!("{}{WEBSOCKET_PATH}", self.address.replacen("http", "ws", 1))
    }

    pub fn ask(&mut self, socket: Option<&Socket>) -> Result<(), LinkError> {
        let socket = socket.ok_or(LinkError::Broken)?;
        let mut challenge = [0; 32];

        window()
            .crypto()
            .and_then(|crypto| crypto.get_random_values_with_u8_array(&mut challenge))
            .map_err(|_| LinkError::CannotCheck)?;

        self.seen = None;

        let checking = Recognition::of(self.known.clone(), challenge);

        for frame in checking.frames().map_err(|_| LinkError::CannotCheck)? {
            socket.send(&frame)?;
        }

        self.checking = Some(checking);
        Ok(())
    }

    pub fn is_checking(&self) -> bool {
        self.checking.is_some()
    }

    pub fn heard(&mut self, text: &str) -> Result<bool, LinkError> {
        let checking = self.checking.as_mut().ok_or(LinkError::CannotCheck)?;

        match checking
            .received(text)
            .map_err(|_| LinkError::CannotCheck)?
        {
            None => Ok(false),
            Some(Verdict::AnotherPrinter) => Err(LinkError::AnotherPrinter),

            Some(Verdict::MayBe | Verdict::TellsNothing) => {
                self.seen = Some(checking.seen().clone());
                self.checking = None;
                Ok(true)
            }
        }
    }

    pub fn remember(&mut self) {
        if let Some(seen) = self.seen.take()
            && self.known.follow(&seen)
            && let Some(text) = self.known.to_be_kept()
        {
            keep_as(&saved_identity(&self.address), &text);
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn meet(remote: &mut Remote, hostname: &str) -> Result<bool, LinkError> {
        remote.checking = Some(Recognition::of(remote.known.clone(), [0; 32]));

        for id in [-3, -1] {
            let frame = json!({"jsonrpc":"2.0","id":id,"error":{"code":-32601,"message":"Method not found"}});

            assert!(!remote.heard(&frame.to_string())?);
        }

        let frame = json!({"jsonrpc":"2.0","id":-2,"result":{"state":"ready","state_message":"","hostname":hostname}});

        remote.heard(&frame.to_string())
    }

    #[test]
    fn overview_recognises_a_stock_printer_again_before_allowing_a_stop() {
        let address = "https://example.test/bench";
        let mut first = Remote::at(address);

        assert_eq!(first.socket_url(), "wss://example.test/bench/websocket");
        assert_eq!(meet(&mut first, "bench"), Ok(true));

        first.remember();

        let mut again = Remote::at(address);

        assert_eq!(meet(&mut again, "workshop"), Err(LinkError::AnotherPrinter));
        assert_eq!(meet(&mut again, "bench"), Ok(true));
        assert_eq!(
            meet(&mut Remote::at("https://elsewhere.test"), "workshop"),
            Ok(true)
        );
    }
}
