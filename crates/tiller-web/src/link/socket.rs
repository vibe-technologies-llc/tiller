use wasm_bindgen::{JsCast as _, prelude::Closure};
use web_sys::{CloseEvent, MessageEvent, WebSocket};

use crate::error::LinkError;

const NORMAL: u16 = 1000;
const GOING_AWAY: u16 = 1001;
const NO_REASON_GIVEN: u16 = 1005;
const RESTARTING: u16 = 1012;

pub enum SocketEvent {
    Opened,
    Heard(String),
    Ended(LinkError),
}

pub struct Socket {
    wire: WebSocket,
    _on_open: Closure<dyn FnMut()>,
    _on_message: Closure<dyn FnMut(MessageEvent)>,
    _on_close: Closure<dyn FnMut(CloseEvent)>,
}

impl Socket {
    pub fn open(url: &str, tell: impl Fn(SocketEvent) + Copy + 'static) -> Result<Self, LinkError> {
        let socket = WebSocket::new(url).map_err(|_| LinkError::NotAllowed)?;

        let on_open = Closure::new(move || tell(SocketEvent::Opened));
        let on_message = Closure::new(move |event: MessageEvent| {
            if let Some(text) = event.data().as_string() {
                tell(SocketEvent::Heard(text));
            }
        });
        let on_close = Closure::new(move |event: CloseEvent| {
            tell(SocketEvent::Ended(why(&event)));
        });

        socket.set_onopen(Some(on_open.as_ref().unchecked_ref()));
        socket.set_onmessage(Some(on_message.as_ref().unchecked_ref()));
        socket.set_onclose(Some(on_close.as_ref().unchecked_ref()));

        Ok(Self {
            wire: socket,
            _on_open: on_open,
            _on_message: on_message,
            _on_close: on_close,
        })
    }

    pub fn is_open(&self) -> bool {
        self.wire.ready_state() == WebSocket::OPEN
    }

    pub fn has_sent_everything(&self) -> bool {
        self.wire.buffered_amount() == 0
    }

    pub fn send(&self, frame: &str) -> Result<(), LinkError> {
        self.wire
            .send_with_str(frame)
            .map_err(|_| LinkError::Broken)
    }
}

impl Drop for Socket {
    fn drop(&mut self) {
        self.wire.set_onopen(None);
        self.wire.set_onmessage(None);
        self.wire.set_onclose(None);

        let _closing_twice_is_harmless = self.wire.close();
    }
}

fn why(event: &CloseEvent) -> LinkError {
    match event.code() {
        NORMAL | GOING_AWAY | NO_REASON_GIVEN | RESTARTING => LinkError::ServerLeft,
        _ => LinkError::Broken,
    }
}
