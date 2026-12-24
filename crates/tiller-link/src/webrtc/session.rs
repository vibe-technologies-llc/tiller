use std::{
    collections::BTreeSet,
    future::poll_fn,
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
    sync::Arc,
    task::Poll,
    time::{Duration, Instant},
};

use rusty_h264_common::nal::split_annex_b;
use str0m::{
    Candidate, Event, IceConnectionState, Input, Output, Rtc, RtcConfig,
    change::{SdpAnswer, SdpOffer},
    media::{Direction, KeyframeRequestKind, MediaData, MediaKind, Mid},
    net::{Protocol, Receive, Transmit},
};
use tiller_protocol::calls::webcams::{FromAStreamer, FromAViewer, SignallingError, WebRtcSession};
use tokio::{
    io::ReadBuf,
    net::{UdpSocket, lookup_host},
    time::{sleep_until, timeout},
};

use super::{WebRtcCall, crypto, signals};
use crate::{Address, LinkError, broadcast::Piece, trust::Trust};

const LARGEST_PACKET: usize = 2048;
const MOST_SOCKETS: usize = 4;
const ASKS_FOR_A_WHOLE_PICTURE_EVERY: Duration = Duration::from_secs(1);
const GOODBYE_WITHIN: Duration = Duration::from_millis(500);
const FAREWELL_WITHIN: Duration = Duration::from_secs(3);
const KIND_OF_A_UNIT: u8 = 0x1f;
const A_WHOLE_PICTURE: u8 = 5;

pub struct Session {
    rtc: Rtc,
    sockets: Vec<UdpSocket>,
    read: Box<[u8]>,
    mid: Option<Mid>,
    connects_by: Option<Instant>,
    waits_for_a_whole_picture: bool,
    asks_next: Instant,
    named: Option<WebRtcSession>,
}

impl Session {
    pub async fn open(call: &WebRtcCall, trust: &Trust) -> Result<Self, LinkError> {
        let now = Instant::now();
        let rtc = RtcConfig::new()
            .set_crypto_provider(Arc::new(crypto::provider()))
            .clear_codecs()
            .enable_h264(true)
            .build(now);

        let mut session = Self {
            rtc,
            sockets: Vec::new(),
            read: vec![0; LARGEST_PACKET].into(),
            mid: None,
            connects_by: None,
            waits_for_a_whole_picture: true,
            asks_next: now,
            named: None,
        };

        match session.agree(call, trust).await {
            Ok(()) => {
                session.connects_by = Some(Instant::now() + call.connects_within);
                Ok(session)
            }

            Err(why) => {
                session.is_no_longer_wanted(call, trust).await;
                Err(why)
            }
        }
    }

    async fn agree(&mut self, call: &WebRtcCall, trust: &Trust) -> Result<(), LinkError> {
        for place in places_of(&call.address).await? {
            self.listen_towards(place).await?;
        }

        match call.signalling.starts() {
            Some(request) => self.take_their_offer(call, trust, &request).await,
            None => self.offer(call, trust).await,
        }
    }

    async fn offer(&mut self, call: &WebRtcCall, trust: &Trust) -> Result<(), LinkError> {
        let mut changes = self.rtc.sdp_api();

        self.mid = Some(changes.add_media(MediaKind::Video, Direction::RecvOnly, None, None, None));

        let (offer, pending) = changes.apply().ok_or(LinkError::NoWayThrough)?;
        let said = FromAViewer::Offer {
            sdp: offer.to_sdp_string(),
        };

        let (heard, named) = signals::say(call, trust, &said).await?;

        self.named = named;

        let FromAStreamer::Answer { sdp } = heard else {
            return Err(out_of_turn(call));
        };
        let answer = SdpAnswer::from_sdp_string(&sdp).map_err(|source| LinkError::UnfitOffer {
            address: call.address.clone(),
            source,
        })?;

        self.rtc
            .sdp_api()
            .accept_answer(pending, answer)
            .map_err(LinkError::BrokenVideoConnection)?;
        self.listen_where_it_is(&sdp).await?;
        self.refuse_unknown_video(call)
    }

