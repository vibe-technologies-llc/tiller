use std::{net::SocketAddr, sync::Arc, time::Duration};

use futures_util::{SinkExt as _, StreamExt as _};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tempfile::TempDir;
use tiller_config::{Config, ConfigFile, Overrides};
use tiller_protocol::Notification;
use tiller_server::{
    ApiError, App, Context, Ended, Limits, RecentLog, Registry, Route, ServerError, serve,
};
use tiller_store::{Bounds, Store, StoreError};
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpListener, TcpStream},
    sync::{Semaphore, oneshot},
    task::JoinHandle,
    time::timeout,
};
use tokio_tungstenite::{
    WebSocketStream, client_async,
    tungstenite::{
        self, Message,
        client::IntoClientRequest as _,
        http::{HeaderValue, StatusCode},
        protocol::frame::coding::CloseCode,
    },
};

const PATIENCE: Duration = Duration::from_secs(10);

const NO_KLIPPER: &str = "/nonexistent/klippy.sock";

const SLOW: &str = "server.test.slow";
const NOTE: &str = "server.test.note";
const ECHO: &str = "server.test.echo";
const PANIC: &str = "server.test.panic";

#[derive(Deserialize)]
struct NoParams {}

#[derive(Deserialize)]
struct Note {
    text: String,
}

#[derive(Deserialize, Serialize)]
struct Echo {
    count: Option<u32>,
    raw: Option<bool>,
    speed: Option<f64>,
    names: Option<Vec<String>>,
    value: Option<Value>,
}

struct Server {
    app: App,
    address: SocketAddr,
    gate: Arc<Semaphore>,
    notes: Arc<Mutex<Vec<String>>>,
    stop: oneshot::Sender<()>,
    running: JoinHandle<Result<Ended, ServerError>>,
    data: TempDir,
}

impl Server {
    async fn start() -> Self {
        Self::start_with(Config::default(), Limits::default()).await
    }

    async fn start_with(file: impl Into<ConfigFile>, limits: Limits) -> Self {
        Self::start_in(tempfile::tempdir().unwrap(), file, limits).await
    }

    async fn start_in(data: TempDir, file: impl Into<ConfigFile>, limits: Limits) -> Self {
        let mut file = file.into();

        file.config.files.data = Some(data.path().to_owned());
        file.config.files.klipper = Some(data.path().join("klipper"));
        file.config.klippy.socket = Some(NO_KLIPPER.into());

        let gate = Arc::new(Semaphore::new(0));
        let notes = Arc::new(Mutex::new(Vec::new()));

        let registry = endpoints(gate.clone(), notes.clone());

        let app = App::assemble(file, registry, limits).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let (stop, stopped) = oneshot::channel();

        let running = tokio::spawn(serve(app.clone(), listener, async {
            let _ = stopped.await;
        }));

        Self {
            app,
            address,
            gate,
            notes,
            stop,
            running,
            data,
        }
    }

