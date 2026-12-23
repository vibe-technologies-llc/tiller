use std::time::Duration;

use serde_json::{Value, json};
use tiller_protocol::KlippyState;
use tiller_server::Limits;
use tiller_sim::Arrival;
use tokio::time::Instant;

use crate::printer::bench::{Bench, Client};

const REQUEST: &str = "server.extensions.request";
const LIST: &str = "server.extensions.list";
const SEND_EVENT: &str = "connection.send_event";
const REGISTER: &str = "connection.register_remote_method";
const AGENT_EVENT: &str = "notify_agent_event";
const HELLO: &str = "moontest.hello_world";

async fn agent(bench: &Bench, name: &str) -> Client {
    let mut agent = bench.connect().await;

    agent.introduce(name, "agent").await.unwrap();
    agent
}

async fn bench_with(limits: Limits) -> Bench {
    let bench = Bench::start(Arrival::Ready, limits).await;

    bench.reaches(KlippyState::Ready).await;
    bench
}

fn hello_to(agent: &str) -> Value {
    json!({"agent": agent, "method": HELLO, "arguments": {"argone": true, "argtwo": 9000}})
}

async fn answer(agent: &mut Client, id: &Value, result: Value) {
    agent
        .send(&json!({"jsonrpc": "2.0", "id": id, "result": result}))
        .await;
}

fn info_of(name: &str) -> Value {
    json!({
        "name": name,
        "version": "0.0.1",
        "type": "agent",
        "url": "https://example.org/agent"
    })
}

#[tokio::test]
async fn an_agent_is_announced_listed_and_answers_what_it_is_asked() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let mut agent = agent(&bench, "moonagent").await;

    assert_eq!(
        client.hears(AGENT_EVENT).await,
        json!([{"agent": "moonagent", "event": "connected", "data": info_of("moonagent")}])
    );
    assert_eq!(
        client.ask(LIST, json!({})).await,
        Ok(json!({"agents": [info_of("moonagent")]}))
    );

    let asked = client.call(REQUEST, hello_to("moonagent")).await;
    let request = agent.is_sent(HELLO).await;

    assert_eq!(request["jsonrpc"], "2.0");
    assert_eq!(request["params"], json!({"argone": true, "argtwo": 9000}));

    answer(&mut agent, &request["id"], json!({"hello": "world"})).await;

    assert_eq!(client.reply_to(asked).await, Ok(json!({"hello": "world"})));

    let without_arguments = client
        .call(REQUEST, json!({"agent": "moonagent", "method": HELLO}))
        .await;
    let request = agent.is_sent(HELLO).await;

    assert!(!request.as_object().unwrap().contains_key("params"));

    answer(&mut agent, &request["id"], Value::Null).await;

    assert_eq!(client.reply_to(without_arguments).await, Ok(Value::Null));
}

#[tokio::test]
async fn an_agent_is_asked_over_http_and_its_error_keeps_its_words() {
    let bench = Bench::ready().await;
    let mut agent = agent(&bench, "moonagent").await;
    let words = json!({"code": 7, "message": "out of filament"});
    let refusal = json!({"code": 424, "message": "Agent moonagent RPC error", "data": words});
    let body = hello_to("moonagent");

    let (answered, ()) = tokio::join!(bench.post("/server/extensions/request", &body), async {
        let request = agent.is_sent(HELLO).await;

        agent
            .send(&json!({"jsonrpc": "2.0", "id": request["id"], "error": words}))
            .await;
    });

    assert_eq!(answered, (424, json!({"error": refusal})));
    assert_eq!(
        bench
            .post("/server/extensions/request", &hello_to("nobody"))
            .await,
        (
            400,
            json!({"error": {"code": 400, "message": "Agent nobody not connected"}})
        )
    );
}

#[tokio::test]
async fn what_an_agent_says_reaches_everybody_but_itself_under_its_own_name() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let mut agent = agent(&bench, "moonagent").await;

    client.hears(AGENT_EVENT).await;

    assert_eq!(
        agent
            .ask(
                SEND_EVENT,
                json!({"event": "my_event", "data": {"my_arg": "optional data"}, "agent": "other"})
            )
            .await,
        Ok(json!("ok"))
    );
    assert_eq!(
        client.hears(AGENT_EVENT).await,
        json!([{
            "agent": "moonagent",
            "event": "my_event",
            "data": {"my_arg": "optional data"}
        }])
    );

    agent
        .ask(SEND_EVENT, json!({"event": "bare"}))
        .await
        .unwrap();

    assert_eq!(
        client.hears(AGENT_EVENT).await,
        json!([{"agent": "moonagent", "event": "bare"}])
    );

    for reserved in ["connected", "disconnected"] {
        assert_eq!(
            agent.ask(SEND_EVENT, json!({"event": reserved})).await,
            Err((400, format!("Event '{reserved}' is reserved")))
        );
    }

    client.introduce("a page", "web").await.unwrap();

    assert_eq!(
        client.ask(SEND_EVENT, json!({"event": "mine"})).await,
        Err((
            400,
            "Only connections of the 'agent' type can send events".to_owned()
        ))
    );
    assert_eq!(
        client.ask(REGISTER, json!({"method_name": "mine"})).await,
        Err((
            400,
            "Only connections of the 'agent' type can register methods".to_owned()
        ))
    );

    let _second = self::agent(&bench, "second").await;

    assert_eq!(agent.hears(AGENT_EVENT).await[0]["agent"], "second");
}

