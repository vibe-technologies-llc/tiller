use std::{
    collections::{BTreeMap, BTreeSet},
    net::SocketAddr,
    sync::Arc,
};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use bytes::{Bytes, BytesMut};
use parking_lot::Mutex;
use rcgen::generate_simple_self_signed;
use rumqttc::{
    ConnAck, Connect, ConnectAuth, ConnectReturnCode, LastWill, Packet, PubAck, PubComp, PubRec,
    Publish, QoS, SubAck, SubscribeReasonCode, UnsubAck, mqttbytes,
};
use serde_json::Value;
use tokio::{
    io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _},
    net::TcpListener,
    sync::{mpsc, watch},
    task::JoinSet,
    time::timeout,
};
use tokio_rustls::{
    TlsAcceptor,
    rustls::{
        ServerConfig,
        crypto::{CryptoProvider, ring},
        pki_types::PrivateKeyDer,
    },
};

use crate::printer::bench::PATIENCE;

const LARGEST: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub topic: String,
    pub payload: Bytes,
    pub is_retained: bool,
}

impl Said {
    pub fn json(&self) -> Value {
        serde_json::from_slice(&self.payload).unwrap()
    }
}

struct Listener {
    topics: BTreeSet<String>,
    sender: mpsc::UnboundedSender<Packet>,
}

type Reaction = Box<dyn Fn(&str) -> Option<(String, String)> + Send>;

#[derive(Default)]
struct State {
    listeners: BTreeMap<u64, Listener>,
    connected: Vec<Connect>,
    retained: BTreeMap<String, Bytes>,
    said: Vec<Said>,
    reactions: BTreeMap<String, Reaction>,
    login: Option<(String, String)>,
    is_deaf: bool,
}

pub struct Broker {
    pub address: SocketAddr,
    state: Arc<Mutex<State>>,
    news: watch::Sender<()>,
    serving: JoinSet<()>,
}

impl Broker {
    pub async fn start() -> Self {
        Self::on(TcpListener::bind("127.0.0.1:0").await.unwrap(), None)
    }

    pub async fn start_encrypted() -> (Self, String) {
        let issued = generate_simple_self_signed(["localhost".to_owned()]).unwrap();
        let key = PrivateKeyDer::Pkcs8(issued.signing_key.serialize_der().into());

        let config = ServerConfig::builder_with_provider(provider())
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![issued.cert.der().clone()], key)
            .unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();

        (
            Self::on(listener, Some(TlsAcceptor::from(Arc::new(config)))),
            as_pem(issued.cert.der()),
        )
    }

    pub fn on(listener: TcpListener, encryption: Option<TlsAcceptor>) -> Self {
        let address = listener.local_addr().unwrap();
        let state = Arc::<Mutex<State>>::default();
        let news = watch::Sender::default();
        let mut serving = JoinSet::new();

        serving.spawn(serve(
            listener,
            encryption,
            Arc::clone(&state),
            news.clone(),
        ));

        Self {
            address,
            state,
            news,
            serving,
        }
    }

    #[must_use]
    pub fn with_login(self, user: &str, password: &str) -> Self {
        self.state.lock().login = Some((user.to_owned(), password.to_owned()));
        self
    }

    pub fn keep(&self, topic: &str, payload: &str) {
        self.pass_on(topic, payload, true);
    }

    pub fn say(&self, topic: &str, payload: &str) {
        self.pass_on(topic, payload, false);
    }

    pub fn react(
        &self,
        topic: &str,
        reaction: impl Fn(&str) -> Option<(String, String)> + Send + 'static,
    ) {
        self.state
            .lock()
            .reactions
            .insert(topic.to_owned(), Box::new(reaction));
    }

    pub fn hears_nothing_from_now_on(&self) {
        self.state.lock().is_deaf = true;
    }

    pub async fn end(mut self) {
        self.serving.shutdown().await;
    }

    pub fn all_said(&self, topic: &str) -> Vec<Said> {
        self.state
            .lock()
            .said
            .iter()
            .filter(|said| said.topic == topic)
            .cloned()
            .collect()
    }

    pub fn topics(&self) -> BTreeSet<String> {
        self.state
            .lock()
            .said
            .iter()
            .map(|said| said.topic.clone())
            .collect()
    }

    pub fn kept(&self, topic: &str) -> Option<String> {
        self.state
            .lock()
            .retained
            .get(topic)
            .map(|payload| String::from_utf8_lossy(payload).into_owned())
    }

    pub fn last_to_connect(&self) -> Connect {
        self.state.lock().connected.last().unwrap().clone()
    }

    pub async fn is_told(&self, topic: &str, holds: impl Fn(&Said) -> bool) -> Said {
        self.until(&format!("a message at {topic}"), |state| {
            state
                .said
                .iter()
                .rfind(|said| said.topic == topic && holds(said))
                .cloned()
        })
        .await
    }

    pub async fn has_a_listener_at(&self, topic: &str) {
        self.until(&format!("somebody listening at {topic}"), |state| {
            state
                .listeners
                .values()
                .any(|listener| listener.topics.contains(topic))
                .then_some(())
        })
        .await;
    }

    pub async fn has_nobody_at(&self, topic: &str) {
        self.until(&format!("nobody listening at {topic}"), |state| {
            (!state
                .listeners
                .values()
                .any(|listener| listener.topics.contains(topic)))
            .then_some(())
        })
        .await;
    }

    pub async fn has_been_joined(&self, times: usize) {
        self.until(&format!("{times} connections"), |state| {
            (state.connected.len() >= times).then_some(())
        })
        .await;
    }

    async fn until<T>(&self, what: &str, look: impl Fn(&State) -> Option<T>) -> T {
        let mut news = self.news.subscribe();

        let found = timeout(PATIENCE, async {
            loop {
                news.mark_unchanged();

                if let Some(found) = look(&self.state.lock()) {
                    return found;
                }

                news.changed().await.unwrap();
            }
        })
        .await;

        let Ok(found) = found else {
            let said = self.state.lock().said.clone();

            panic!("the broker never saw {what}, but {said:#?}");
        };

        found
    }

    fn pass_on(&self, topic: &str, payload: &str, is_retained: bool) {
        let mut publish = Publish::new(topic, QoS::AtMostOnce, payload);

        publish.retain = is_retained;
        self.state.lock().take(&publish);
        self.news.send_replace(());
    }
}

