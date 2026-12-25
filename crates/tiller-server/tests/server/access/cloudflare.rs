use std::{fs, time::Duration};

use base64::{Engine as _, prelude::BASE64_URL_SAFE_NO_PAD};
use futures_util::FutureExt as _;
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use tiller_config::{Config, HostPattern};
use tiller_protocol::KlippyState;
use tiller_server::{DoorError, Limits, RecentLog};
use tokio::time::timeout;
use tracing_subscriber::{EnvFilter, fmt::layer, layer::SubscriberExt as _, registry};

use crate::access::{
    bench::{KEY, PASSWORD, PATIENCE, Printer, STOP},
    pretend_access::{
        DOOR, PretendAccess, SOMEBODY, TEAM, TeamKey, claims, door_to_cloudflare, now,
        through_the_tunnel, unsigned, without_access,
    },
};

const DAY: Duration = Duration::from_hours(24);
const INFO: &str = "GET /server/info";
const STOP_BY_HTTP: &str = "POST /printer/emergency_stop";

struct Outside {
    printer: Printer,
    access: PretendAccess,
    key: TeamKey,
}

impl Outside {
    async fn new() -> Self {
        Self::with(door_to_cloudflare(), Limits::default()).await
    }

    async fn with(config: Config, limits: Limits) -> Self {
        let key = TeamKey::make("the key");
        let access = PretendAccess::with_keys(&[&key]).await;
        let printer = Printer::start_on(access.reached_from(), config, limits).await;

        Self {
            printer,
            access,
            key,
        }
    }

    async fn status(&self, line: &str, assertion: &str) -> u16 {
        self.printer
            .send(line, &through_the_tunnel(assertion), "")
            .await
            .0
    }

    async fn result(&self, line: &str, assertion: &str) -> Value {
        let (status, mut answer) = self
            .printer
            .send(line, &through_the_tunnel(assertion), "")
            .await;

        assert_eq!(status, 200, "{line} {answer}");

        answer["result"].take()
    }
}

fn words_of(answer: &Value) -> &str {
    answer["error"]["message"].as_str().unwrap()
}

fn signed_with_the_public_key(key: &TeamKey, claims: &Value) -> String {
    const BLOCK: usize = 64;

    let signed = unsigned(
        &json!({"alg": "HS256", "kid": key.id, "typ": "JWT"}),
        claims,
    );
    let mut secret = Sha256::digest(key.modulus()).to_vec();

    secret.resize(BLOCK, 0);

    let padded = |with: u8| secret.iter().map(|byte| byte ^ with).collect::<Vec<_>>();
    let inner = Sha256::digest([padded(0x36), signed.clone().into_bytes()].concat());

    let tag = Sha256::digest([padded(0x5c), inner.to_vec()].concat());

    format!("{signed}.{}", BASE64_URL_SAFE_NO_PAD.encode(tag))
}

#[tokio::test]
async fn whoever_cloudflare_vouches_for_comes_in_without_a_second_login() {
    let mut config = door_to_cloudflare();

    config.access.force_logins = true;

    let outside = Outside::with(config, Limits::default()).await;
    let printer = &outside.printer;
    let assertion = outside.key.vouches();

    printer.create("grace").await;
    fs::write(printer.at("gcodes/part.gcode"), "G28").unwrap();

    let user = outside.result("GET /access/user", &assertion).await;
    let info = outside.result("GET /access/info", &assertion).await;
    let users = outside.result("GET /access/users/list", &assertion).await;
    let (downloaded, part) = printer
        .send(
            "GET /server/files/gcodes/part.gcode",
            &through_the_tunnel(&assertion),
            "",
        )
        .await;

    assert_eq!(outside.status(INFO, &assertion).await, 200);
    assert_eq!((downloaded, part), (200, json!("G28")));
    assert_eq!(
        user,
        json!({"username": SOMEBODY, "source": "cloudflare", "created_on": null})
    );
    assert_eq!(info["login_required"], false);
    assert_eq!(info["trusted"], true);
    assert_eq!(info["available_sources"], json!(["moonraker"]));
    assert_eq!(users["users"].as_array().unwrap().len(), 1);
    assert_eq!(printer.send(INFO, &[], "").await.0, 401);
    assert_eq!(outside.access.times_asked(), 1);
}

