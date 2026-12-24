use std::time::Duration;

use serde_json::{Value, json};
use tiller_config::Config;
use tiller_protocol::Notification;
use tiller_server::Limits;
use tokio_tungstenite::tungstenite::Message;

use crate::access::bench::{Client, KEY, PASSWORD, Printer, STOP, nobody_trusted, unauthorized};

fn introduction(credentials: &Value) -> Value {
    let mut introduction = json!({
        "client_name": "moontest",
        "version": "0.0.1",
        "type": "web",
        "url": "http://moontest.example"
    });

    introduction
        .as_object_mut()
        .unwrap()
        .extend(credentials.as_object().unwrap().clone());
    introduction
}

async fn log_in(client: &mut Client, name: &str) {
    let login = json!({"username": name, "password": PASSWORD});

    client.ask("access.login", login).await.unwrap();
}

#[tokio::test]
async fn a_strangers_connection_may_sign_in_and_nothing_else() {
    let printer = Printer::among_strangers().await;

    printer.create("ada").await;

    let mut client = printer.connect().await;

    for method in [
        "server.info",
        "server.websocket.id",
        STOP,
        "access.get_api_key",
    ] {
        assert_eq!(client.ask(method, json!({})).await, unauthorized());
    }

    assert_eq!(
        client
            .ask("server.connection.identify", introduction(&json!({})))
            .await,
        unauthorized()
    );

    printer.app.notify(&Notification::KlippyReady);

    assert_eq!(client.heard_so_far().await, Vec::<Value>::new());

    log_in(&mut client, "ada").await;
    printer.app.notify(&Notification::KlippyReady);

    assert!(client.ask("server.info", json!({})).await.is_ok());
    assert_eq!(client.heard_so_far().await, ["notify_klippy_ready"]);
    assert_eq!(
        client.ask("access.get_user", json!({})).await.unwrap()["username"],
        "ada"
    );
    assert!(
        client
            .ask("server.connection.identify", introduction(&json!({})))
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn forced_logins_are_named_over_http_and_not_on_a_connection() {
    let mut config = Config::default();

    config.access.force_logins = true;

    let printer = Printer::start(config, Limits::default()).await;

    printer.create("ada").await;

    let mut client = printer.connect().await;

    let introduced = client
        .ask("server.connection.identify", introduction(&json!({})))
        .await;
    let asked = client.ask("server.info", json!({})).await;
    let (status, over_http) = printer.ask("GET /server/info", &[], json!({})).await;

    assert_eq!([introduced, asked], [unauthorized(), unauthorized()]);
    assert_eq!(status, 401);
    assert_eq!(
        over_http["error"]["message"],
        "Unauthorized, Force Logins Enabled"
    );
}

#[tokio::test]
async fn each_credential_opens_a_connection() {
    let printer = Printer::among_strangers().await;
    let session = printer.create("ada").await;
    let bearer = format!("Bearer {}", session.token);
    let with_a_ticket = format!("/websocket?token={}", printer.one_shot_token().await);

    for (path, headers) in [
        ("/websocket", vec![("authorization", bearer.as_str())]),
        ("/websocket", vec![("x-api-key", KEY)]),
        (with_a_ticket.as_str(), vec![]),
    ] {
        let mut client = printer.connect_to(path, &headers).await.unwrap();

        assert!(client.ask("server.info", json!({})).await.is_ok());
        assert!(client.ask("printer.info", json!({})).await.is_ok());
    }

    let mut late = printer.connect_to(&with_a_ticket, &[]).await.unwrap();

    assert_eq!(late.ask("server.info", json!({})).await, unauthorized());

    for credentials in [
        json!({"access_token": session.token}),
        json!({"api_key": KEY}),
    ] {
        let mut client = printer.connect().await;

        client
            .ask("server.connection.identify", introduction(&credentials))
            .await
            .unwrap();

        assert!(client.ask("server.info", json!({})).await.is_ok());
    }

    for credentials in [
        json!({"access_token": session.refresh_token}),
        json!({"access_token": "nonsense", "api_key": KEY}),
        json!({"api_key": "nonsense"}),
    ] {
        let mut client = printer.connect().await;

        let refused = client
            .ask("server.connection.identify", introduction(&credentials))
            .await;

        assert_eq!(refused.unwrap_err().0, -32602);
        assert_eq!(client.ask("server.info", json!({})).await, unauthorized());
    }
}

#[tokio::test]
async fn signing_out_reaches_the_open_connections_of_that_user() {
    let printer = Printer::among_strangers().await;
    let ada = printer.create("ada").await;
    let bearer = format!("Bearer {}", ada.token);
    let user = [("authorization", bearer.as_str())];

    let mut here = printer.connect_to("/websocket", &user).await.unwrap();
    let mut there = printer.connect_to("/websocket", &user).await.unwrap();
    let mut other = printer
        .connect_to("/websocket", &[("x-api-key", KEY)])
        .await
        .unwrap();
    let mut bridge = printer.connect_to("/klippysocket", &user).await.unwrap();

    let objects = json!({"objects": {"fan": null}});

    there
        .ask("printer.objects.subscribe", objects)
        .await
        .unwrap();
    other.ask("server.info", json!({})).await.unwrap();

    assert_eq!(
        here.ask("access.logout", json!({})).await,
        Ok(json!({"username": "ada", "action": "user_logged_out"}))
    );

    for client in [&mut there, &mut other] {
        assert_eq!(
            client.hears("notify_user_logged_out").await,
            json!([{"username": "ada"}])
        );
    }

    let Some(Message::Close(Some(farewell))) = bridge.next_frame().await else {
        panic!("a close frame was expected");
    };

    assert_eq!(farewell.reason, "Unauthorized");

    for client in [&mut here, &mut there] {
        assert_eq!(client.ask("server.info", json!({})).await, unauthorized());
        assert_eq!(client.ask(STOP, json!({})).await, unauthorized());
    }

    other
        .ask("printer.gcode.script", json!({"script": "M106 S255"}))
        .await
        .unwrap();
    printer.klipper.advance(Duration::from_secs(1)).unwrap();
    printer
        .app
        .firmware()
        .watch()
        .wait_for(|snapshot| {
            snapshot
                .status
                .raw("fan")
                .is_some_and(|fan| fan["speed"] == 1.0)
        })
        .await
        .unwrap();
    printer.app.notify(&Notification::KlippyReady);

    assert_eq!(there.heard_so_far().await, Vec::<Value>::new());
    assert!(
        other
            .heard_so_far()
            .await
            .contains(&json!("notify_klippy_ready"))
    );

    log_in(&mut there, "ada").await;

    assert!(there.ask("server.info", json!({})).await.is_ok());
    assert_eq!(here.ask("server.info", json!({})).await, unauthorized());
}

#[tokio::test]
async fn users_coming_and_going_are_announced_and_a_deleted_one_is_out() {
    let printer = Printer::among_strangers().await;
    let mut owner = printer
        .connect_to("/websocket", &[("x-api-key", KEY)])
        .await
        .unwrap();

    owner.ask("server.info", json!({})).await.unwrap();

    let bob = printer.create("bob").await;
    let bearer = format!("Bearer {}", bob.token);
    let mut guest = printer
        .connect_to("/websocket", &[("authorization", &bearer)])
        .await
        .unwrap();

    guest.ask("server.info", json!({})).await.unwrap();

    assert_eq!(
        owner.hears("notify_user_created").await,
        json!([{"username": "bob"}])
    );
    assert_eq!(
        guest
            .ask("access.delete_user", json!({"username": "bob"}))
            .await,
        Err((400, "Cannot delete logged in user bob".to_owned()))
    );

    owner
        .ask("access.delete_user", json!({"username": "bob"}))
        .await
        .unwrap();

    assert_eq!(
        owner.hears("notify_user_deleted").await,
        json!([{"username": "bob"}])
    );
    assert_eq!(guest.ask("server.info", json!({})).await, unauthorized());
}

#[tokio::test]
async fn a_new_api_key_leaves_open_connections_alone() {
    let printer = Printer::among_strangers().await;
    let mut client = printer
        .connect_to("/websocket", &[("x-api-key", KEY)])
        .await
        .unwrap();

    client.ask("access.post_api_key", json!({})).await.unwrap();

    assert!(client.ask("server.info", json!({})).await.is_ok());
}

#[tokio::test]
async fn a_login_over_http_does_not_change_whose_connection_it_names() {
    let printer = Printer::among_strangers().await;

    printer.create("ada").await;

    let mut stranger = printer.connect().await;

    stranger.ask("access.info", json!({})).await.unwrap();

    let id = printer.app.connections().all()[0].id();
    let (status, _) = printer
        .ask(
            &format!("POST /access/login?connection_id={id}"),
            &[],
            json!({"username": "ada", "password": PASSWORD}),
        )
        .await;

    assert_eq!(status, 200);
    assert_eq!(stranger.ask("server.info", json!({})).await, unauthorized());
}

#[tokio::test]
async fn the_emergency_stop_of_somebody_inside_waits_for_nothing() {
    let limits = Limits {
        hashing_per_line: 0,
        running_per_connection: 8,
        ..Limits::default()
    };
    let printer = Printer::start(nobody_trusted(), limits).await;
    let mut client = printer
        .connect_to("/websocket", &[("x-api-key", KEY)])
        .await
        .unwrap();

    for _ in 0..20 {
        client
            .call(
                "access.login",
                json!({"username": "ada", "password": "wrong"}),
            )
            .await;
    }

    client
        .call("access.refresh_jwt", json!({"refresh_token": "a.b.c"}))
        .await;

    assert!(client.ask(STOP, json!({})).await.is_ok());

    printer.is_stopped().await;
}

#[tokio::test]
async fn strangers_cannot_take_every_place() {
    let limits = Limits {
        connections: 1,
        strangers: 2,
        ..Limits::default()
    };
    let printer = Printer::start(nobody_trusted(), limits).await;

    printer.create("ada").await;

    let mut signs_in = printer.connect().await;
    let mut waits = printer.connect().await;

    assert_eq!(printer.connect_to("/websocket", &[]).await.err(), Some(503));

    log_in(&mut signs_in, "ada").await;

    assert!(printer.connect_to("/websocket", &[]).await.is_ok());
    assert_eq!(
        printer
            .connect_to("/websocket", &[("x-api-key", KEY)])
            .await
            .err(),
        Some(503)
    );
    assert_eq!(
        waits
            .ask(
                "access.login",
                json!({"username": "ada", "password": PASSWORD})
            )
            .await
            .unwrap_err()
            .0,
        503
    );
    assert_eq!(waits.ask("server.info", json!({})).await, unauthorized());
}