    async fn take_their_offer(
        &mut self,
        call: &WebRtcCall,
        trust: &Trust,
        request: &FromAViewer,
    ) -> Result<(), LinkError> {
        let (heard, _) = signals::say(call, trust, request).await?;
        let FromAStreamer::Offer { session, sdp } = heard else {
            return Err(out_of_turn(call));
        };
        let offer = SdpOffer::from_sdp_string(&sdp).map_err(|source| LinkError::UnfitOffer {
            address: call.address.clone(),
            source,
        })?;

        self.listen_where_it_is(&sdp).await?;

        let answer = self
            .rtc
            .sdp_api()
            .accept_offer(offer)
            .map_err(LinkError::BrokenVideoConnection)?;

        let sdp = answer.to_sdp_string();

        self.mid = sdp
            .lines()
            .find_map(|line| line.strip_prefix("a=mid:"))
            .map(|mid| Mid::from(mid.trim_end()));
        self.refuse_unknown_video(call)?;

        let said = FromAViewer::Answer { session, sdp };

        signals::say(call, trust, &said).await.map(drop)
    }

    fn refuse_unknown_video(&self, call: &WebRtcCall) -> Result<(), LinkError> {
        let is_known = self
            .mid
            .and_then(|mid| self.rtc.media(mid))
            .is_some_and(|media| !media.stopped() && !media.remote_pts().is_empty());

        if is_known {
            Ok(())
        } else {
            Err(LinkError::NoKnownVideo(call.address.clone()))
        }
    }

    async fn listen_where_it_is(&mut self, sdp: &str) -> Result<(), LinkError> {
        let places = sdp
            .lines()
            .filter_map(|line| line.trim_end().strip_prefix("a="))
            .filter(|line| line.starts_with("candidate:"))
            .filter_map(|line| Candidate::from_sdp_string(line).ok())
            .filter(|candidate| candidate.proto() == Protocol::Udp)
            .map(|candidate| candidate.addr())
            .collect::<BTreeSet<_>>();

        for place in places {
            self.listen_towards(place).await?;
        }

        Ok(())
    }

    async fn listen_towards(&mut self, place: SocketAddr) -> Result<(), LinkError> {
        let Ok(from) = own_address_towards(place).await else {
            return Ok(());
        };
        let is_there = self
            .sockets
            .iter()
            .filter_map(|socket| socket.local_addr().ok())
            .any(|own| own.ip() == from);

        if is_there || self.sockets.len() >= MOST_SOCKETS {
            return Ok(());
        }

        let socket = UdpSocket::bind((from, 0))
            .await
            .map_err(LinkError::NoPortForVideo)?;
        let own = socket.local_addr().map_err(LinkError::NoPortForVideo)?;

        if let Ok(candidate) = Candidate::host(own, Protocol::Udp) {
            self.rtc.add_local_candidate(candidate);
            self.sockets.push(socket);
        }

        Ok(())
    }

    pub async fn next(&mut self) -> Result<Piece, LinkError> {
        loop {
            if let Some(units) = self.step().await? {
                return Ok(Piece::Units(units));
            }
        }
    }

    async fn step(&mut self) -> Result<Option<Vec<u8>>, LinkError> {
        let wakes = match self.poll()? {
            Output::Transmit(packet) => {
                self.send(&packet);
                return Ok(None);
            }

            Output::Event(event) => return self.heed(event),
            Output::Timeout(wakes) => wakes,
        };

        let now = Instant::now();

        if !self.rtc.is_alive() {
            return Err(LinkError::ServerLeft);
        }

        if self.connects_by.is_some_and(|by| by <= now) {
            return Err(LinkError::NoWayThrough);
        }

        if self.asks_for_a_whole_picture(now) {
            return Ok(None);
        }

        let wakes = [self.connects_by, self.asks_again_at()]
            .into_iter()
            .flatten()
            .fold(wakes, Instant::min);

        self.wait(wakes).await?;
        Ok(None)
    }

    pub async fn end(mut self: Box<Self>, call: &WebRtcCall, trust: &Trust) {
        if self.named.is_none() {
            self.connect_to_say_goodbye().await;
        }

        let _it_ends_either_way = self.rtc.close();
        let _whoever_is_gone_hears_no_goodbye = timeout(GOODBYE_WITHIN, self.say_goodbye()).await;

        self.is_no_longer_wanted(call, trust).await;
    }

    async fn say_goodbye(&mut self) {
        while self.rtc.is_alive() {
            let wakes = match self.rtc.poll_output() {
                Ok(Output::Transmit(packet)) => {
                    self.send(&packet);
                    continue;
                }

                Ok(Output::Event(_)) => continue,
                Ok(Output::Timeout(wakes)) => wakes,
                Err(_) => return,
            };

            if !self.rtc.is_alive() || self.wait(wakes).await.is_err() {
                return;
            }
        }
    }

    async fn connect_to_say_goodbye(&mut self) {
        while self.connects_by.is_some() {
            if self.step().await.is_err() {
                return;
            }
        }
    }