#[tokio::test]
async fn the_token_an_app_shows_to_cloudflare_is_not_taken_for_a_login_of_ours() {
    let outside = Outside::new().await;
    let assertion = outside.key.vouches();
    let mut headers = through_the_tunnel(&assertion);

    headers.push(("authorization", "Bearer oauth:opaque"));

    let (status, _) = outside.printer.send(INFO, &headers, "").await;
    let connected = outside.printer.connect_to("/websocket", &headers).await;

    assert_eq!(status, 200);
    assert!(connected.is_ok());

    headers.pop();
    headers.push(("authorization", "Bearer not.a.login"));

    assert_eq!(outside.printer.send(INFO, &headers, "").await.0, 401);
}

#[tokio::test]
async fn the_website_and_its_socket_work_over_the_name_as_they_are() {
    let outside = Outside::new().await;
    let assertion = outside.key.vouches();
    let origin = format!("https://{DOOR}");
    let mut headers = through_the_tunnel(&assertion);

    headers.push(("origin", &origin));

    let mut client = outside
        .printer
        .connect_to("/websocket", &headers)
        .await
        .unwrap();

    let identified = client
        .ask(
            "server.connection.identify",
            json!({"client_name": "x", "version": "1", "type": "web", "url": "x"}),
        )
        .await;

    assert!(identified.is_ok());
    assert!(client.ask("printer.info", json!({})).await.is_ok());
    assert!(
        outside
            .printer
            .connect_to("/klippysocket", &headers)
            .await
            .is_ok()
    );
    assert_ne!(outside.status("GET /", &assertion).await, 403);

    let last = headers.len() - 1;

    headers[last] = ("origin", "https://evil.example");

    assert_eq!(
        outside
            .printer
            .connect_to("/websocket", &headers)
            .await
            .err(),
        Some(403)
    );

    client.ask(STOP, json!({})).await.unwrap();
    outside.printer.is_stopped().await;
}

fn with_a_wrong_claim(key: &TeamKey) -> Vec<(String, DoorError)> {
    [
        ("exp", json!(now() - 1), DoorError::Expired),
        ("exp", json!(now()), DoorError::Expired),
        ("exp", Value::Null, DoorError::Unreadable),
        ("nbf", json!(now() + 600), DoorError::NotYetValid),
        ("aud", json!(["4714c1"]), DoorError::AnotherApplication),
        ("aud", json!("4714c1"), DoorError::AnotherApplication),
        ("aud", json!([]), DoorError::AnotherApplication),
        ("type", json!("org"), DoorError::AnotherApplication),
        (
            "iss",
            json!("https://evil.cloudflareaccess.com"),
            DoorError::AnotherTeam,
        ),
        (
            "iss",
            json!(format!("{TEAM}.evil.example")),
            DoorError::AnotherTeam,
        ),
        ("email", json!("_TRUSTED_USER_"), DoorError::NamesNobody),
        ("email", json!("ada\n@example.com"), DoorError::NamesNobody),
        ("email", json!(" "), DoorError::NamesNobody),
    ]
    .into_iter()
    .map(|(field, value, reason)| {
        let mut claims = claims(DAY);

        claims[field] = value;
        (key.sign(&key.header(), &claims), reason)
    })
    .collect()
}

fn with_a_wrong_header(key: &TeamKey) -> Vec<(String, DoorError)> {
    [
        ("alg", json!("RS512"), DoorError::AnotherAlgorithm),
        ("crit", json!(["exp"]), DoorError::Unreadable),
        ("kid", Value::Null, DoorError::Unreadable),
    ]
    .into_iter()
    .map(|(field, value, reason)| {
        let mut header = key.header();

        header[field] = value;
        (key.sign(&header, &claims(DAY)), reason)
    })
    .collect()
}

