use serde_json::{Value, json};

use crate::access::bench::{Answer, Client, KEY, Printer, unauthorized};

const LIST: &str = "server.extensions.list";
const REQUEST: &str = "server.extensions.request";
const SEND_EVENT: &str = "connection.send_event";
const REGISTER: &str = "connection.register_remote_method";
const AGENT_EVENT: &str = "notify_agent_event";

async fn become_an_agent(client: &mut Client, credentials: Value) -> Answer {
    let mut introduction = json!({
        "client_name": "moonagent",
        "version": "0.0.1",
        "type": "agent",
        "url": "https://example.org/agent"
    });

    introduction
        .as_object_mut()
        .unwrap()
        .append(&mut credentials.as_object().unwrap().clone());

    client.ask("server.connection.identify", introduction).await
}

#[tokio::test]
async fn a_stranger_is_no_agent_and_asks_none() {
    let printer = Printer::among_strangers().await;
    let mut stranger = printer.connect().await;
    let mut agent = printer.connect().await;

    assert_eq!(
        become_an_agent(&mut stranger, json!({})).await,
        unauthorized()
    );
    assert!(
        become_an_agent(&mut agent, json!({"api_key": KEY}))
            .await
            .is_ok()
    );

    for (method, params) in [
        (LIST, json!({})),
        (REQUEST, json!({"agent": "moonagent", "method": "hello"})),
        (SEND_EVENT, json!({"event": "mine"})),
        (REGISTER, json!({"method_name": "mine"})),
        ("server.announcements.post_feed", json!({"name": "mine"})),
    ] {
        assert_eq!(stranger.ask(method, params).await, unauthorized());
    }

    assert_eq!(
        printer
            .ask("GET /server/extensions/list", &[], json!({}))
            .await
            .0,
        401
    );
    assert_eq!(
        printer
            .ask(
                "POST /server/extensions/request",
                &[],
                json!({"agent": "moonagent", "method": "hello"})
            )
            .await
            .0,
        401
    );
    assert_eq!(
        agent.ask(SEND_EVENT, json!({"event": "mine"})).await,
        Ok(json!("ok"))
    );
    assert_eq!(stranger.heard_so_far().await, Vec::<Value>::new());
}

#[tokio::test]
async fn an_agent_whose_user_signed_out_is_one_no_longer_and_gives_its_name_back() {
    let printer = Printer::among_strangers().await;
    let ada = printer.create("ada").await;
    let mut owner = printer
        .connect_to("/websocket", &[("x-api-key", KEY)])
        .await
        .unwrap();
    let mut signed_out = printer.connect().await;
    let mut next = printer.connect().await;

    become_an_agent(&mut signed_out, json!({"access_token": ada.token}))
        .await
        .unwrap();
    owner.hears(AGENT_EVENT).await;

    let (status, _) = printer.with_token("POST /access/logout", &ada.token).await;

    assert_eq!(status, 200);
    assert_eq!(
        signed_out.ask(SEND_EVENT, json!({"event": "mine"})).await,
        unauthorized()
    );
    assert_eq!(owner.ask(LIST, json!({})).await, Ok(json!({"agents": []})));
    assert_eq!(
        owner
            .ask(REQUEST, json!({"agent": "moonagent", "method": "hello"}))
            .await,
        Err((400, "Agent moonagent not connected".to_owned()))
    );
    assert!(
        become_an_agent(&mut next, json!({"api_key": KEY}))
            .await
            .is_ok()
    );
    assert_eq!(owner.hears(AGENT_EVENT).await[0]["event"], "disconnected");
    assert_eq!(owner.hears(AGENT_EVENT).await[0]["event"], "connected");

    drop(signed_out);

    assert_eq!(
        owner.ask(LIST, json!({})).await.unwrap()["agents"][0]["name"],
        "moonagent"
    );
}
