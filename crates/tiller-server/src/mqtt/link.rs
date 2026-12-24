use std::{
    collections::{BTreeMap, VecDeque},
    convert::Infallible,
    io,
    path::Path,
    sync::Arc,
    time::{Duration, SystemTime},
};

use parking_lot::Mutex;
use rumqttc::{
    AsyncClient, Broker, Event, EventLoop, LastWill, MqttOptions, NetworkOptions, Outgoing, Packet,
    Publish, SubscribeReasonCode,
};
use tiller_config::{MqttEncryption, MqttQos, MqttSection};
use tokio::{
    task::spawn_blocking,
    time::{sleep, timeout},
};
use tokio_rustls::rustls::{
    RootCertStore,
    pki_types::{CertificateDer, pem::PemObject as _},
};
use uuid::Uuid;

use super::{
    Line, Message, MqttError, Sending, api::Api, hearing::Ears, line::quality, topics::Topics,
};
use crate::{
    App, Limits, WayOut, WayOutError,
    api_error::in_full,
    way_out::{Origin, Wire},
};

const OUR_NAME: &str = "tillerd";
const LETTERS_OF_CHANCE: usize = 12;
const ONLINE: &str = r#"{"server":"online"}"#;
const OFFLINE: &str = r#"{"server":"offline"}"#;

pub async fn keep(app: App, section: MqttSection, topics: Topics) -> Infallible {
    let (first_rest, longest_rest) = (
        app.limits().mqtt.again_after,
        app.limits().mqtt.again_after_at_most,
    );

    let mut number = 0;
    let mut rest = first_rest;

    loop {
        number += 1;

        let mut hangs_up = HangsUp {
            app: &app,
            came_about: false,
        };

        let ended = hold(&app, &section, &topics, number, &mut hangs_up).await;
        let came_about = hangs_up.came_about;

        drop(hangs_up);
        say_what_is_wrong(&app, &ended);

        if came_about {
            rest = first_rest;
        }

        sleep(rest).await;
        rest = (rest * 2).min(longest_rest);
    }
}

struct HangsUp<'a> {
    app: &'a App,
    came_about: bool,
}

impl Drop for HangsUp<'_> {
    fn drop(&mut self) {
        self.app.mqtt().line.send_replace(None);
    }
}

fn say_what_is_wrong(app: &App, error: &MqttError) {
    let why = in_full(error);
    let mut trouble = app.mqtt().trouble.lock();

    if trouble.as_ref() != Some(&why) {
        tracing::warn!(why, "the MQTT broker is not reached");
        *trouble = Some(why);
    }
}

async fn hold(
    app: &App,
    section: &MqttSection,
    topics: &Topics,
    number: u64,
    hangs_up: &mut HangsUp<'_>,
) -> MqttError {
    let (client, mut events) = match dial(app, section, topics).await {
        Ok(dialled) => dialled,
        Err(error) => return error,
    };

    match timeout(app.limits().mqtt.answer, let_in(&mut events)).await {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return error,
        Err(_) => return MqttError::Unavailable,
    }

    let line = Line {
        number,
        since: SystemTime::now(),
        client: client.clone(),
        largest: app.limits().mqtt.reply_bytes,
    };
    let subscriptions = Subscriptions::default();
    let api_request = topics.api_request();
    let mut api = Api::new(app, section, topics);

    let has_a_place_of_its_own = api.is_some().then_some(api_request.as_str());

    let welcomed = async {
        line.publish(Sending {
            topic: &topics.server_status(),
            payload: ONLINE.into(),
            qos: section.default_qos,
            is_retained: true,
        })
        .await?;

        if let Some(topic) = has_a_place_of_its_own {
            subscriptions
                .ask_for(&client, topic, section.api_qos)
                .await?;
        }

        Ok::<_, MqttError>(())
    };

    if let Err(error) = welcomed.await {
        return error;
    }

    tracing::info!(broker = section.host, "connected to the MQTT broker");
    app.mqtt().trouble.lock().take();
    app.mqtt().line.send_replace(Some(line.clone()));
    hangs_up.came_about = true;

    tokio::select! {
        error = listen(app, &line, &mut events, &subscriptions, api.as_mut()) => error,
        error = subscriptions.follow(&client, &app.mqtt().ears, has_a_place_of_its_own) => error,
    }
}

async fn dial(
    app: &App,
    section: &MqttSection,
    topics: &Topics,
) -> Result<(AsyncClient, EventLoop), MqttError> {
    let limits = app.limits();
    let client_id = match &section.client_id {
        Some(id) => id.clone(),
        None => ours_by_chance(),
    };

    let mut options = MqttOptions::new(client_id, Broker::tcp(section.host.clone(), section.port));

    options
        .set_clean_session(true)
        .set_keep_alive(in_whole_seconds(limits.mqtt.keep_alive))
        .set_max_packet_size(limits.mqtt.message_bytes, limits.mqtt.reply_bytes)
        .set_last_will(LastWill {
            topic: topics.server_status(),
            message: OFFLINE.into(),
            qos: quality(section.default_qos),
            retain: true,
        });

    if let Some(login) = &section.login {
        match &login.password {
            Some(password) => {
                options.set_credentials(login.user.clone(), password.reveal().to_owned());
            }

            None => {
                options.set_username(login.user.clone());
            }
        }
    }

    let authorities = match &section.encryption {
        Some(MqttEncryption {
            certificate: Some(path),
        }) => Some(authorities_in(path).await?),
        _ => None,
    };
    let origin = Origin {
        is_encrypted: section.encryption.is_some(),
        host: section.host.clone(),
        port: section.port,
    };

    let wire = connect(&app.mqtt().way_out, &origin, authorities, limits).await?;
    let wire = Mutex::new(Some(wire));

    options.set_socket_connector(move |_, _| {
        let wire = wire.lock().take();

        async move { wire.ok_or_else(|| io::Error::from(io::ErrorKind::NotConnected)) }
    });

    let (client, mut events) = AsyncClient::builder(options)
        .capacity(limits.mqtt.waiting_messages)
        .build();
    let mut network = NetworkOptions::new();

    network.set_connection_timeout(in_whole_seconds(limits.mqtt.answer).into());
    events.set_network_options(network);

    Ok((client, events))
}

