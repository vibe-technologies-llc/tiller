use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use leptos::{prelude::window, task::spawn_local};
use tiller_client::{Ticket, WebRtcHope, WebRtcTrouble, with_token};
use tiller_protocol::{
    Secret,
    calls::webcams::{FromAStreamer, FromAViewer, Signalling, WebRtcSession},
};
use wasm_bindgen::{JsCast as _, JsValue};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortSignal, DomException, Headers, HtmlVideoElement, MediaStream, RequestInit,
    RequestRedirect, Response, RtcIceGatheringState, RtcPeerConnection, RtcPeerConnectionState,
    RtcRtpTransceiver, RtcRtpTransceiverDirection, RtcRtpTransceiverInit, RtcSdpType,
    RtcSessionDescriptionInit,
    js_sys::{Function, Map, Promise, Reflect},
};

use super::uptime;

const VIDEO: &str = "video";
const WHILE_IT_SETTLES: Duration = Duration::from_millis(50);
const LOOKS_EVERY: Duration = Duration::from_millis(250);
const TOOK_TOO_LONG: &str = "TimeoutError";
const RECEIVED: &str = "inbound-rtp";

type Tokens = Box<dyn Fn() -> Option<Ticket<Secret>>>;

pub struct Called {
    pub signalling: Signalling,
    pub address: String,
    pub tokens: Option<Tokens>,
}

pub struct WebRtcCall(Rc<Inside>);

struct Inside {
    called: Called,
    peer: RtcPeerConnection,
    video: HtmlVideoElement,
    named: RefCell<Option<WebRtcSession>>,
    was_connected: Cell<bool>,
    is_left: Cell<bool>,
}

struct Watch {
    begun: Duration,
    connected: Option<Duration>,
    moved: Option<Duration>,
    pictures: f64,
}

#[derive(Clone, Copy, Debug, Default)]
struct Look {
    is_connected: bool,
    has_failed: bool,
    pictures: f64,
    is_playing: bool,
}

pub fn plays_webrtc() -> bool {
    Reflect::get(&window(), &"RTCPeerConnection".into()).is_ok_and(|kind| kind.is_function())
}

impl WebRtcCall {
    pub fn begin(
        called: Called,
        video: HtmlVideoElement,
        tell: impl FnOnce(WebRtcTrouble) + 'static,
    ) -> Option<Self> {
        let inside = Rc::new(Inside {
            called,
            peer: RtcPeerConnection::new().ok()?,
            video,
            named: RefCell::new(None),
            was_connected: Cell::new(false),
            is_left: Cell::new(false),
        });
        let call = Self(inside.clone());

        spawn_local(async move {
            let ended = inside.talk().await;

            if inside.is_left.get() {
                inside.wait_until_a_goodbye_is_heard().await;
            }

            inside.hang_up();

            if let Err(trouble) = ended
                && !inside.is_left.get()
            {
                tell(trouble);
            }
        });

        Some(call)
    }
}

impl Drop for WebRtcCall {
    fn drop(&mut self) {
        let Self(inside) = self;

        inside.is_left.set(true);
        inside.video.set_src_object(None);

        if inside.was_connected.get() {
            inside.hang_up();
        }
    }
}

impl Inside {
    async fn talk(&self) -> Result<(), WebRtcTrouble> {
        let transceiver = match self.called.signalling.starts() {
            Some(request) => self.take_their_offer(&request).await?,
            None => self.offer().await?,
        };

        if self.is_left.get() {
            return Ok(());
        }

        let is_received = transceiver
            .current_direction()
            .is_some_and(|direction| direction == RtcRtpTransceiverDirection::Recvonly);

        if !is_received {
            return Err(WebRtcTrouble::UnknownVideo);
        }

        self.show(&transceiver)
            .map_err(|_| WebRtcTrouble::UnknownVideo)?;
        self.watch().await
    }

