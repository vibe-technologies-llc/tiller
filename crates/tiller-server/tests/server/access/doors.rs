use std::{fs, time::Duration};

use serde_json::json;
use tiller_config::{Config, HostPattern};
use tiller_protocol::KlippyState;
use tiller_server::{Limits, Moment};

use crate::access::bench::{KEY, PASSWORD, Printer, nobody_trusted};

const DOWNLOAD: &str = "/server/files/gcodes/part.gcode";
const FORM: (&str, &str) = ("content-type", "multipart/form-data; boundary=x");
const UPLOAD: &str = "--x\r\ncontent-disposition: form-data; name=\"file\"; filename=\"new.gcode\"\
    \r\n\r\nG28\r\n--x--\r\n";

#[tokio::test]
async fn a_stranger_is_refused_everything_but_signing_in() {
    let printer = Printer::among_strangers().await;

    fs::write(printer.at("gcodes/part.gcode"), "G28").unwrap();

    for line in [
        "GET /server/info",
        "GET /server/config",
        "GET /server/files/list",
        "GET /server/files/gcodes/part.gcode",
        "GET /server/files/klippy.log",
        "GET /server/files/moonraker.log",
        "DELETE /server/files/gcodes/part.gcode",
        "GET /printer/info",
        "GET /printer/objects/query?fan",
        "POST /printer/gcode/script?script=G28",
        "POST /printer/emergency_stop",
        "POST /server/database/backup",
        "GET /access/user",
        "POST /access/user",
        "DELETE /access/user?username=ada",
        "GET /access/users/list",
        "GET /access/api_key",
        "POST /access/api_key",
        "GET /access/oneshot_token",
        "POST /access/logout",
        "POST /access/user/password",
    ] {
        assert_eq!(
            printer.send(line, &[], "").await,
            (
                401,
                json!({"error": {"code": 401, "message": "Unauthorized"}})
            ),
            "{line}"
        );
    }

    assert_eq!(
        printer
            .send("POST /server/files/upload", &[FORM], UPLOAD)
            .await
            .0,
        401
    );
    assert!(!printer.at("gcodes/new.gcode").exists());
    assert!(printer.at("gcodes/part.gcode").exists());
    assert_eq!(
        printer.connect_to("/klippysocket", &[]).await.err(),
        Some(401)
    );
    assert_eq!(printer.send("GET /", &[], "").await.0 / 100 % 2, 0);

    printer.reaches(KlippyState::Ready).await;
}

#[tokio::test]
async fn json_rpc_over_http_passes_the_same_gate() {
    let printer = Printer::among_strangers().await;
    let call = |method: &str| json!({"jsonrpc": "2.0", "method": method, "id": 1});
    let path = "POST /server/jsonrpc";

    let (status, refused) = printer.ask(path, &[], call("server.info")).await;
    let (_, info) = printer.ask(path, &[], call("access.info")).await;
    let (_, known) = printer
        .ask(path, &[("x-api-key", KEY)], call("server.info"))
        .await;

    assert_eq!(status, 200);
    assert_eq!(
        refused["error"],
        json!({"code": -32602, "message": "Unauthorized"})
    );
    assert_eq!(info["result"]["trusted"], false);
    assert_eq!(known["result"]["klippy_state"], "ready");
}

#[tokio::test]
async fn each_credential_opens_calls_downloads_and_uploads() {
    let printer = Printer::among_strangers().await;
    let session = printer.create("ada").await;
    let bearer = format!("Bearer {}", session.token);

    fs::write(printer.at("gcodes/part.gcode"), "G28").unwrap();

    for header in [
        ("authorization", bearer.as_str()),
        ("x-access-token", session.token.as_str()),
        ("x-api-key", KEY),
    ] {
        let (status, contents) = printer
            .send(&format!("GET {DOWNLOAD}"), &[header], "")
            .await;
        let (uploaded, _) = printer
            .send("POST /server/files/upload", &[header, FORM], UPLOAD)
            .await;

        assert_eq!(printer.send("GET /server/info", &[header], "").await.0, 200);
        assert_eq!((status, contents), (200, json!("G28")));
        assert_eq!(uploaded, 201);
    }

    let in_the_query = format!("GET /server/info?access_token={}", session.token);

    assert_eq!(printer.send(&in_the_query, &[], "").await.0, 200);
}

#[tokio::test]
async fn a_download_link_carries_a_one_shot_token() {
    let printer = Printer::among_strangers().await;
    let link = format!("GET {DOWNLOAD}?token={}", printer.one_shot_token().await);

    fs::write(printer.at("gcodes/part.gcode"), "G28").unwrap();

    assert_eq!(printer.send(&link, &[], "").await, (200, json!("G28")));
    assert_eq!(printer.send(&link, &[], "").await.0, 401);
}

#[tokio::test]
async fn an_upload_with_a_one_shot_token_may_also_start_the_print() {
    let printer = Printer::among_strangers().await;
    let line = format!(
        "POST /server/files/upload?token={}",
        printer.one_shot_token().await
    );
    let body = UPLOAD.replacen(
        "--x\r\n",
        "--x\r\ncontent-disposition: form-data; name=\"print\"\r\n\r\ntrue\r\n--x\r\n",
        1,
    );

    let (status, uploaded) = printer.send(&line, &[FORM], &body).await;

    assert_eq!(status, 201);
    assert_eq!(uploaded["print_started"], true);
}