fn not_signed_by_the_team(key: &TeamKey) -> Vec<(String, DoorError)> {
    let good = key.vouches();
    let without_an_algorithm = json!({"alg": "none", "kid": key.id});
    let mut longer = claims(DAY);

    longer["exp"] = json!(now() + 2 * DAY.as_secs());

    let (_, signature) = good.rsplit_once('.').unwrap();
    let unsigned_and_said_so = unsigned(&without_an_algorithm, &claims(DAY));
    let altered = unsigned(&key.header(), &longer);

    vec![
        (String::new(), DoorError::Unreadable),
        ("a.b.c".to_owned(), DoorError::Unreadable),
        ("a".repeat(20_000), DoorError::Unreadable),
        (
            format!("{unsigned_and_said_so}."),
            DoorError::AnotherAlgorithm,
        ),
        (
            format!("{unsigned_and_said_so}.{signature}"),
            DoorError::AnotherAlgorithm,
        ),
        (
            signed_with_the_public_key(key, &claims(DAY)),
            DoorError::AnotherAlgorithm,
        ),
        (format!("{altered}."), DoorError::WrongSignature),
        (format!("{altered}.{signature}"), DoorError::WrongSignature),
        (TeamKey::make(&key.id).vouches(), DoorError::WrongSignature),
        (
            TeamKey::make("another key").vouches(),
            DoorError::UnknownKey,
        ),
    ]
}

#[tokio::test]
async fn nothing_but_a_good_assertion_opens_the_door() {
    let outside = Outside::new().await;
    let key = &outside.key;
    let printer = &outside.printer;

    let good = key.vouches();
    let bad = [
        with_a_wrong_claim(key),
        with_a_wrong_header(key),
        not_signed_by_the_team(key),
    ]
    .concat();

    for (assertion, reason) in bad {
        let mut headers = through_the_tunnel(&assertion);

        headers.push(("x-api-key", KEY));

        for line in [INFO, "GET /", "GET /access/info", STOP_BY_HTTP] {
            let (status, answer) = printer.send(line, &headers, "").await;

            assert_eq!(status, 403, "{reason:?} {line}");
            assert_eq!(words_of(&answer), reason.to_string(), "{line}");
        }

        for path in ["/websocket", "/klippysocket"] {
            assert_eq!(
                printer.connect_to(path, &headers).await.err(),
                Some(403),
                "{reason:?} {path}"
            );
        }
    }

    let mut twice = through_the_tunnel(&good);

    twice.push(("cf-access-jwt-assertion", &good));

    assert_eq!(printer.send(INFO, &twice, "").await.0, 403);
    assert_eq!(outside.status(INFO, &good).await, 200);
    assert_eq!(outside.access.times_asked(), 1);

    printer.reaches(KlippyState::Ready).await;
}

#[tokio::test]
async fn no_other_credential_stands_in_for_the_assertion() {
    let outside = Outside::new().await;
    let printer = &outside.printer;
    let bearer = format!("Bearer {}", printer.create("ada").await.token);
    let cookie = format!("CF_Authorization={}", outside.key.vouches());

    for credential in [
        ("x-api-key", KEY),
        ("authorization", bearer.as_str()),
        ("cookie", cookie.as_str()),
        ("cf-access-authenticated-user-email", SOMEBODY),
    ] {
        for headers in [
            [without_access(DOOR), vec![credential]].concat(),
            vec![("host", DOOR), credential],
            vec![("host", "PRINTER.example.com.:443"), credential],
        ] {
            let (status, answer) = printer.send(INFO, &headers, "").await;

            assert_eq!(status, 403, "{headers:?}");
            assert!(words_of(&answer).contains("own address"), "{answer}");
        }
    }

    let login = json!({"username": "ada", "password": PASSWORD});
    let (status, _) = printer
        .ask("POST /access/login", &without_access(DOOR), login)
        .await;

    assert_eq!(status, 403);
}