    async fn offer(&self) -> Result<RtcRtpTransceiver, WebRtcTrouble> {
        let receiving = RtcRtpTransceiverInit::new();

        receiving.set_direction(RtcRtpTransceiverDirection::Recvonly);

        let transceiver = self
            .peer
            .add_transceiver_with_str_and_init(VIDEO, &receiving);

        let sdp = self.describe_ourselves(self.peer.create_offer()).await?;
        let FromAStreamer::Answer { sdp } = self.say(&FromAViewer::Offer { sdp }).await? else {
            return Err(WebRtcTrouble::NotUnderstood);
        };

        self.hear(RtcSdpType::Answer, &sdp).await?;
        Ok(transceiver)
    }

    async fn take_their_offer(
        &self,
        request: &FromAViewer,
    ) -> Result<RtcRtpTransceiver, WebRtcTrouble> {
        let FromAStreamer::Offer { session, sdp } = self.say(request).await? else {
            return Err(WebRtcTrouble::NotUnderstood);
        };

        self.hear(RtcSdpType::Offer, &sdp).await?;

        let sdp = self.describe_ourselves(self.peer.create_answer()).await?;
        let transceiver = self
            .peer
            .get_transceivers()
            .iter()
            .map(wasm_bindgen::JsCast::unchecked_into::<RtcRtpTransceiver>)
            .find(|transceiver| transceiver.receiver().track().kind() == VIDEO)
            .ok_or(WebRtcTrouble::UnknownVideo)?;

        self.say(&FromAViewer::Answer { session, sdp }).await?;
        Ok(transceiver)
    }

    async fn describe_ourselves(&self, drafted: Promise) -> Result<String, WebRtcTrouble> {
        let not_drafted = |_| WebRtcTrouble::UnknownVideo;
        let draft = JsFuture::from(drafted).await.map_err(not_drafted)?;
        let setting = self
            .peer
            .set_local_description(draft.unchecked_ref::<RtcSessionDescriptionInit>());

        JsFuture::from(setting).await.map_err(not_drafted)?;

        let given_up_at = uptime() + WebRtcHope::KNOWS_ITS_ADDRESSES_WITHIN;

        while self.peer.ice_gathering_state() != RtcIceGatheringState::Complete
            && uptime() < given_up_at
        {
            rest(WHILE_IT_SETTLES).await;
        }

        self.peer
            .local_description()
            .map(|description| description.sdp())
            .ok_or(WebRtcTrouble::BrokenOff)
    }

    async fn hear(&self, kind: RtcSdpType, sdp: &str) -> Result<(), WebRtcTrouble> {
        let description = RtcSessionDescriptionInit::new(kind);

        description.set_sdp(sdp);

        JsFuture::from(self.peer.set_remote_description(&description))
            .await
            .map(drop)
            .map_err(|_| WebRtcTrouble::NotUnderstood)
    }

    async fn say(&self, said: &FromAViewer) -> Result<FromAStreamer, WebRtcTrouble> {
        let signalling = self.called.signalling;
        let options = RequestInit::new();
        let headers = Headers::new().map_err(|_| WebRtcTrouble::Refused)?;

        headers
            .set("Content-Type", signalling.kind())
            .map_err(|_| WebRtcTrouble::Refused)?;
        options.set_method("POST");
        options.set_headers(&headers);
        options.set_body(&said.written(signalling).into());

        let response = self.ask(&self.called.address, &options).await?;

        if signalling.is_ended_by_the_viewer() {
            let location = response.headers().get("Location").ok().flatten();

            *self.named.borrow_mut() =
                location.and_then(|location| WebRtcSession::located(&location).ok());
        }

        let words = response.text().map_err(|_| WebRtcTrouble::NotUnderstood)?;
        let words = JsFuture::from(words)
            .await
            .map_err(|problem| why(&problem))?
            .as_string()
            .unwrap_or_default();

        FromAStreamer::read(signalling, said, &words).map_err(|_| WebRtcTrouble::NotUnderstood)
    }

    async fn ask(&self, address: &str, options: &RequestInit) -> Result<Response, WebRtcTrouble> {
        let address = match &self.called.tokens {
            None => address.to_owned(),

            Some(tokens) => {
                let ticket = tokens().ok_or(WebRtcTrouble::Unanswered)?;

                with_token(address, &token_from(&ticket).await?)
            }
        };

        #[allow(clippy::cast_possible_truncation)]
        let limit = WebRtcHope::ANSWERS_WITHIN.as_millis() as u32;

        options.set_redirect(RequestRedirect::Error);
        options.set_signal(Some(&AbortSignal::timeout_with_u32(limit)));

        let response: Response =
            JsFuture::from(window().fetch_with_str_and_init(&address, options))
                .await
                .map_err(|problem| why(&problem))?
                .dyn_into()
                .map_err(|_| WebRtcTrouble::NotUnderstood)?;

        if response.ok() {
            Ok(response)
        } else {
            Err(WebRtcTrouble::Refused)
        }
    }

