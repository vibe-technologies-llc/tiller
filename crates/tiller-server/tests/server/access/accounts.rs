use std::{collections::BTreeSet, fs, os::unix::fs::PermissionsExt as _};

use serde_json::{Value, json};
use tiller_config::Config;
use tiller_server::Limits;

use crate::access::bench::{KEY, PASSWORD, Printer, Session};

fn message_of(answer: &Value) -> &str {
    answer["error"]["message"].as_str().unwrap()
}

fn fields_of(answer: &Value) -> BTreeSet<&str> {
    answer
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect()
}

#[tokio::test]
async fn the_documented_calls_work_over_http() {
    let printer = Printer::among_strangers().await;
    let body = |user: &str| json!({"username": user, "password": PASSWORD});

    let created = printer.with_key("POST /access/user", body("my_user")).await;
    let (_, mut login) = printer
        .ask(
            "POST /access/login",
            &[],
            json!({"username": "my_user", "password": PASSWORD, "source": "moonraker"}),
        )
        .await;
    let login = login["result"].take();
    let session = Session::from(&login);

    for (answer, action) in [(&created, "user_created"), (&login, "user_logged_in")] {
        assert_eq!(
            fields_of(answer),
            BTreeSet::from(["action", "refresh_token", "source", "token", "username"])
        );
        assert_eq!(answer["username"], "my_user");
        assert_eq!(answer["source"], "moonraker");
        assert_eq!(answer["action"], action);
    }

    let (_, refreshed) = printer
        .ask(
            "POST /access/refresh_jwt",
            &[],
            json!({"refresh_token": session.refresh_token}),
        )
        .await;
    let refreshed = &refreshed["result"];
    let token = refreshed["token"].as_str().unwrap();

    assert_eq!(
        *refreshed,
        json!({
            "username": "my_user",
            "token": token,
            "source": "moonraker",
            "action": "user_jwt_refresh"
        })
    );

    let (status, user) = printer.with_token("GET /access/user", token).await;
    let created_on = &user["result"]["created_on"];

    assert_eq!(status, 200);
    assert!(created_on.as_f64().unwrap() > 1.7e9);
    assert_eq!(
        user["result"],
        json!({"username": "my_user", "source": "moonraker", "created_on": created_on})
    );
    assert_eq!(
        printer.with_token("GET /access/users/list", token).await.1,
        json!({"result": {"users": [user["result"]]}})
    );

    printer.create("second").await;

    assert_eq!(
        printer
            .with_key("DELETE /access/user", json!({"username": "second"}))
            .await,
        json!({"username": "second", "action": "user_deleted"})
    );
    assert_eq!(
        printer.with_token("POST /access/logout", token).await,
        (
            200,
            json!({"result": {"username": "my_user", "action": "user_logged_out"}})
        )
    );
    assert_eq!(printer.with_token("GET /access/user", token).await.0, 401);
}

#[tokio::test]
async fn info_tells_a_stranger_whether_to_sign_in() {
    let mut forced = Config::default();

    forced.access.force_logins = true;

    let forced = Printer::start(forced, Limits::default()).await;
    let among_strangers = Printer::among_strangers().await;
    let told = async |printer: &Printer| {
        let (status, answer) = printer.send("GET /access/info", &[], "").await;

        assert_eq!(status, 200);
        assert_eq!(answer["result"]["default_source"], "moonraker");
        assert_eq!(answer["result"]["available_sources"], json!(["moonraker"]));

        (
            answer["result"]["login_required"].as_bool().unwrap(),
            answer["result"]["trusted"].as_bool().unwrap(),
        )
    };

    assert_eq!(told(&among_strangers).await, (false, false));
    assert_eq!(told(&forced).await, (false, true));

    forced.create("ada").await;

    assert_eq!(told(&forced).await, (true, true));
    assert_eq!(forced.send("GET /server/info", &[], "").await.0, 401);
}

#[tokio::test]
async fn what_installs_the_website_needs_no_login() {
    let mut forced = Config::default();

    forced.access.force_logins = true;

    let printer = Printer::start(forced, Limits::default()).await;

    printer.create("ada").await;

    for path in [
        "/",
        "/manifest.webmanifest",
        "/service-worker.js",
        "/icons/icon-192.png",
        "/icons/apple-touch-icon.png",
    ] {
        let (status, _) = printer.send(&format!("HEAD {path}"), &[], "").await;

        assert!(matches!(status, 200 | 404), "{path} answered {status}");
    }

    assert_eq!(printer.send("GET /server/info", &[], "").await.0, 401);
}

#[tokio::test]
async fn a_wrong_password_and_an_unknown_user_sound_the_same() {
    let printer = Printer::among_strangers().await;

    printer.create("ada").await;

    let tries = async |name: &str, password: &str| {
        printer
            .ask(
                "POST /access/login",
                &[],
                json!({"username": name, "password": password}),
            )
            .await
    };

    let wrong = tries("ada", "wrong").await;

    assert_eq!(wrong.0, 401);
    assert_eq!(message_of(&wrong.1), "Invalid username or password");
    assert_eq!(tries("nobody", PASSWORD).await, wrong);
    assert_eq!(tries("_API_KEY_USER_", KEY).await, wrong);
}