#[tokio::test]
async fn a_macro_calls_the_method_an_agent_offers_also_after_a_restart() {
    let bench = Bench::ready().await;
    let mut agent = agent(&bench, "firemon").await;

    agent
        .ask(REGISTER, json!({"method_name": "firemon_alert_heated"}))
        .await
        .unwrap();
    agent
        .run("CALL_REMOTE_METHOD METHOD=firemon_alert_heated HEATER=extruder TEMP=200")
        .await
        .unwrap();

    assert_eq!(
        agent.is_sent("firemon_alert_heated").await,
        json!({
            "jsonrpc": "2.0",
            "method": "firemon_alert_heated",
            "params": {"heater": "extruder", "temp": "200"}
        })
    );

    agent.call("printer.firmware_restart", json!({})).await;
    bench
        .simulator_shows("the restart", |simulator| {
            simulator.scripts().last().unwrap() == "FIRMWARE_RESTART"
        })
        .await;
    bench.come_back_from_restart().await;
    agent
        .run("CALL_REMOTE_METHOD METHOD=firemon_alert_heated")
        .await
        .unwrap();

    assert_eq!(
        agent.is_sent("firemon_alert_heated").await,
        json!({"jsonrpc": "2.0", "method": "firemon_alert_heated"})
    );
}

#[tokio::test]
async fn a_method_that_somebody_holds_is_refused_and_is_free_once_they_left() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let mut first = agent(&bench, "first").await;
    let mut second = agent(&bench, "second").await;
    let beep = json!({"method_name": "beep"});
    let taken = |name| Err((400, format!("Remote method ({name}) already registered")));

    first.ask(REGISTER, beep.clone()).await.unwrap();

    assert_eq!(second.ask(REGISTER, beep.clone()).await, taken("beep"));

    for ours in ["shutdown_machine", "reboot_machine"] {
        assert_eq!(
            second.ask(REGISTER, json!({"method_name": ours})).await,
            taken(ours)
        );
    }

    first.leave().await;

    while client.hears(AGENT_EVENT).await[0]["event"] != "disconnected" {}

    assert_eq!(second.ask(REGISTER, beep).await, Ok(json!("ok")));

    client.run("CALL_REMOTE_METHOD METHOD=beep").await.unwrap();
    second.is_sent("beep").await;
}

#[tokio::test]
async fn an_agent_that_goes_away_ends_what_waits_for_it_and_nothing_is_asked_again() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let mut gone = agent(&bench, "moonagent").await;

    let waiting = client.call(REQUEST, hello_to("moonagent")).await;

    gone.is_sent(HELLO).await;
    drop(gone);

    assert_eq!(
        client.reply_to(waiting).await,
        Err((
            500,
            "Agent moonagent disconnected before it answered".to_owned()
        ))
    );
    assert_eq!(client.ask(LIST, json!({})).await, Ok(json!({"agents": []})));

    let mut back = agent(&bench, "moonagent").await;
    let asked = client
        .call(REQUEST, json!({"agent": "moonagent", "method": "fresh"}))
        .await;
    let request = back.next_notification().await;

    assert_eq!(request["method"], "fresh");

    answer(&mut back, &request["id"], json!(1)).await;

    assert_eq!(client.reply_to(asked).await, Ok(json!(1)));
}

#[tokio::test]
async fn two_agents_cannot_share_a_name() {
    let bench = Bench::ready().await;
    let _holder = agent(&bench, "moonagent").await;
    let mut other = bench.connect().await;

    assert_eq!(
        other.introduce("moonagent", "agent").await,
        Err((
            400,
            "Agent 'moonagent' already registered and connected".to_owned()
        ))
    );
    assert_eq!(
        other.ask(SEND_EVENT, json!({"event": "mine"})).await,
        Err((
            400,
            "Only connections of the 'agent' type can send events".to_owned()
        ))
    );
    assert!(other.introduce("another", "agent").await.is_ok());
}