    fn show(&self, transceiver: &RtcRtpTransceiver) -> Result<(), JsValue> {
        let shown = MediaStream::new()?;

        shown.add_track(&transceiver.receiver().track());
        self.video.set_muted(true);
        self.video.set_src_object(Some(&shown));

        let playing = self.video.play()?;

        spawn_local(async move {
            let _a_video_that_stands_still_is_noticed_by_the_watch = JsFuture::from(playing).await;
        });

        Ok(())
    }

    async fn watch(&self) -> Result<(), WebRtcTrouble> {
        let mut watch = Watch::since(uptime());

        while !self.is_left.get() {
            let look = self.look().await;

            self.was_connected
                .set(self.was_connected.get() || look.is_connected);
            watch.sees(look, uptime())?;
            rest(LOOKS_EVERY).await;
        }

        Ok(())
    }

    async fn look(&self) -> Look {
        let state = self.peer.connection_state();

        Look {
            is_connected: state == RtcPeerConnectionState::Connected,
            has_failed: matches!(
                state,
                RtcPeerConnectionState::Failed | RtcPeerConnectionState::Closed
            ),
            pictures: self.pictures_received().await,
            is_playing: self.video.video_width() > 0 && !self.video.paused(),
        }
    }

    async fn pictures_received(&self) -> f64 {
        if self.peer.connection_state() == RtcPeerConnectionState::Closed {
            return 0.0;
        }

        let Ok(told) = JsFuture::from(self.peer.get_stats()).await else {
            return 0.0;
        };
        let count = Cell::new(0.0);

        told.unchecked_into::<Map>().for_each(&mut |part, _| {
            let is_received = read(&part, "type").as_string().as_deref() == Some(RECEIVED);
            let pictures = read(&part, "framesDecoded").as_f64();

            if is_received && let Some(pictures) = pictures {
                count.set(count.get() + pictures);
            }
        });

        count.get()
    }

    async fn wait_until_a_goodbye_is_heard(&self) {
        if self.was_connected.get()
            || self.named.borrow().is_some()
            || self.peer.remote_description().is_none()
        {
            return;
        }

        let given_up_at = uptime() + WebRtcHope::CONNECTS_WITHIN;

        while self.peer.connection_state() != RtcPeerConnectionState::Connected
            && uptime() < given_up_at
        {
            rest(WHILE_IT_SETTLES).await;
        }
    }

    fn hang_up(self: &Rc<Self>) {
        self.peer.close();

        let Some(session) = self.named.borrow_mut().take() else {
            return;
        };

        let inside = self.clone();

        spawn_local(async move {
            let address = inside
                .called
                .signalling
                .address_of(&inside.called.address, &session);
            let options = RequestInit::new();

            options.set_method("DELETE");

            let _an_older_browser_ends_it_with_the_page =
                Reflect::set(&options, &"keepalive".into(), &JsValue::TRUE);
            let _the_streamer_ends_it_by_itself_in_a_while = inside.ask(&address, &options).await;
        });
    }
}

impl Watch {
    fn since(begun: Duration) -> Self {
        Self {
            begun,
            connected: None,
            moved: None,
            pictures: 0.0,
        }
    }