    async fn restarted(self) -> Self {
        let Self {
            app,
            stop,
            running,
            data,
            ..
        } = self;

        stop.send(()).unwrap();
        timeout(PATIENCE, running).await.unwrap().unwrap().unwrap();
        drop(app);

        timeout(PATIENCE, async {
            while Store::open(data.path(), Bounds::default()).is_err() {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();

        Self::start_in(data, Config::default(), Limits::default()).await
    }

    async fn connect(&self) -> Client {
        self.connect_from(None).await.unwrap()
    }

    async fn connect_from(&self, origin: Option<&str>) -> Result<Client, tungstenite::Error> {
        let mut request = format!("ws://{}/websocket", self.address)
            .into_client_request()
            .unwrap();

        if let Some(origin) = origin {
            let origin = HeaderValue::from_str(origin).unwrap();

            request.headers_mut().insert("origin", origin);
        }

        let stream = TcpStream::connect(self.address).await.unwrap();
        let (socket, _) = client_async(request, stream).await?;

        Ok(Client { socket })
    }

    async fn http(&self, head: &str, headers: &[(&str, &str)], body: &str) -> Reply {
        let mut request = format!(
            "{head} HTTP/1.1\r\nhost: {}\r\nconnection: close\r\ncontent-length: {}\r\n",
            self.address,
            body.len()
        );

        for (name, value) in headers {
            request.extend([name, ": ", value, "\r\n"]);
        }

        request.push_str("\r\n");
        request.push_str(body);

        let mut stream = TcpStream::connect(self.address).await.unwrap();
        let mut answer = String::new();

        stream.write_all(request.as_bytes()).await.unwrap();
        timeout(PATIENCE, stream.read_to_string(&mut answer))
            .await
            .unwrap()
            .unwrap();

        let (head, body) = answer.split_once("\r\n\r\n").unwrap();

        Reply {
            status: head.split(' ').nth(1).unwrap().parse().unwrap(),
            head: head.to_lowercase(),
            text: body.to_owned(),
        }
    }

    async fn json(&self, path: &str, body: &str) -> Reply {
        let kind = [("content-type", "application/json")];

        self.http(&format!("POST {path}"), &kind, body).await
    }

    async fn until(&self, holds: impl Fn(&Self) -> bool) {
        timeout(PATIENCE, async {
            while !holds(self) {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();
    }
}

fn endpoints(gate: Arc<Semaphore>, notes: Arc<Mutex<Vec<String>>>) -> Registry {
    let mut registry = Registry::default();
    let slow_notes = notes.clone();

    let slow = move |_: Context, _: NoParams| {
        let gate = gate.clone();
        let notes = slow_notes.clone();

        async move {
            gate.acquire().await.unwrap().forget();
            notes.lock().push("slow is done".to_owned());

            Ok::<_, ApiError>("ok")
        }
    };

    let note = move |_: Context, note: Note| {
        let notes = notes.clone();

        async move {
            notes.lock().push(note.text);
            tokio::task::yield_now().await;

            Ok::<_, ApiError>("ok")
        }
    };

    let echo = async |_: Context, echo: Echo| Ok::<_, ApiError>(echo);
    let echoed = echo;

    registry
        .add(SLOW, Some(Route::post("/server/test/slow")), slow)
        .unwrap();
    registry
        .add(NOTE, Some(Route::post("/server/test/note")), note)
        .unwrap();
    registry
        .add(ECHO, Some(Route::get("/server/test/echo")), echo)
        .unwrap();
    registry
        .add(
            "server.test.post_echo",
            Some(Route::post("/server/test/echo")),
            echoed,
        )
        .unwrap();
    registry
        .add(PANIC, Some(Route::get("/server/test/panic")), panicking)
        .unwrap();

    registry
}

async fn panicking(_context: Context, _params: NoParams) -> Result<(), ApiError> {
    tokio::task::yield_now().await;

    panic!("on purpose")
}

struct Reply {
    status: u16,
    head: String,
    text: String,
}

impl Reply {
    fn json(&self) -> Value {
        serde_json::from_str(&self.text).unwrap()
    }
}

struct Client {
    socket: WebSocketStream<TcpStream>,
}

impl Client {
    async fn send(&mut self, message: Value) {
        self.send_text(&message.to_string()).await;
    }

    async fn send_text(&mut self, text: &str) {
        self.socket.send(Message::text(text)).await.unwrap();
    }

    async fn call(&mut self, id: u32, method: &str, params: Value) {
        self.send(json!({"jsonrpc": "2.0", "method": method, "params": params, "id": id}))
            .await;
    }

    async fn next(&mut self) -> Option<Message> {
        loop {
            match timeout(PATIENCE, self.socket.next()).await.unwrap() {
                Some(Ok(Message::Ping(_) | Message::Pong(_))) => {}
                Some(Ok(message)) => return Some(message),
                Some(Err(_)) | None => return None,
            }
        }
    }

    async fn receive(&mut self) -> Value {
        match self.next().await {
            Some(Message::Text(text)) => serde_json::from_str(&text).unwrap(),
            other => panic!("a text frame was expected, not {other:?}"),
        }
    }

    async fn ask(&mut self, method: &str, params: Value) -> Value {
        self.call(1, method, params).await;

        self.receive().await
    }
}

fn assert_like_the_documented(reply: &Value, documented: &Value) {
    for (field, example) in documented.as_object().unwrap() {
        let ours = &reply[field];

        assert_eq!(
            std::mem::discriminant(ours),
            std::mem::discriminant(example),
            "{field} is {ours}"
        );
    }
}

#[tokio::test]
async fn a_slow_call_holds_up_nothing() {
    let server = Server::start().await;
    let mut client = server.connect().await;

    client.call(1, SLOW, json!({})).await;
    client.call(2, "server.info", json!({})).await;

    assert_eq!(client.receive().await["id"], 2);

    server.gate.add_permits(1);

    assert_eq!(
        client.receive().await,
        json!({"jsonrpc": "2.0", "result": "ok", "id": 1})
    );
}

#[tokio::test]
async fn calls_start_in_the_order_they_came() {
    let server = Server::start().await;
    let mut client = server.connect().await;
    let sent: Vec<String> = (0..500).map(|index| index.to_string()).collect();

    for text in &sent {
        client.call(1, NOTE, json!({"text": text})).await;
    }

    for _ in &sent {
        assert_eq!(client.receive().await["result"], "ok");
    }

    assert_eq!(*server.notes.lock(), sent);
}

#[tokio::test]
async fn a_batch_is_answered_as_one_and_runs_side_by_side() {
    let server = Server::start().await;
    let mut client = server.connect().await;

    client
        .send(json!([
            {"jsonrpc": "2.0", "method": SLOW, "id": "slow"},
            {"jsonrpc": "2.0", "method": NOTE, "params": {"text": "beside it"}, "id": 2.5},
            {"jsonrpc": "2.0", "method": NOTE, "params": {"text": "no id"}},
            {"jsonrpc": "2.0", "method": "server.nothing", "id": 3},
            {"method": "server.info", "id": 4},
            7
        ]))
        .await;
    server.until(|server| server.notes.lock().len() == 2).await;

    server.gate.add_permits(1);

    assert_eq!(
        client.receive().await,
        json!([
            {"jsonrpc": "2.0", "result": "ok", "id": "slow"},
            {"jsonrpc": "2.0", "result": "ok", "id": 2.5},
            {"jsonrpc": "2.0", "error": {"code": -32601, "message": "Method not found"}, "id": 3},
            {"jsonrpc": "2.0", "error": {"code": -32600, "message": "Invalid Request"}, "id": 4},
            {"jsonrpc": "2.0", "error": {"code": -32600, "message": "Invalid Request"}, "id": null}
        ])
    );
}

#[tokio::test]
async fn a_message_that_is_no_call_is_refused_with_moonrakers_code() {
    let server = Server::start().await;
    let mut client = server.connect().await;

    let cases = [
        ("{", -32700, "Parse error", Value::Null),
        (
            r#"{"jsonrpc": "1.0", "method": "server.info", "id": 1}"#,
            -32600,
            "Invalid Request",
            json!(1),
        ),
        (
            r#"{"jsonrpc": "2.0", "method": 5, "id": 1}"#,
            -32600,
            "Invalid Request",
            json!(1),
        ),
        (
            r#"{"jsonrpc": "2.0", "method": "server.info", "params": [1], "id": 1}"#,
            -32602,
            "Invalid params:",
            json!(1),
        ),
        (
            r#"{"jsonrpc": "2.0", "method": "server.test.note", "id": 1}"#,
            400,
            "No data for argument: text",
            json!(1),
        ),
    ];

    for (sent, code, message, id) in cases {
        client.send_text(sent).await;

        assert_eq!(
            client.receive().await,
            json!({"jsonrpc": "2.0", "error": {"code": code, "message": message}, "id": id})
        );
    }
}

#[tokio::test]
async fn an_answer_to_nothing_and_a_call_without_an_id_get_no_reply() {
    let server = Server::start().await;
    let mut client = server.connect().await;

    client
        .send(json!({"jsonrpc": "2.0", "result": 1, "id": 9}))
        .await;
    client
        .send(json!({"jsonrpc": "2.0", "method": NOTE, "params": {"text": "heard"}}))
        .await;

    assert_eq!(client.ask("server.info", json!({})).await["id"], 1);
    assert_eq!(*server.notes.lock(), ["heard"]);
}

#[tokio::test]
async fn a_notification_reaches_every_client() {
    let server = Server::start().await;
    let mut first = server.connect().await;
    let mut second = server.connect().await;

    server
        .until(|server| server.app.connections().count() == 2)
        .await;
    server.app.notify(&Notification::GcodeResponse {
        line: "response message".to_owned(),
    });
    server.app.notify(&Notification::KlippyReady);

    for client in [&mut first, &mut second] {
        assert_eq!(
            client.receive().await,
            json!({
                "jsonrpc": "2.0",
                "method": "notify_gcode_response",
                "params": ["response message"]
            })
        );
        assert_eq!(
            client.receive().await,
            json!({"jsonrpc": "2.0", "method": "notify_klippy_ready"})
        );
    }
}

#[tokio::test]
async fn a_client_that_never_reads_is_dropped_while_another_goes_on() {
    let limits = Limits {
        unread_notifications: 16,
        unread_replies: 16,
        ..Limits::default()
    };
    let server = Server::start_with(Config::default(), limits).await;
    let _never_reads = server.connect().await;
    let mut reads = server.connect().await;

    server
        .until(|server| server.app.connections().count() == 2)
        .await;

    let line = "x".repeat(256 * 1024);
    let mut sent = 0;

    while server.app.connections().count() == 2 {
        server
            .app
            .notify(&Notification::GcodeResponse { line: line.clone() });
        sent += 1;

        assert!(sent < 1000);
        assert_eq!(reads.receive().await["method"], "notify_gcode_response");
    }

    let info = reads.ask("server.info", json!({})).await;

    assert_eq!(info["result"]["websocket_count"], 1);
}

#[tokio::test]
async fn a_client_gone_silent_is_dropped_and_one_that_answers_pings_is_not() {
    let limits = Limits {
        ping_every: Duration::from_millis(50),
        silence: Duration::from_millis(500),
        ..Limits::default()
    };
    let server = Server::start_with(Config::default(), limits).await;
    let mut answers = server.connect().await;

    server
        .until(|server| server.app.connections().count() == 1)
        .await;

    let mut silent = server.connect().await;
    let mut heard = Vec::new();

    tokio::select! {
        read = silent.socket.get_mut().read_to_end(&mut heard) => {
            let _ = read;
        }

        message = answers.next() => panic!("nothing was expected, not {message:?}"),
    }

    assert_ne!(heard.len(), 0);
    assert_eq!(
        answers.ask("server.info", json!({})).await["result"]["websocket_count"],
        1
    );
}

#[tokio::test]
async fn a_call_already_started_outlives_its_client() {
    let server = Server::start().await;
    let mut client = server.connect().await;

    client.call(1, SLOW, json!({})).await;
    client.ask("server.info", json!({})).await;
    drop(client);
    server
        .until(|server| server.app.connections().count() == 0)
        .await;
    server.gate.add_permits(1);

    server.until(|server| server.notes.lock().len() == 1).await;
}

#[tokio::test]
async fn more_clients_than_allowed_are_refused() {
    let limits = Limits {
        connections: 1,
        ..Limits::default()
    };
    let server = Server::start_with(Config::default(), limits).await;
    let _first = server.connect().await;

    assert_eq!(refusal(server.connect_from(None).await), 503);
}

fn refusal(connected: Result<Client, tungstenite::Error>) -> StatusCode {
    match connected {
        Err(tungstenite::Error::Http(response)) => response.status(),
        Err(other) => panic!("a refusal was expected, not {other}"),
        Ok(_) => panic!("a refusal was expected"),
    }
}

fn config_allowing(origin: &str) -> Config {
    let mut config = Config::default();

    config.server.allowed_origins = vec![origin.to_owned().try_into().unwrap()];

    config
}

#[tokio::test]
async fn a_page_from_elsewhere_cannot_open_a_websocket() {
    let config = config_allowing("http://*.lan:*");
    let server = Server::start_with(config, Limits::default()).await;
    let own = format!("http://{}", server.address);

    for foreign in [
        "http://evil.example",
        "null",
        "http://a.lan.evil.example:80",
    ] {
        assert_eq!(refusal(server.connect_from(Some(foreign)).await), 403);
    }

    for welcome in [None, Some(own.as_str()), Some("http://mainsail.lan:8080")] {
        assert!(server.connect_from(welcome).await.is_ok(), "{welcome:?}");
    }
}

#[tokio::test]
async fn a_page_from_elsewhere_cannot_send_a_form() {
    let server =
        Server::start_with(config_allowing("http://mainsail.lan"), Limits::default()).await;
    let form = ("content-type", "application/x-www-form-urlencoded");
    let send = "POST /server/test/note";

    let foreign = [form, ("origin", "http://evil.example")];
    let listed = [form, ("origin", "http://mainsail.lan")];
    let refused = server.http(send, &foreign, "text=evil").await;
    let taken = server.http(send, &listed, "text=good").await;

    assert_eq!(refused.status, 403);
    assert!(!refused.head.contains("access-control-allow-origin"));
    assert_eq!(taken.status, 200);
    assert!(
        taken
            .head
            .contains("access-control-allow-origin: http://mainsail.lan")
    );
    assert!(taken.head.contains("vary: origin"));
    assert_eq!(*server.notes.lock(), ["good"]);
}

#[tokio::test]
async fn a_preflight_is_answered_for_listed_origins_only() {
    let server =
        Server::start_with(config_allowing("http://mainsail.lan"), Limits::default()).await;
    let asks = ("access-control-request-method", "POST");
    let send = "OPTIONS /server/test/note";

    let listed = server
        .http(send, &[asks, ("origin", "http://mainsail.lan")], "")
        .await;
    let foreign = server
        .http(send, &[asks, ("origin", "http://evil.example")], "")
        .await;

    assert_eq!(listed.status, 204);
    assert!(listed.head.contains("access-control-allow-headers"));
    assert!(listed.head.contains("access-control-allow-methods"));
    assert_eq!(foreign.status, 403);
}

#[tokio::test]
async fn http_takes_its_arguments_in_every_form() {
    let server = Server::start().await;
    let form = [("content-type", "application/x-www-form-urlencoded")];
    let result = json!({"result": {
        "count": 5,
        "raw": true,
        "speed": 1.5,
        "names": ["a", "b"],
        "value": null
    }});

    let plain = server
        .http(
            "GET /server/test/echo?count=5&raw=true&speed=1.5&names=a,b",
            &[],
            "",
        )
        .await;
    let hinted = server
        .http(
            "GET /server/test/echo?count:int=5&raw:bool=true&speed:float=1.5\
             &names:json=%5B%22a%22%2C%22b%22%5D",
            &[],
            "",
        )
        .await;
    let formed = server
        .http(
            "POST /server/test/echo?count=9",
            &form,
            "count=5&raw=True&speed=1.5&names=a%2Cb",
        )
        .await;
    let body = server
        .json(
            "/server/test/echo?count=9&raw=true",
            r#"{"count": 5, "speed": 1.5, "names": ["a", "b"]}"#,
        )
        .await;

    for reply in [plain, hinted, formed, body] {
        assert_eq!(reply.status, 200);
        assert_eq!(reply.json(), result);
    }
}

#[tokio::test]
async fn http_errors_carry_moonrakers_status_and_words() {
    let server = Server::start().await;

    let cases = [
        (
            server.http("GET /server/nothing", &[], "").await,
            404,
            "Not Found",
        ),
        (
            server.http("GET /server/test/note", &[], "").await,
            405,
            "Method Not Allowed",
        ),
        (
            server.http("POST /server/test/note", &[], "").await,
            400,
            "No data for argument: text",
        ),
        (
            server
                .http("GET /server/test/echo?count=many", &[], "")
                .await,
            400,
            "Unable to convert argument [count] to <class 'int'>: value received: many",
        ),
        (
            server.json("/server/test/note?text=a", "{").await,
            400,
            "Error Parsing Request Arguments. Is the Content-Type correct?",
        ),
        (
            server.http("GET /server/test/panic", &[], "").await,
            500,
            "Internal Server Error",
        ),
    ];

    for (reply, code, message) in cases {
        assert_eq!(reply.status, code);
        assert_eq!(
            reply.json(),
            json!({"error": {"code": code, "message": message}})
        );
    }
}

#[tokio::test]
async fn a_body_past_the_limit_is_refused() {
    let limits = Limits {
        request_bytes: 64,
        ..Limits::default()
    };
    let server = Server::start_with(Config::default(), limits).await;
    let reply = server
        .json("/server/test/echo", &json!("x".repeat(100)).to_string())
        .await;

    assert_eq!(reply.status, 413);
    assert_eq!(reply.json()["error"]["code"], 413);
}

#[tokio::test]
async fn a_panicking_handler_costs_only_its_own_call() {
    let server = Server::start().await;
    let mut client = server.connect().await;

    assert_eq!(
        client.ask(PANIC, json!({})).await["error"],
        json!({"code": 500, "message": "Internal Server Error"})
    );
    assert!(client.ask("server.info", json!({})).await["result"].is_object());
}

#[tokio::test]
async fn json_rpc_over_http_is_the_same_dispatch_without_a_connection() {
    let server = Server::start().await;
    let ask = async |body: &str| server.json("/server/jsonrpc", body).await;

    let info = ask(r#"{"jsonrpc": "2.0", "method": "server.info", "id": 5153}"#).await;
    let batch = ask(r#"[{"jsonrpc": "2.0", "method": "server.info", "id": 1}]"#).await;
    let broken = ask("{").await;
    let silent =
        ask(r#"{"jsonrpc": "2.0", "method": "server.test.note", "params": {"text": "a"}}"#).await;
    let socket_only = ask(r#"{"jsonrpc": "2.0", "method": "server.websocket.id", "id": 1}"#).await;
    let untyped = server.http("POST /server/jsonrpc", &[], "{}").await;

    assert_eq!(info.status, 200);
    assert_eq!(info.json()["id"], 5153);
    assert_eq!(info.json()["result"]["klippy_state"], "disconnected");
    assert_eq!(batch.json()[0]["id"], 1);
    assert_eq!(broken.status, 200);
    assert_eq!(broken.json()["error"]["code"], -32700);
    assert_eq!((silent.status, silent.text.as_str()), (200, ""));
    assert_eq!(
        socket_only.json()["error"],
        json!({"code": -32601, "message": "Method not found for transport HTTP"})
    );
    assert_eq!(untyped.status, 400);
}

#[tokio::test]
async fn a_client_introduces_itself_once_and_is_remembered() {
    let server = Server::start().await;
    let mut client = server.connect().await;
    let mut introduction = json!({
        "client_name": "moontest",
        "version": "0.0.1",
        "type": "toaster",
        "url": "http://moontest.example",
        "access_token": null,
        "api_key": ""
    });

    let odd = client
        .ask("server.connection.identify", introduction.clone())
        .await;

    introduction["type"] = json!("Web");

    let known = client
        .ask("server.connection.identify", introduction.clone())
        .await;
    let again = client.ask("server.connection.identify", introduction).await;
    let id = client.ask("server.websocket.id", json!({})).await;

    assert_eq!(
        odd["error"],
        json!({"code": 400, "message": "Invalid Client Type: toaster"})
    );

    assert_like_the_documented(&known["result"], &json!({"connection_id": 1_730_367_696}));

    assert_eq!(again["error"]["code"], 400);

    assert_like_the_documented(&id["result"], &json!({"websocket_id": 1_730_367_696}));

    assert_eq!(
        id["result"]["websocket_id"],
        known["result"]["connection_id"]
    );

    let connection = server.app.connections().all().remove(0);
    let remembered = connection.client().unwrap();

    assert_eq!(remembered.name, "moontest");
    assert_eq!(remembered.version, "0.0.1");
    assert_eq!(remembered.url, "http://moontest.example");
}

#[tokio::test]
async fn server_info_has_the_documented_shape_and_counts_the_clients() {
    let server = Server::start().await;
    let mut client = server.connect().await;
    let _another = server.connect().await;

    server
        .until(|server| server.app.connections().count() == 2)
        .await;

    let info = client.ask("server.info", json!({})).await;

    assert_eq!(info["result"]["websocket_count"], 2);

    assert_like_the_documented(
        &info["result"],
        &json!({
            "klippy_connected": true,
            "klippy_state": "ready",
            "components": ["database"],
            "failed_components": [],
            "registered_directories": ["config"],
            "warnings": [],
            "websocket_count": 2,
            "moonraker_version": "v0.7.1-105-ge4f103c",
            "api_version": [1, 4, 0],
            "api_version_string": "1.4.0"
        }),
    );
}

#[tokio::test]
async fn server_config_tells_defaults_from_what_was_written() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tiller.toml");

    std::fs::write(&path, "[server]\nport = 7200\n").unwrap();

    let file = ConfigFile::load(&path).unwrap();
    let server = Server::start_with(file, Limits::default()).await;
    let reply = server.http("GET /server/config", &[], "").await.json();
    let result = &reply["result"];

    assert_eq!(result["config"]["server"]["port"], 7200);
    assert_eq!(result["config"]["server"]["web_port"], Value::Null);
    assert_eq!(result["orig"], json!({"server": {"port": "7200"}}));
    assert_eq!(
        result["files"],
        json!([{"filename": "tiller.toml", "sections": ["server"]}])
    );
}

#[tokio::test]
async fn stopping_says_goodbye_and_does_not_wait_for_a_slow_call() {
    let limits = Limits {
        farewell: Duration::from_millis(200),
        ..Limits::default()
    };
    let server = Server::start_with(Config::default(), limits).await;
    let mut client = server.connect().await;
    let mut asking = TcpStream::connect(server.address).await.unwrap();

    asking
        .write_all(b"POST /server/test/slow HTTP/1.1\r\nhost: a\r\ncontent-length: 0\r\n\r\n")
        .await
        .unwrap();
    client.ask("server.info", json!({})).await;
    server.stop.send(()).unwrap();

    let Some(Message::Close(Some(farewell))) = client.next().await else {
        panic!("a close frame was expected");
    };

    assert_eq!(farewell.code, CloseCode::Away);
    assert_eq!(farewell.reason, "Server Shutdown");
    assert!(
        timeout(PATIENCE, server.running)
            .await
            .unwrap()
            .unwrap()
            .is_ok()
    );
}

#[tokio::test]
async fn a_restart_is_answered_before_every_link_breaks_without_a_goodbye() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tiller.toml");

    std::fs::write(&path, "[server]\nport = 7200\n").unwrap();

    let file = ConfigFile::load(&path).unwrap();
    let server = Server::start_with(file, Limits::default()).await;
    let mut asking = server.connect().await;
    let mut other = server.connect().await;

    std::fs::write(&path, "[server]\nport = 7300\n").unwrap();
    asking
        .send(json!({"jsonrpc": "2.0", "method": "server.restart", "id": 1}))
        .await;

    let answer = asking.receive().await;

    assert_eq!(answer, json!({"jsonrpc": "2.0", "result": "ok", "id": 1}));
    assert_eq!(asking.next().await, None);
    assert_eq!(other.next().await, None);

    let ended = timeout(PATIENCE, server.running).await.unwrap().unwrap();

    let Ended::ToStartAgain { file, release } = ended.unwrap() else {
        panic!("a restart was asked for");
    };

    assert_eq!(file.config.server.port, 7300);

    let mut released = Box::pin(release.wait());

    let held = timeout(Duration::from_millis(50), &mut released).await;

    assert!(held.is_err());
    assert!(Store::open(server.data.path(), Bounds::default()).is_err());

    drop(server.app);
    timeout(PATIENCE, released).await.unwrap();

    assert!(Store::open(server.data.path(), Bounds::default()).is_ok());
}

#[tokio::test]
async fn a_restart_keeps_the_port_it_was_started_with_whatever_the_file_says() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tiller.toml");

    let overrides = Overrides {
        port: Some(7126),
        ..Overrides::default()
    };

    std::fs::write(&path, "[server]\nport = 7125\n").unwrap();

    let file = ConfigFile::load_under(&path, overrides).unwrap();

    assert_eq!(file.config.server.port, 7126);

    let server = Server::start_with(file, Limits::default()).await;
    let mut asking = server.connect().await;

    asking
        .send(json!({"jsonrpc": "2.0", "method": "server.restart", "id": 1}))
        .await;

    let ended = timeout(PATIENCE, server.running).await.unwrap().unwrap();

    let Ended::ToStartAgain { file, .. } = ended.unwrap() else {
        panic!("a restart was asked for");
    };

    assert_eq!(file.config.server.port, 7126);
}

#[tokio::test]
async fn a_restart_into_a_broken_configuration_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tiller.toml");

    let file = ConfigFile::load(&path).unwrap();
    let server = Server::start_with(file, Limits::default()).await;

    std::fs::write(&path, "[server]\nprot = 7300\n").unwrap();

    let refused = server.http("POST /server/restart", &[], "").await;
    let still_there = server.http("GET /server/info", &[], "").await;
    let message = refused.json()["error"]["message"].to_string();

    assert_eq!(refused.status, 400);
    assert!(message.contains("tiller.toml"), "{message}");
    assert!(message.contains("prot"), "{message}");
    assert_eq!(still_there.status, 200);
}

#[tokio::test]
async fn a_restart_into_links_that_would_open_too_much_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tiller.toml");

    let file = ConfigFile::load(&path).unwrap();
    let server = Server::start_with(file, Limits::default()).await;

    std::fs::write(&path, "[files]\nlinked = [\"/\"]\n").unwrap();

    let refused = server.http("POST /server/restart", &[], "").await;
    let still_there = server.http("GET /server/info", &[], "").await;
    let message = refused.json()["error"]["message"].to_string();

    assert_eq!(refused.status, 400);
    assert!(message.contains("[files] linked"), "{message}");
    assert_eq!(still_there.status, 200);
}

#[tokio::test]
async fn a_restart_into_a_path_that_would_hide_ours_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("tiller.toml");

    let file = ConfigFile::load(&path).unwrap();
    let server = Server::start_with(file, Limits::default()).await;

    std::fs::write(&path, "[cameras.paths]\n\"/server\" = { port = 8080 }\n").unwrap();

    let refused = server.http("POST /server/restart", &[], "").await;
    let still_there = server.http("GET /server/info", &[], "").await;
    let message = refused.json()["error"]["message"].to_string();

    assert_eq!(refused.status, 400);
    assert!(message.contains("/server"), "{message}");
    assert!(message.contains("[cameras.paths]"), "{message}");
    assert_eq!(still_there.status, 200);
}

#[tokio::test]
async fn a_log_that_is_not_rolled_over_says_why() {
    let server = Server::start().await;
    let mut client = server.connect().await;

    let ours = client
        .ask("server.logs.rollover", json!({"application": "moonraker"}))
        .await;
    let klippers = client
        .ask("server.logs.rollover", json!({"application": "klipper"}))
        .await;
    let both = server.http("POST /server/logs/rollover", &[], "").await;
    let unknown = server
        .json("/server/logs/rollover", r#"{"application": "crowsnest"}"#)
        .await;

    assert_eq!(
        ours["result"],
        json!({"rolled_over": [], "failed": {"moonraker": "File Logging Disabled"}})
    );
    assert_eq!(klippers["result"]["rolled_over"], json!([]));
    assert!(klippers["result"]["failed"]["klipper"].is_string());
    assert_eq!(
        both.json()["result"]["failed"].as_object().unwrap().len(),
        2
    );
    assert_eq!(unknown.status, 400);
    assert_eq!(
        unknown.json()["error"]["message"],
        "Unknown application crowsnest"
    );
}

#[tokio::test]
async fn what_a_client_stored_is_there_after_a_restart() {
    let item = json!({"namespace": "mainsail", "key": "uiSettings.theme", "value": "dark"});

    let server = Server::start().await;
    let mut client = server.connect().await;

    let stored = client.ask("server.database.post_item", item.clone()).await;

    drop(client);

    let server = server.restarted().await;
    let mut client = server.connect().await;

    let kept = client
        .ask(
            "server.database.get_item",
            json!({"namespace": "mainsail", "key": "uiSettings.theme"}),
        )
        .await;

    assert_eq!(stored["result"], item);
    assert_eq!(kept["result"], item);
}

#[tokio::test]
async fn a_store_that_cannot_be_opened_stops_the_start_and_is_left_alone() {
    let data = tempfile::tempdir().unwrap();
    let path = data.path().join("tiller.redb");

    let mut config = Config::default();

    config.files.data = Some(data.path().to_owned());
    config.files.klipper = Some(data.path().join("klipper"));
    config.klippy.socket = Some(NO_KLIPPER.into());

    std::fs::write(&path, "not a store").unwrap();

    let refused = App::new(config, RecentLog::default()).err();

    assert!(matches!(
        refused,
        Some(ServerError::Store(StoreError::Open { .. }))
    ));
    assert_eq!(std::fs::read(&path).unwrap(), b"not a store");
}