#[tokio::test]
async fn a_refusal_tells_the_owner_what_to_set_right() {
    let outside = Outside::new().await;
    let key = &outside.key;

    for (field, value, word) in [
        ("aud", json!(["4714c1"]), "`audience`"),
        ("iss", json!("https://other.cloudflareaccess.com"), "`team`"),
        ("nbf", json!(now() + 600), "clock"),
        ("exp", json!(now() - 1), "sign in again"),
    ] {
        let mut claims = claims(DAY);

        claims[field] = value;

        let assertion = key.sign(&key.header(), &claims);
        let (_, answer) = outside
            .printer
            .send(INFO, &through_the_tunnel(&assertion), "")
            .await;

        assert!(words_of(&answer).contains(word), "{answer}");
    }
}

#[tokio::test]
async fn cloudflares_headers_give_nothing_under_any_other_name() {
    let mut config = door_to_cloudflare();

    config.server.allowed_hosts =
        vec![HostPattern::try_from("other.example.com".to_owned()).unwrap()];

    let outside = Outside::with(config, Limits::default()).await;
    let printer = &outside.printer;
    let assertion = outside.key.vouches();

    for host in [
        "localhost",
        "voron.local",
        "192.168.1.7",
        "other.example.com",
    ] {
        let mut headers = through_the_tunnel(&assertion);

        headers[0] = ("host", host);

        assert_eq!(printer.send(INFO, &headers, "").await.0, 401, "{host}");
        assert_eq!(
            printer.send(STOP_BY_HTTP, &headers, "").await.0,
            401,
            "{host}"
        );

        headers.push(("x-api-key", KEY));

        assert_eq!(printer.send(INFO, &headers, "").await.0, 200, "{host}");
    }

    for forged in [
        ("cf-access-jwt-assertion", assertion.as_str()),
        ("cf-access-authenticated-user-email", SOMEBODY),
        ("cf-connecting-ip", "192.168.1.7"),
    ] {
        assert_eq!(printer.send(INFO, &[forged], "").await.0, 401, "{forged:?}");
    }

    assert_eq!(printer.send(INFO, &[], "").await.0, 200);
    assert_eq!(outside.access.times_asked(), 0);
}

#[tokio::test]
async fn a_tunnel_nobody_told_us_of_is_no_way_home() {
    let mut config = Config::default();

    config.server.allowed_hosts = vec![HostPattern::try_from(DOOR.to_owned()).unwrap()];

    let printer = Printer::start(config, Limits::default()).await;
    let claims_to_be_at_home = |host: &'static str| {
        let mut headers = without_access(host);

        headers.retain(|(name, _)| *name != "x-forwarded-for");
        headers.push(("x-forwarded-for", "192.168.1.7"));
        headers
    };
    let without_addresses = |host: &'static str| {
        vec![
            ("host", host),
            ("cdn-loop", "cloudflare"),
            ("cf-ray", "230b030023ae2822-SJC"),
        ]
    };

    for host in [DOOR, "localhost", "127.0.0.1:7125"] {
        for headers in [
            without_access(host),
            claims_to_be_at_home(host),
            without_addresses(host),
            vec![("host", host), ("cdn-loop", "cloudflare")],
        ] {
            assert_eq!(printer.send(INFO, &headers, "").await.0, 401, "{headers:?}");
            assert_eq!(
                printer.send(STOP_BY_HTTP, &headers, "").await.0,
                401,
                "{headers:?}"
            );
            assert_eq!(
                printer.connect_to("/klippysocket", &headers).await.err(),
                Some(401)
            );
        }
    }

    printer.reaches(KlippyState::Ready).await;
}