#[tokio::test]
async fn an_answer_from_somebody_who_was_not_asked_is_ignored() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let mut asked = agent(&bench, "asked").await;
    let mut forger = agent(&bench, "forger").await;

    let call = client.call(REQUEST, hello_to("asked")).await;
    let id = asked.is_sent(HELLO).await["id"].clone();

    for guess in 0..=id.as_u64().unwrap() + 5 {
        answer(&mut forger, &json!(guess), json!("forged")).await;
        answer(&mut client, &json!(guess), json!("forged")).await;
    }

    forger.ask(LIST, json!({})).await.unwrap();
    client.ask(LIST, json!({})).await.unwrap();
    answer(&mut asked, &json!(id.as_u64().unwrap() + 1), json!("wrong")).await;
    answer(&mut asked, &json!(id.to_string()), json!("wrong")).await;
    answer(&mut asked, &id, json!("right")).await;
    answer(&mut asked, &id, json!("late")).await;

    assert_eq!(client.reply_to(call).await, Ok(json!("right")));
}

#[tokio::test]
async fn what_waits_for_an_agent_is_bounded_in_number_time_and_size() {
    let bench = bench_with(Limits {
        calls_per_agent: 1,
        agent_answer: Duration::from_secs(1),
        agent_answer_bytes: 512,
        methods_per_agent: 1,
        ..Limits::default()
    })
    .await;
    let mut client = bench.connect().await;
    let mut agent = agent(&bench, "slow").await;
    let began = Instant::now();

    let silent = client.call(REQUEST, hello_to("slow")).await;

    assert_eq!(
        client.ask(REQUEST, hello_to("slow")).await,
        Err((429, "Agent slow has 1 calls waiting already".to_owned()))
    );
    assert_eq!(
        client.reply_to(silent).await,
        Err((504, "Agent slow did not answer within 1 s".to_owned()))
    );
    assert!(began.elapsed() >= Duration::from_secs(1));

    agent.is_sent(HELLO).await;

    let large = client.call(REQUEST, hello_to("slow")).await;
    let id = agent.is_sent(HELLO).await["id"].clone();

    answer(&mut agent, &id, json!("x".repeat(512))).await;

    assert_eq!(
        client.reply_to(large).await,
        Err((
            502,
            "Agent slow answered with more than 512 bytes".to_owned()
        ))
    );

    agent
        .ask(REGISTER, json!({"method_name": "one"}))
        .await
        .unwrap();

    assert_eq!(
        agent.ask(REGISTER, json!({"method_name": "two"})).await,
        Err((
            400,
            "an agent registers 1 remote methods at most".to_owned()
        ))
    );
}

#[tokio::test]
async fn an_agent_may_call_back_and_a_silent_one_holds_up_neither_the_socket_nor_the_stop() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let mut agent = agent(&bench, "moonagent").await;

    let silent = client.call(REQUEST, hello_to("moonagent")).await;
    let nested = client
        .call(REQUEST, json!({"agent": "moonagent", "method": "nested"}))
        .await;
    let request = agent.is_sent("nested").await;
    let to_itself = agent
        .call(REQUEST, json!({"agent": "moonagent", "method": "itself"}))
        .await;
    let own = agent.is_sent("itself").await;

    answer(&mut agent, &own["id"], json!("me")).await;

    let from_itself = agent.reply_to(to_itself).await.unwrap();
    let state = agent.ask("server.info", json!({})).await.unwrap();

    answer(
        &mut agent,
        &request["id"],
        json!([from_itself, state["klippy_state"]]),
    )
    .await;

    assert_eq!(client.reply_to(nested).await, Ok(json!(["me", "ready"])));

    client
        .ask("printer.emergency_stop", json!({}))
        .await
        .unwrap();
    bench.advance(1.0);
    bench.reaches(KlippyState::Shutdown).await;
    drop(agent);

    assert_eq!(client.reply_to(silent).await.unwrap_err().0, 500);
}

#[tokio::test]
async fn arguments_are_an_object_or_a_list() {
    let bench = Bench::ready().await;
    let mut client = bench.connect().await;
    let mut agent = agent(&bench, "moonagent").await;
    let with =
        |arguments: Value| json!({"agent": "moonagent", "method": HELLO, "arguments": arguments});

    assert_eq!(
        client.ask(REQUEST, with(json!("text"))).await,
        Err((
            400,
            "The 'arguments' field must contain an object or a list".to_owned()
        ))
    );

    client.call(REQUEST, with(json!([1, "two"]))).await;

    assert_eq!(agent.is_sent(HELLO).await["params"], json!([1, "two"]));
}
