use std::{
    collections::{BTreeMap, HashMap},
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
};

use parking_lot::Mutex;
use serde_json::{Map, Value, json};
use tiller_firmware::{FirmwareError, Registration, RemoteCalls};
use tiller_protocol::{
    Notification,
    calls::{
        extensions::{AgentEvent, AgentInfo},
        server::ClientKind,
    },
};
use tokio::{sync::oneshot, time::timeout};

use crate::{ApiError, App, Client, Connection, access::Purpose};

const CONNECTED: &str = "connected";
const DISCONNECTED: &str = "disconnected";

enum Reply {
    Result(Value),
    Error(Value),
    TooLarge,
}

impl Reply {
    fn read(mut message: Map<String, Value>) -> Self {
        let error = message.remove("error").unwrap_or_default();

        match message.remove("result") {
            Some(result) if error.is_null() => Self::Result(result),
            _ => Self::Error(error),
        }
    }
}

#[derive(Default)]
struct Affairs {
    has_left: bool,
    waiting: HashMap<u64, oneshot::Sender<Reply>>,
    methods: Vec<Registration>,
}

struct Agent {
    connection: Arc<Connection>,
    info: AgentInfo,
    affairs: Mutex<Affairs>,
}

impl Agent {
    fn is_here(&self, app: &App) -> bool {
        let is_admitted = app
            .access()
            .admit(&self.connection.visitor(), Purpose::Listen)
            .is_ok();

        is_admitted && app.connections().get(self.connection.id()).is_some()
    }

    fn wait_for(self: &Arc<Self>, id: u64, limit: usize) -> Result<Waiting, ApiError> {
        let mut affairs = self.affairs.lock();

        if affairs.has_left {
            return Err(ApiError::AgentMissing(self.info.name.clone()));
        }

        if affairs.waiting.len() >= limit {
            return Err(ApiError::AgentBusy {
                agent: self.info.name.clone(),
                limit,
            });
        }

        let (sender, reply) = oneshot::channel();

        affairs.waiting.insert(id, sender);

        Ok(Waiting {
            agent: Arc::clone(self),
            id,
            reply,
        })
    }

    fn end_its_affairs(&self) {
        let ended = {
            let mut affairs = self.affairs.lock();

            affairs.has_left = true;

            (
                std::mem::take(&mut affairs.waiting),
                std::mem::take(&mut affairs.methods),
            )
        };

        drop(ended);
    }

    fn says(&self, event: &str, data: Option<Value>) -> Notification {
        Notification::AgentEvent {
            event: AgentEvent {
                agent: self.info.name.clone(),
                event: event.to_owned(),
                data,
            },
        }
    }
}

struct Waiting {
    agent: Arc<Agent>,
    id: u64,
    reply: oneshot::Receiver<Reply>,
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.agent.affairs.lock().waiting.remove(&self.id);
    }
}

#[derive(Default)]
pub struct Agents {
    present: Mutex<BTreeMap<String, Arc<Agent>>>,
    last_call: AtomicU64,
}

impl Agents {
    pub fn join(&self, app: &App, connection: &Arc<Connection>) -> Result<(), ApiError> {
        let Some(info) = connection.client().map(described) else {
            return Ok(());
        };

        let agent = Arc::new(Agent {
            connection: Arc::clone(connection),
            info,
            affairs: Mutex::default(),
        });

        let displaced = {
            let mut present = self.present.lock();
            let name = &agent.info.name;

            if present.get(name).is_some_and(|holder| holder.is_here(app)) {
                return Err(ApiError::AgentNameTaken(name.clone()));
            }

            present.insert(name.clone(), Arc::clone(&agent))
        };

        if let Some(displaced) = displaced {
            say_goodbye_to(&displaced, app);
        }

        app.notify_others(connection, &agent.says(CONNECTED, Some(json!(agent.info))));

        Ok(())
    }

    fn leave(&self, app: &App, connection: &Connection) {
        let left = {
            let mut present = self.present.lock();

            connection.client().and_then(|client| {
                present
                    .get(&client.name)
                    .is_some_and(|agent| agent.connection.id() == connection.id())
                    .then(|| present.remove(&client.name))?
            })
        };

        if let Some(agent) = left {
            say_goodbye_to(&agent, app);
        }
    }

    pub fn list(&self, app: &App) -> Vec<AgentInfo> {
        self.present
            .lock()
            .values()
            .filter(|agent| agent.is_here(app))
            .map(|agent| agent.info.clone())
            .collect()
    }