    async fn is_no_longer_wanted(&self, call: &WebRtcCall, trust: &Trust) {
        if let Some(named) = &self.named {
            let _the_streamer_ends_it_by_itself_in_a_while =
                timeout(FAREWELL_WITHIN, signals::end(call, trust, named)).await;
        }
    }

    fn poll(&mut self) -> Result<Output, LinkError> {
        self.rtc
            .poll_output()
            .map_err(LinkError::BrokenVideoConnection)
    }

    fn send(&self, packet: &Transmit) {
        let socket = self
            .sockets
            .iter()
            .find(|socket| socket.local_addr().is_ok_and(|own| own == packet.source));

        if let Some(socket) = socket {
            let _what_is_lost_is_asked_for_again =
                socket.try_send_to(&packet.contents, packet.destination);
        }
    }

    fn heed(&mut self, event: Event) -> Result<Option<Vec<u8>>, LinkError> {
        match event {
            Event::Connected => self.connects_by = None,
            Event::MediaData(data) => return Ok(self.units_of_use(&data)),

            Event::Closed | Event::IceConnectionStateChange(IceConnectionState::Disconnected) => {
                return Err(LinkError::ServerLeft);
            }

            _ => {}
        }

        Ok(None)
    }

    fn units_of_use(&mut self, picture: &MediaData) -> Option<Vec<u8>> {
        let is_whole = split_annex_b(&picture.data).into_iter().any(|unit| {
            unit.first()
                .is_some_and(|kind| kind & KIND_OF_A_UNIT == A_WHOLE_PICTURE)
        });

        self.waits_for_a_whole_picture |= !picture.contiguous;
        self.waits_for_a_whole_picture &= !is_whole;

        (!self.waits_for_a_whole_picture).then(|| picture.data.to_vec())
    }

    fn is_without_a_whole_picture(&self) -> bool {
        self.waits_for_a_whole_picture && self.connects_by.is_none()
    }

    fn asks_again_at(&self) -> Option<Instant> {
        self.is_without_a_whole_picture().then_some(self.asks_next)
    }

    fn asks_for_a_whole_picture(&mut self, now: Instant) -> bool {
        if !self.is_without_a_whole_picture() || self.asks_next > now {
            return false;
        }

        self.asks_next = now + ASKS_FOR_A_WHOLE_PICTURE_EVERY;

        self.mid
            .and_then(|mid| self.rtc.writer(mid))
            .is_some_and(|mut writer| {
                writer
                    .request_keyframe(None, KeyframeRequestKind::Pli)
                    .is_ok()
            })
    }

    async fn wait(&mut self, wakes: Instant) -> Result<(), LinkError> {
        let Self {
            rtc, sockets, read, ..
        } = self;

        let arrived = tokio::select! {
            arrived = arrival(sockets, read) => Some(arrived),
            () = sleep_until(wakes.into()) => None,
        };
        let now = Instant::now();

        let input = match arrived {
            None => Input::Timeout(now),

            Some((own, from, length)) => {
                let Ok(packet) = Receive::new(Protocol::Udp, from, own, &read[..length]) else {
                    return Ok(());
                };

                Input::Receive(now, packet)
            }
        };

        rtc.handle_input(input)
            .map_err(LinkError::BrokenVideoConnection)
    }
}

async fn arrival(sockets: &[UdpSocket], read: &mut [u8]) -> (SocketAddr, SocketAddr, usize) {
    poll_fn(|context| {
        for socket in sockets {
            let mut packet = ReadBuf::new(read);

            while let Poll::Ready(arrived) = socket.poll_recv_from(context, &mut packet) {
                if let (Ok(from), Ok(own)) = (arrived, socket.local_addr()) {
                    return Poll::Ready((own, from, packet.filled().len()));
                }

                packet.clear();
            }
        }

        Poll::Pending
    })
    .await
}

async fn places_of(address: &Address) -> Result<Vec<SocketAddr>, LinkError> {
    let places = lookup_host((address.host(), address.port()))
        .await
        .map_err(|source| LinkError::NameNotFound {
            host: address.host().to_owned(),
            source,
        })?;

    Ok(places.collect())
}

async fn own_address_towards(place: SocketAddr) -> io::Result<IpAddr> {
    let anywhere: IpAddr = match place {
        SocketAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        SocketAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    let socket = UdpSocket::bind((anywhere, 0)).await?;

    socket.connect(place).await?;
    socket.local_addr().map(|own| own.ip())
}

fn out_of_turn(call: &WebRtcCall) -> LinkError {
    LinkError::SignalNotUnderstood {
        address: call.address.clone(),
        source: SignallingError::NoDescription,
    }
}