async fn connect(
    way_out: &WayOut,
    origin: &Origin,
    authorities: Option<Arc<RootCertStore>>,
    limits: &Limits,
) -> Result<Box<dyn Wire>, MqttError> {
    let within = limits.mqtt.answer;

    let wire = timeout(within, way_out.connect_trusting(origin, authorities))
        .await
        .map_err(|_| WayOutError::TookTooLong {
            seconds: within.as_secs(),
        })??;

    Ok(wire)
}

async fn authorities_in(path: &Path) -> Result<Arc<RootCertStore>, MqttError> {
    let path = path.to_owned();

    spawn_blocking(move || read_authorities(&path))
        .await
        .map_err(|_| MqttError::Ending)?
        .map(Arc::new)
}

fn read_authorities(path: &Path) -> Result<RootCertStore, MqttError> {
    let unreadable = |source| MqttError::CertificateUnreadable {
        path: path.to_owned(),
        source,
    };

    let mut authorities = RootCertStore::empty();

    for certificate in CertificateDer::pem_file_iter(path).map_err(unreadable)? {
        authorities
            .add(certificate.map_err(unreadable)?)
            .map_err(|source| MqttError::CertificateUnfit {
                path: path.to_owned(),
                source,
            })?;
    }

    if authorities.is_empty() {
        Err(MqttError::CertificateMissing {
            path: path.to_owned(),
        })
    } else {
        Ok(authorities)
    }
}

async fn let_in(events: &mut EventLoop) -> Result<(), MqttError> {
    loop {
        if let Event::Incoming(Packet::ConnAck(_)) = events.poll().await? {
            return Ok(());
        }
    }
}

async fn listen(
    app: &App,
    line: &Line,
    events: &mut EventLoop,
    subscriptions: &Subscriptions,
    mut api: Option<&mut Api>,
) -> MqttError {
    loop {
        let publish = match events.poll().await {
            Ok(Event::Incoming(Packet::Publish(publish))) => publish,

            Ok(Event::Incoming(Packet::SubAck(answer))) => {
                subscriptions.are_answered(answer.pkid, &answer.return_codes);
                continue;
            }

            Ok(Event::Outgoing(Outgoing::Subscribe(packet))) => {
                subscriptions.are_sent_as(packet);
                continue;
            }

            Ok(_) => continue,
            Err(error) => return error.into(),
        };

        let Ok(topic) = str::from_utf8(&publish.topic) else {
            continue;
        };
        let message = message_of(&publish, line.number);

        app.mqtt().ears.tell(topic, &message);

        if let Some(api) = api.as_mut()
            && api.is_asked_at(topic)
        {
            api.take(app, line, &message).await;
        }
    }
}

fn message_of(publish: &Publish, line: u64) -> Message {
    Message {
        payload: publish.payload.clone(),
        is_retained: publish.retain,
        is_repeated: publish.dup,
        line,
    }
}

#[derive(Default)]
struct Subscriptions(Mutex<Asked>);

#[derive(Default)]
struct Asked {
    in_turn: VecDeque<String>,
    by_packet: BTreeMap<u16, String>,
}

impl Subscriptions {
    async fn ask_for(
        &self,
        client: &AsyncClient,
        topic: &str,
        qos: MqttQos,
    ) -> Result<(), MqttError> {
        self.0.lock().in_turn.push_back(topic.to_owned());

        client
            .subscribe(topic, quality(qos))
            .await
            .map_err(|_| MqttError::NotConnected)
    }

    fn are_sent_as(&self, packet: u16) {
        let mut asked = self.0.lock();

        if let Some(topic) = asked.in_turn.pop_front() {
            asked.by_packet.insert(packet, topic);
        }
    }

    fn are_answered(&self, packet: u16, codes: &[SubscribeReasonCode]) {
        let Some(topic) = self.0.lock().by_packet.remove(&packet) else {
            return;
        };

        if codes.contains(&SubscribeReasonCode::Failure) {
            tracing::warn!(topic, "the MQTT broker does not let us hear that");
        }
    }

    async fn follow(
        &self,
        client: &AsyncClient,
        ears: &Ears,
        has_a_place_of_its_own: Option<&str>,
    ) -> MqttError {
        let mut present = BTreeMap::<String, MqttQos>::new();

        loop {
            let mut wanted = ears.wanted();

            wanted.retain(|topic, _| Some(topic.as_str()) != has_a_place_of_its_own);

            for topic in present.keys().filter(|topic| !wanted.contains_key(*topic)) {
                if client.unsubscribe(topic.as_str()).await.is_err() {
                    return MqttError::NotConnected;
                }
            }

            for (topic, qos) in &wanted {
                if present.get(topic) != Some(qos)
                    && let Err(error) = self.ask_for(client, topic, *qos).await
                {
                    return error;
                }
            }

            present = wanted;
            ears.change().await;
        }
    }
}

fn ours_by_chance() -> String {
    let chance = Uuid::new_v4().simple().to_string();

    format!("{OUR_NAME}{}", &chance[..LETTERS_OF_CHANCE])
}

fn in_whole_seconds(duration: Duration) -> u16 {
    duration.as_secs().try_into().unwrap_or(u16::MAX).max(1)
}