    pub async fn ask(
        &self,
        app: &App,
        name: &str,
        method: &str,
        arguments: Option<Value>,
    ) -> Result<Value, ApiError> {
        let limits = app.limits();
        let agent = self
            .named(app, name)
            .ok_or_else(|| ApiError::AgentMissing(name.to_owned()))?;
        let id = self.last_call.fetch_add(1, Ordering::Relaxed) + 1;

        let mut waiting = agent.wait_for(id, limits.calls_per_agent)?;

        let mut request = request_for(method, arguments);

        request["id"] = json!(id);
        agent.connection.put_to_client(&request);

        match timeout(limits.agent_answer, &mut waiting.reply).await {
            Ok(Ok(Reply::Result(result))) => Ok(result),

            Ok(Ok(Reply::Error(error))) => Err(ApiError::AgentRefused {
                agent: name.to_owned(),
                error,
            }),

            Ok(Ok(Reply::TooLarge)) => Err(ApiError::AgentAnswerTooLarge {
                agent: name.to_owned(),
                limit: limits.agent_answer_bytes,
            }),

            Ok(Err(_)) => Err(ApiError::AgentLeft(name.to_owned())),

            Err(_) => Err(ApiError::AgentTookTooLong {
                agent: name.to_owned(),
                seconds: limits.agent_answer.as_secs(),
            }),
        }
    }

    pub fn take_answer(
        &self,
        app: &App,
        connection: &Connection,
        id: &Value,
        message: Map<String, Value>,
        size: usize,
    ) {
        let waiting = self
            .behind(app, connection)
            .zip(id.as_u64())
            .and_then(|(agent, id)| agent.affairs.lock().waiting.remove(&id));

        let Some(waiting) = waiting else {
            tracing::debug!(
                connection = connection.id(),
                "an answer nobody waits for is dropped"
            );

            return;
        };

        let reply = if size > app.limits().agent_answer_bytes {
            Reply::TooLarge
        } else {
            Reply::read(message)
        };

        let _ = waiting.send(reply);
    }

    pub fn send_event(
        &self,
        app: &App,
        connection: &Connection,
        event: &str,
        data: Option<Value>,
    ) -> Result<(), ApiError> {
        let agent = self
            .behind(app, connection)
            .ok_or(ApiError::EventsAreAgents)?;

        if [CONNECTED, DISCONNECTED].contains(&event) {
            return Err(ApiError::EventReserved(event.to_owned()));
        }

        app.notify_others(connection, &agent.says(event, data));

        Ok(())
    }

    pub fn register_method(
        &self,
        app: &App,
        connection: &Connection,
        method: String,
    ) -> Result<(), ApiError> {
        let agent = self
            .behind(app, connection)
            .ok_or(ApiError::MethodsAreAgents)?;
        let limit = app.limits().methods_per_agent;

        let mut affairs = agent.affairs.lock();

        if affairs.has_left {
            return Err(ApiError::MethodsAreAgents);
        }

        if affairs.methods.len() >= limit {
            return Err(ApiError::TooManyAgentMethods { limit });
        }

        let (registration, calls) = app.firmware().register_remote_method(&method)?.split();

        affairs.methods.push(registration);
        tokio::spawn(pass_on(app.clone(), Arc::clone(&agent), method, calls));

        Ok(())
    }

    fn named(&self, app: &App, name: &str) -> Option<Arc<Agent>> {
        let agent = self.present.lock().get(name).cloned()?;

        agent.is_here(app).then_some(agent)
    }

    fn behind(&self, app: &App, connection: &Connection) -> Option<Arc<Agent>> {
        let name = connection.client()?.name;

        self.named(app, &name)
            .filter(|agent| agent.connection.id() == connection.id())
    }
}

pub struct Leaving {
    app: App,
    connection: Arc<Connection>,
}

impl Leaving {
    pub fn of(app: &App, connection: &Arc<Connection>) -> Self {
        Self {
            app: app.clone(),
            connection: Arc::clone(connection),
        }
    }
}

impl Drop for Leaving {
    fn drop(&mut self) {
        self.app.agents().leave(&self.app, &self.connection);
    }
}

async fn pass_on(app: App, agent: Arc<Agent>, method: String, mut calls: RemoteCalls) {
    loop {
        match calls.next().await {
            Ok(arguments) if agent.is_here(&app) => {
                let request = request_for(&method, Some(Value::Object(arguments)));

                agent.connection.put_to_client(&request);
            }

            Ok(_) => {}

            Err(error @ FirmwareError::Missed { .. }) => {
                tracing::warn!(method, %error, "an agent was not told of every call");
            }

            Err(_) => return,
        }
    }
}

fn say_goodbye_to(agent: &Agent, app: &App) {
    agent.end_its_affairs();
    app.notify_others(&agent.connection, &agent.says(DISCONNECTED, None));
}

fn request_for(method: &str, arguments: Option<Value>) -> Value {
    let mut request = json!({"jsonrpc": "2.0", "method": method});

    let says_something = |arguments: &Value| match arguments {
        Value::Object(fields) => !fields.is_empty(),
        Value::Array(items) => !items.is_empty(),
        _ => false,
    };

    if let Some(arguments) = arguments.filter(says_something) {
        request["params"] = arguments;
    }

    request
}

fn described(client: Client) -> AgentInfo {
    AgentInfo {
        name: client.name,
        version: client.version,
        kind: ClientKind::Agent,
        url: client.url,
    }
}