#[tokio::test]
async fn failed_sign_ins_are_slowed_and_leave_everybody_inside_alone() {
    let printer = Printer::among_strangers().await;
    let session = printer.create("ada").await;
    let mut inside = printer
        .connect_to("/websocket", &[("x-api-key", KEY)])
        .await
        .unwrap();
    let guess = json!({"username": "ada", "password": "wrong"});

    for _ in 0..6 {
        let refused = printer.ask("POST /access/login", &[], guess.clone()).await;

        assert_eq!(refused.0, 401);
    }

    let slowed = printer.ask("POST /access/login", &[], guess).await;

    assert_eq!(slowed.0, 429);
    assert!(message_of(&slowed.1).contains("try again in"));
    assert_eq!(
        printer
            .with_token("GET /server/info", &session.token)
            .await
            .0,
        200
    );
    assert!(
        inside
            .ask("printer.emergency_stop", json!({}))
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn a_password_is_changed_by_whoever_knows_it() {
    let printer = Printer::among_strangers().await;
    let session = printer.create("ada").await;
    let bearer = format!("Bearer {}", session.token);
    let user = [("authorization", bearer.as_str())];
    let change = |old: &str, new: &str| json!({"password": old, "new_password": new});
    let path = "POST /access/user/password";

    let wrong = printer.ask(path, &user, change("wrong", "new")).await;
    let empty = printer.ask(path, &user, change(PASSWORD, "")).await;
    let changed = printer.ask(path, &user, change(PASSWORD, "new")).await;
    let nobody = printer
        .ask(path, &[("x-api-key", KEY)], change(KEY, "new"))
        .await;

    assert_eq!((wrong.0, message_of(&wrong.1)), (400, "Invalid Password"));
    assert_eq!(empty.0, 400);
    assert_eq!(
        changed,
        (
            200,
            json!({"result": {"username": "ada", "action": "user_password_reset"}})
        )
    );
    assert_eq!(
        (nobody.0, message_of(&nobody.1)),
        (400, "No user logged in")
    );

    for (password, status) in [(PASSWORD, 401), ("new", 200)] {
        let login = json!({"username": "ada", "password": password});

        assert_eq!(
            printer.ask("POST /access/login", &[], login).await.0,
            status
        );
    }
}

#[tokio::test]
async fn what_makes_no_sense_is_refused_with_a_reason() {
    let printer = Printer::among_strangers().await;
    let session = printer.create("ada").await;
    let bearer = format!("Bearer {}", session.token);
    let user = [("authorization", bearer.as_str())];
    let login = |source: &str| json!({"username": "ada", "password": PASSWORD, "source": source});
    let named = |name: &str| json!({"username": name, "password": PASSWORD});

    for (line, body, status, reason) in [
        (
            "POST /access/user",
            named("ada"),
            400,
            "User ada already exists",
        ),
        (
            "POST /access/user",
            named("_TRUSTED_USER_"),
            400,
            "Invalid Request for user _TRUSTED_USER_",
        ),
        ("POST /access/user", named("a\nb"), 400, "a username is"),
        (
            "DELETE /access/user",
            named("ada"),
            400,
            "Cannot delete logged in user ada",
        ),
        (
            "DELETE /access/user",
            named("bob"),
            400,
            "No registered user: bob",
        ),
        (
            "POST /access/login",
            login("ldap"),
            401,
            "LDAP authentication not available",
        ),
        (
            "POST /access/login",
            login("post office"),
            400,
            "Invalid 'source'",
        ),
        (
            "POST /access/login",
            json!({"username": "ada", "password": ["hunter2"]}),
            400,
            "has to be text",
        ),
        (
            "POST /access/refresh_jwt",
            json!({"refresh_token": session.token}),
            401,
            "Invalid Refresh Token",
        ),
    ] {
        let (code, answer) = printer.ask(line, &user, body).await;

        assert_eq!(code, status, "{line} {answer}");
        assert!(message_of(&answer).contains(reason), "{line} {answer}");
        assert!(!answer.to_string().contains("hunter2"));
    }
}

#[tokio::test]
async fn a_new_api_key_replaces_the_old_one() {
    let printer = Printer::among_strangers().await;

    let read = printer.with_key("GET /access/api_key", json!({})).await;
    let renewed = printer.with_key("POST /access/api_key", json!({})).await;
    let renewed = renewed.as_str().unwrap();

    let with = async |key: &str| {
        printer
            .send("GET /server/info", &[("x-api-key", key)], "")
            .await
            .0
    };

    assert_eq!(read, KEY);
    assert_eq!(renewed.len(), 32);
    assert_eq!(with(KEY).await, 401);
    assert_eq!(with(renewed).await, 200);
}

#[tokio::test]
async fn a_backup_is_its_owners_alone_and_nobody_is_served_it() {
    let printer = Printer::among_strangers().await;

    printer.create("ada").await;
    printer
        .with_key(
            "POST /server/database/backup",
            json!({"filename": "one.db"}),
        )
        .await;

    for file in ["backup/database/one.db", "tiller.redb"] {
        let mode = fs::metadata(printer.at(file)).unwrap().permissions().mode();

        assert_eq!(mode & 0o777, 0o600, "{file}");
    }

    for path in [
        "backup/database/one.db",
        "gcodes/../backup/database/one.db",
        "gcodes/%2e%2e/tiller.redb",
        "data/tiller.redb",
    ] {
        let (status, _) = printer
            .send(
                &format!("GET /server/files/{path}"),
                &[("x-api-key", KEY)],
                "",
            )
            .await;

        assert!((400..500).contains(&status), "{path} {status}");
    }
}

#[tokio::test]
async fn the_users_are_not_in_the_database_clients_read() {
    let printer = Printer::among_strangers().await;

    printer.create("ada").await;

    let listed = printer
        .with_key("GET /server/database/list", json!({}))
        .await;
    let (status, _) = printer
        .send(
            "GET /server/database/item?namespace=authorized_users",
            &[("x-api-key", KEY)],
            "",
        )
        .await;

    assert_eq!(listed["namespaces"], json!([]));
    assert_eq!(status, 403);
}