#[tokio::test]
async fn keys_that_change_are_followed_without_a_restart() {
    let outside = Outside::with(
        door_to_cloudflare(),
        Limits {
            look_for_cloudflare_keys_every: Duration::ZERO,
            ..Limits::default()
        },
    )
    .await;
    let next = TeamKey::make("the next key");

    assert_eq!(outside.status(INFO, &outside.key.vouches()).await, 200);
    assert_eq!(outside.status(INFO, &next.vouches()).await, 403);

    outside.access.publish(&[&outside.key, &next]);

    assert_eq!(outside.status(INFO, &next.vouches()).await, 200);
    assert_eq!(outside.status(INFO, &outside.key.vouches()).await, 200);

    outside.access.publish(&[&next]);

    assert_eq!(
        outside
            .status(INFO, &TeamKey::make("no key").vouches())
            .await,
        403
    );
    assert_eq!(outside.status(INFO, &outside.key.vouches()).await, 403);
    assert_eq!(outside.status(INFO, &next.vouches()).await, 200);
}

#[tokio::test]
async fn unknown_keys_do_not_have_cloudflare_asked_again_and_again() {
    let outside = Outside::new().await;
    let unknown = TeamKey::make("another key").vouches();

    for _ in 0..5 {
        assert_eq!(outside.status(INFO, &unknown).await, 403);
    }

    assert_eq!(outside.status(INFO, &outside.key.vouches()).await, 200);
    assert_eq!(outside.access.times_asked(), 1);
}