fn as_pem(certificate: &[u8]) -> String {
    format!(
        "-----BEGIN CERTIFICATE-----\n{}\n-----END CERTIFICATE-----\n",
        STANDARD.encode(certificate)
    )
}

#[expect(deprecated)]
fn provider() -> Arc<CryptoProvider> {
    Arc::new(ring::default_provider())
}

impl State {
    fn take(&mut self, publish: &Publish) {
        let topic = String::from_utf8(publish.topic.to_vec()).unwrap();

        self.said.push(Said {
            topic: topic.clone(),
            payload: publish.payload.clone(),
            is_retained: publish.retain,
        });

        if publish.retain {
            if publish.payload.is_empty() {
                self.retained.remove(&topic);
            } else {
                self.retained.insert(topic.clone(), publish.payload.clone());
            }
        }

        for listener in self.listeners.values() {
            if listener.topics.contains(&topic) {
                let live = Publish::from_bytes(&*topic, QoS::AtMostOnce, publish.payload.clone());

                let _is_there = listener.sender.send(Packet::Publish(live));
            }
        }

        let answer = self.reactions.get(&topic).and_then(|reaction| {
            let payload = String::from_utf8_lossy(&publish.payload);

            reaction(&payload)
        });

        if let Some((topic, payload)) = answer {
            self.take(&Publish::new(topic, QoS::AtMostOnce, payload));
        }
    }

    fn lets_in(&self, connect: &Connect) -> bool {
        self.login.as_ref().is_none_or(|(user, password)| {
            connect.auth
                == ConnectAuth::UsernamePassword {
                    username: user.clone(),
                    password: Bytes::from(password.clone()),
                }
        })
    }
}

async fn serve(
    listener: TcpListener,
    encryption: Option<TlsAcceptor>,
    state: Arc<Mutex<State>>,
    news: watch::Sender<()>,
) {
    let mut connections = JoinSet::new();
    let mut number = 0;

    loop {
        let (stream, _) = listener.accept().await.unwrap();
        let (state, news) = (Arc::clone(&state), news.clone());

        number += 1;

        match encryption.clone() {
            None => {
                connections.spawn(attend(stream, number, state, news));
            }

            Some(encryption) => {
                connections.spawn(async move {
                    if let Ok(stream) = encryption.accept(stream).await {
                        attend(stream, number, state, news).await;
                    }
                });
            }
        }
    }
}