#[tokio::test]
async fn credentials_past_their_time_are_refused() {
    let printer = Printer::among_strangers().await;
    let access = printer.app.access();
    let now = Moment::now();
    let earlier = |seconds| Moment {
        clock: now.clock - Duration::from_secs(seconds),
        steady: now
            .steady
            .checked_sub(Duration::from_secs(seconds))
            .unwrap(),
    };
    let headers = [("x-api-key", KEY)]
        .into_iter()
        .map(|(name, value)| (name.parse().unwrap(), value.parse().unwrap()))
        .collect();

    printer.create("ada").await;

    let holder = access.visitor(printer.address, &headers, "", None, now);
    let old = access.issue_one_shot_token(&holder, earlier(5)).unwrap();
    let fresh = access.issue_one_shot_token(&holder, now).unwrap();

    for (token, status) in [(&old, 401), (&fresh, 200)] {
        let line = format!("GET /server/info?token={}", token.reveal());

        assert_eq!(printer.send(&line, &[], "").await.0, status);
    }
}

#[tokio::test]
async fn somebody_at_home_needs_no_credential_and_a_wrong_one_is_still_refused() {
    let printer = Printer::at_home().await;

    assert_eq!(printer.send("GET /server/info", &[], "").await.0, 200);
    assert_eq!(
        printer.with_token("GET /server/info", "a.b.c").await,
        (
            401,
            json!({"error": {"code": 401, "message": "JWT Decode Error"}})
        )
    );
    assert_eq!(
        printer
            .send("GET /server/info", &[("x-api-key", "wrong")], "")
            .await
            .0,
        401
    );
    assert_eq!(
        printer
            .with_token("POST /printer/emergency_stop", "a.b.c")
            .await
            .0,
        200
    );

    printer.is_stopped().await;
}

#[tokio::test]
async fn who_comes_through_a_proxy_is_judged_by_their_own_address() {
    let printer = Printer::at_home().await;
    let from = async |address: &str| {
        printer
            .send("GET /server/info", &[("x-forwarded-for", address)], "")
            .await
            .0
    };

    assert_eq!(from("192.168.1.7").await, 200);
    assert_eq!(from("203.0.113.7").await, 401);
    assert_eq!(from("192.168.1.7, 203.0.113.7").await, 401);

    let mut config = Config::default();

    config.access.trusted_proxies.clear();

    let without_a_proxy = Printer::start(config, Limits::default()).await;

    assert_eq!(
        without_a_proxy
            .send(
                "GET /server/info",
                &[("x-forwarded-for", "192.168.1.7")],
                ""
            )
            .await
            .0,
        401
    );
}

#[tokio::test]
async fn a_rebound_name_reaches_nothing() {
    let mut config = Config::default();

    config.server.allowed_hosts =
        vec![HostPattern::try_from("printer.example.com".to_owned()).unwrap()];

    let printer = Printer::start(config, Limits::default()).await;
    let evil = [("host", "evil.example"), ("origin", "http://evil.example")];

    for line in [
        "GET /server/info",
        "GET /access/info",
        "POST /printer/emergency_stop",
        "GET /",
        "OPTIONS /server/info",
    ] {
        let (status, answer) = printer.send(line, &evil, "").await;
        let message = answer["error"]["message"].as_str().unwrap();

        assert_eq!(status, 403, "{line}");
        assert!(message.contains("evil.example"), "{message}");
        assert!(message.contains("allowed_hosts"), "{message}");
    }

    for path in ["/websocket", "/klippysocket"] {
        assert_eq!(printer.connect_to(path, &evil).await.err(), Some(403));
    }

    for host in ["localhost", "voron.local:7125", "printer.example.com"] {
        let (status, _) = printer
            .send("GET /server/info", &[("host", host)], "")
            .await;

        assert_eq!(status, 200, "{host}");
    }
}

#[tokio::test]
async fn a_restored_backup_brings_back_its_users_and_judges_everybody_again() {
    let printer = Printer::start(nobody_trusted(), Limits::default()).await;
    let old = printer.create("old").await;

    printer
        .with_key(
            "POST /server/database/backup",
            json!({"filename": "one.db"}),
        )
        .await;

    let new = printer.create("new").await;
    let new_bearer = format!("Bearer {}", new.token);
    let mut newcomer = printer
        .connect_to("/websocket", &[("authorization", &new_bearer)])
        .await
        .unwrap();

    assert!(newcomer.ask("server.info", json!({})).await.is_ok());

    let restored = printer
        .with_key(
            "POST /server/database/restore",
            json!({"filename": "one.db"}),
        )
        .await;

    assert_eq!(
        restored["restored_tables"],
        json!([
            "items",
            "gcode_files",
            "gcode_checks",
            "imported_items",
            "lights",
            "jobs",
            "job_details",
            "job_totals",
            "last_job",
            "newest_job_of_file",
            "imported_jobs",
            "imported_totals",
            "users",
            "access"
        ])
    );
    assert_eq!(newcomer.next_frame().await, None);
    assert_eq!(
        printer.with_token("GET /server/info", &new.token).await.0,
        401
    );
    assert_eq!(
        printer.with_token("GET /server/info", &old.token).await.0,
        200
    );
    assert_eq!(
        printer
            .ask(
                "POST /access/login",
                &[],
                json!({"username": "old", "password": PASSWORD})
            )
            .await
            .0,
        200
    );
}