#[tokio::test]
async fn a_key_cloudflare_took_back_is_forgotten_in_time() {
    let outside = Outside::with(
        door_to_cloudflare(),
        Limits {
            look_for_cloudflare_keys_every: Duration::ZERO,
            cloudflare_keys_stay_fresh: Duration::ZERO,
            ..Limits::default()
        },
    )
    .await;
    let assertion = outside.key.vouches();

    assert_eq!(outside.status(INFO, &assertion).await, 200);

    outside.access.publish(&[&TeamKey::make("the next key")]);

    timeout(PATIENCE, async {
        while outside.status(INFO, &assertion).await == 200 {}
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn without_internet_the_home_goes_on_and_the_door_stays_shut() {
    let access = PretendAccess::that_never_answers().await;
    let printer = Printer::start_on(
        access.reached_from(),
        door_to_cloudflare(),
        Limits {
            cloudflare_answer: Duration::from_millis(250),
            ..Limits::default()
        },
    )
    .await;
    let assertion = TeamKey::make("the key").vouches();
    let headers = through_the_tunnel(&assertion);

    assert_eq!(access.times_asked(), 0);

    let at_the_door = printer.send(INFO, &headers, "");

    tokio::pin!(at_the_door);

    tokio::select! {
        answer = &mut at_the_door => panic!("the door answered {answer:?}"),
        asked = timeout(PATIENCE, access.is_asked()) => asked.unwrap(),
    }

    let mut client = printer.connect().await;

    assert_eq!(printer.send(INFO, &[], "").await.0, 200);

    client.ask(STOP, json!({})).await.unwrap();
    printer.is_stopped().await;

    assert!((&mut at_the_door).now_or_never().is_none());

    let (status, answer) = at_the_door.await;

    assert_eq!(status, 503, "{answer}");
    assert_eq!(printer.send(INFO, &headers, "").await.0, 503);
    assert_eq!(access.times_asked(), 1);
}

#[tokio::test]
async fn keys_are_taken_only_from_whom_a_public_authority_calls_the_team() {
    let key = TeamKey::make("the key");
    let access = PretendAccess::with_keys(&[&key]).await;
    let printer = Printer::start_on(
        access.shown_another_certificate(),
        door_to_cloudflare(),
        Limits::default(),
    )
    .await;
    let assertion = key.vouches();

    let (status, _) = printer
        .send(INFO, &through_the_tunnel(&assertion), "")
        .await;

    assert_eq!(status, 503);
    assert_eq!(access.times_asked(), 0);
}

#[tokio::test]
async fn a_connection_ends_with_the_session_it_came_with_and_the_one_at_home_stays() {
    let outside = Outside::new().await;
    let printer = &outside.printer;
    let bearer = format!("Bearer {}", printer.create("grace").await.token);
    let short = outside.key.vouches_for(Duration::from_secs(2));
    let mut headers = through_the_tunnel(&short);
    let mut at_home = printer.connect().await;

    let mut vouched = printer.connect_to("/websocket", &headers).await.unwrap();
    let mut bridge = printer.connect_to("/klippysocket", &headers).await.unwrap();

    headers.push(("authorization", &bearer));

    let mut signed_in = printer.connect_to("/websocket", &headers).await.unwrap();

    assert!(vouched.ask("server.info", json!({})).await.is_ok());
    assert_eq!(
        signed_in.ask("access.get_user", json!({})).await.unwrap()["username"],
        "grace"
    );

    for client in [&mut vouched, &mut signed_in] {
        while let Some(frame) = client.next_frame().await {
            assert!(!frame.is_close(), "a farewell keeps mainsail away");
        }
    }

    while bridge
        .next_frame()
        .await
        .is_some_and(|frame| !frame.is_close())
    {}

    assert!(at_home.ask("server.info", json!({})).await.is_ok());
    assert_eq!(outside.status(INFO, &short).await, 403);
}

#[tokio::test]
async fn a_print_from_outside_is_theirs_in_the_history_and_no_log_names_them() {
    let log = RecentLog::default();

    tracing::subscriber::set_global_default(
        registry()
            .with(EnvFilter::new("info"))
            .with(layer().with_ansi(false).with_writer(log.clone())),
    )
    .unwrap();

    let key = TeamKey::make("the key");
    let access = PretendAccess::with_keys(&[&key]).await;
    let printer = Printer::start_on(
        access.reached_from().with_log(log.clone()),
        door_to_cloudflare(),
        Limits::default(),
    )
    .await;
    let assertion = key.vouches();
    let headers = through_the_tunnel(&assertion);
    let mut at_home = printer.connect().await;

    fs::write(printer.at("gcodes/part.gcode"), "G28\nG1 X10 F600\n").unwrap();

    let mut away = printer.connect_to("/websocket", &headers).await.unwrap();

    away.ask("printer.print.start", json!({"filename": "part.gcode"}))
        .await
        .unwrap();

    let begun = at_home.hears("notify_history_changed").await;

    for method in ["access.logout", "access.user.password"] {
        let (code, words) = away
            .ask(
                method,
                json!({"password": PASSWORD, "new_password": PASSWORD}),
            )
            .await
            .unwrap_err();

        assert_eq!(code, 400);
        assert!(words.contains("/cdn-cgi/access/logout"), "{words}");
    }

    let written = String::from_utf8(log.text().unwrap()).unwrap();

    assert_eq!(begun[0]["job"]["user"], SOMEBODY);
    assert!(written.contains("a client connected"), "{written}");
    assert!(!written.contains(SOMEBODY), "{written}");
    assert!(!written.contains(&assertion), "{written}");
}

#[tokio::test]
async fn a_service_token_comes_in_under_its_own_id() {
    let outside = Outside::new().await;
    let key = &outside.key;
    let id = "e367826f93b8d71185e03fe518aff3b4.access";
    let mut claims = claims(DAY);

    let fields = claims.as_object_mut().unwrap();

    fields.retain(|name, _| ["type", "aud", "exp", "iss", "iat"].contains(&name.as_str()));
    fields.extend([
        ("common_name".to_owned(), json!(id)),
        ("sub".to_owned(), json!("")),
    ]);

    let assertion = key.sign(&key.header(), &claims);
    let user = outside.result("GET /access/user", &assertion).await;

    assert_eq!(user["username"], id);
}