struct Leaves {
    number: u64,
    will: Option<LastWill>,
    state: Arc<Mutex<State>>,
    news: watch::Sender<()>,
}

impl Drop for Leaves {
    fn drop(&mut self) {
        let mut state = self.state.lock();

        state.listeners.remove(&self.number);

        if let Some(will) = self.will.take() {
            let mut publish = Publish::from_bytes(will.topic, will.qos, will.message);

            publish.retain = will.retain;
            state.take(&publish);
        }

        self.news.send_replace(());
    }
}

async fn attend<S: AsyncRead + AsyncWrite + Unpin>(
    mut stream: S,
    number: u64,
    state: Arc<Mutex<State>>,
    news: watch::Sender<()>,
) {
    let (sender, mut packets) = mpsc::unbounded_channel();
    let mut unread = BytesMut::new();
    let mut leaves = Leaves {
        number,
        will: None,
        state: Arc::clone(&state),
        news: news.clone(),
    };

    loop {
        loop {
            match Packet::read(&mut unread, LARGEST) {
                Ok(packet) => {
                    if !take_in(packet, &sender, &mut leaves) {
                        return;
                    }

                    news.send_replace(());
                }

                Err(mqttbytes::Error::InsufficientBytes(_)) => break,
                Err(error) => panic!("tillerd wrote no MQTT: {error}"),
            }
        }

        let is_deaf = state.lock().is_deaf;

        tokio::select! {
            read = stream.read_buf(&mut unread), if !is_deaf => {
                if !matches!(read, Ok(1..)) {
                    return;
                }
            }

            packet = packets.recv() => {
                let mut bytes = BytesMut::new();

                packet.unwrap().write(&mut bytes, LARGEST).unwrap();

                if stream.write_all(&bytes).await.is_err() || stream.flush().await.is_err() {
                    return;
                }
            }
        }
    }
}

fn take_in(packet: Packet, sender: &mpsc::UnboundedSender<Packet>, leaves: &mut Leaves) -> bool {
    let mut state = leaves.state.lock();

    let answer =
        match packet {
            Packet::Connect(connect) => {
                let code = if state.lets_in(&connect) {
                    leaves.will.clone_from(&connect.last_will);
                    state.listeners.insert(
                        leaves.number,
                        Listener {
                            topics: BTreeSet::new(),
                            sender: sender.clone(),
                        },
                    );

                    ConnectReturnCode::Success
                } else {
                    ConnectReturnCode::BadUserNamePassword
                };

                state.connected.push(connect);

                Packet::ConnAck(ConnAck::new(code, false))
            }

            Packet::Subscribe(subscribe) => {
                let mut kept = Vec::new();

                for filter in &subscribe.filters {
                    kept.extend(state.retained.get_key_value(&filter.path).map(
                        |(topic, payload)| {
                            let mut publish =
                                Publish::from_bytes(topic, QoS::AtMostOnce, payload.clone());

                            publish.retain = true;
                            Packet::Publish(publish)
                        },
                    ));

                    state
                        .listeners
                        .get_mut(&leaves.number)
                        .unwrap()
                        .topics
                        .insert(filter.path.clone());
                }

                let codes =
                    vec![SubscribeReasonCode::Success(QoS::AtMostOnce); subscribe.filters.len()];

                sender
                    .send(Packet::SubAck(SubAck::new(subscribe.pkid, codes)))
                    .unwrap();

                for publish in kept {
                    sender.send(publish).unwrap();
                }

                return true;
            }

            Packet::Unsubscribe(unsubscribe) => {
                let listener = state.listeners.get_mut(&leaves.number).unwrap();

                listener
                    .topics
                    .retain(|topic| !unsubscribe.topics.contains(topic));

                Packet::UnsubAck(UnsubAck::new(unsubscribe.pkid))
            }

            Packet::Publish(publish) => {
                let packet = publish.pkid;
                let qos = publish.qos;

                state.take(&publish);

                match qos {
                    QoS::AtMostOnce => return true,
                    QoS::AtLeastOnce => Packet::PubAck(PubAck::new(packet)),
                    QoS::ExactlyOnce => Packet::PubRec(PubRec::new(packet)),
                }
            }

            Packet::PubRel(release) => Packet::PubComp(PubComp::new(release.pkid)),
            Packet::PingReq => Packet::PingResp,

            Packet::Disconnect => {
                leaves.will = None;

                return false;
            }

            _ => return true,
        };

    sender.send(answer).unwrap();

    true
}