    fn sees(&mut self, look: Look, now: Duration) -> Result<(), WebRtcTrouble> {
        if look.has_failed {
            return Err(if self.connected.is_some() {
                WebRtcTrouble::BrokenOff
            } else {
                WebRtcTrouble::NoWayThrough
            });
        }

        if look.is_connected {
            self.connected.get_or_insert(now);
        }

        if look.pictures > self.pictures && look.is_playing {
            self.pictures = look.pictures;
            self.moved = Some(now);
        }

        match (self.connected, self.moved) {
            (None, _) if now >= self.begun + WebRtcHope::CONNECTS_WITHIN => {
                Err(WebRtcTrouble::NoWayThrough)
            }

            (Some(connected), None) if now >= connected + WebRtcHope::SHOWS_WITHIN => {
                Err(if look.pictures > 0.0 {
                    WebRtcTrouble::UnknownVideo
                } else {
                    WebRtcTrouble::NoPicture
                })
            }

            (_, Some(moved)) if now >= moved + WebRtcHope::FALLS_SILENT_FOR => {
                Err(WebRtcTrouble::BrokenOff)
            }

            _ => Ok(()),
        }
    }
}

async fn token_from(ticket: &Ticket<Secret>) -> Result<Secret, WebRtcTrouble> {
    let given_up_at = uptime() + WebRtcHope::ANSWERS_WITHIN;

    while uptime() < given_up_at {
        match ticket.outcome() {
            Some(Ok(token)) => return Ok(token.clone()),
            Some(Err(_)) => return Err(WebRtcTrouble::Refused),
            None => rest(WHILE_IT_SETTLES).await,
        }
    }

    Err(WebRtcTrouble::Unanswered)
}

async fn rest(pause: Duration) {
    #[allow(clippy::cast_possible_truncation)]
    let pause = pause.as_millis() as i32;

    let resting = Promise::new(&mut |go_on: Function, _| {
        let _without_a_timer_it_is_over_at_once =
            window().set_timeout_with_callback_and_timeout_and_arguments_0(&go_on, pause);
    });

    let _it_only_waits = JsFuture::from(resting).await;
}

fn why(problem: &JsValue) -> WebRtcTrouble {
    let took_too_long = problem
        .dyn_ref::<DomException>()
        .is_some_and(|problem| problem.name() == TOOK_TOO_LONG);

    if took_too_long {
        WebRtcTrouble::Unanswered
    } else {
        WebRtcTrouble::Refused
    }
}

fn read(part: &JsValue, name: &str) -> JsValue {
    Reflect::get(part, &name.into()).unwrap_or(JsValue::UNDEFINED)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONNECTED: Look = Look {
        is_connected: true,
        has_failed: false,
        pictures: 0.0,
        is_playing: false,
    };

    fn showing(pictures: f64) -> Look {
        Look {
            pictures,
            is_playing: true,
            ..CONNECTED
        }
    }

    fn at(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn a_way_that_is_not_found_is_given_up_within_seconds() {
        let mut watch = Watch::since(at(100));

        assert_eq!(watch.sees(Look::default(), at(104)), Ok(()));
        assert_eq!(
            watch.sees(Look::default(), at(105)),
            Err(WebRtcTrouble::NoWayThrough)
        );
    }

    #[test]
    fn a_connection_without_a_picture_and_one_that_cannot_be_played_are_told_apart() {
        let undrawn = Look {
            pictures: 30.0,
            ..CONNECTED
        };

        for (look, trouble) in [
            (CONNECTED, WebRtcTrouble::NoPicture),
            (undrawn, WebRtcTrouble::UnknownVideo),
        ] {
            let mut watch = Watch::since(at(0));

            assert_eq!(watch.sees(look, at(1)), Ok(()));
            assert_eq!(watch.sees(look, at(10)), Ok(()));
            assert_eq!(watch.sees(look, at(11)), Err(trouble));
        }
    }

    #[test]
    fn a_picture_that_stands_still_or_a_connection_that_ends_has_broken_off() {
        let mut watch = Watch::since(at(0));

        assert_eq!(watch.sees(showing(1.0), at(1)), Ok(()));
        assert_eq!(watch.sees(showing(9.0), at(30)), Ok(()));
        assert_eq!(watch.sees(showing(9.0), at(39)), Ok(()));
        assert_eq!(
            watch.sees(showing(9.0), at(40)),
            Err(WebRtcTrouble::BrokenOff)
        );

        let mut ended = Watch::since(at(0));
        let failed = Look {
            has_failed: true,
            ..Look::default()
        };

        assert_eq!(ended.sees(showing(1.0), at(1)), Ok(()));
        assert_eq!(ended.sees(failed, at(2)), Err(WebRtcTrouble::BrokenOff));
    }
}
