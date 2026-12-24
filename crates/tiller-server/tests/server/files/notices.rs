use std::{fs, time::Duration};

use base64::{Engine as _, engine::general_purpose::STANDARD};
use jiff::{Timestamp, ToSpan as _, tz::TimeZone};
use serde_json::{Value, json};
use tiller_config::Config;
use tiller_protocol::objects::{JobState, PRINT_STATS, VIRTUAL_SDCARD};
use tiller_server::{Limits, Order, RecentLog, import};
use tokio::time::{sleep, timeout};
use tracing_subscriber::{EnvFilter, fmt::layer, layer::SubscriberExt as _, registry};

use crate::{
    ffmpeg::install_ffmpeg,
    files::{
        dropped_link::attentive,
        history::{EXTRUDING, ask},
        metadata::IMAGE_64,
        pretend_services::{Answer, HOSTS, Letter, Pretend},
        printer::{LONG_PRINT, Printer},
    },
};

const AN_HOUR: Duration = Duration::from_hours(1);
const OUT_OF_RANGE: &str = "G28\nG1 X50 F300\nG1 X9000\n";
const TOKEN: &str = "tk_AgQdq7mVBoFD37zQVN29RhuMzNIz2";
const TELEGRAM_TOKEN: &str = "123456:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw";
const DISCORD_HOOK: &str =
    "https://discord.com/api/webhooks/1140000000000000000/w0rdsThatNobodyMayKnowAtAll";
const APPRISE_HOOK: &str = "https://apprise.example/in/aSecretPartOfThePath/";
const HOOK: &str = "https://hook.example/in/aSecretPartOfThePath?key=andAnotherSecretThere";

fn brisk() -> Limits {
    Limits {
        pause_worth_a_notice: Duration::from_millis(20),
        notice_again_after: Duration::from_millis(20),
        notice_again_after_at_most: Duration::from_millis(100),
        notice_answer: Duration::from_millis(500),
        ..attentive()
    }
}

async fn beside(pretend: &Pretend) -> Printer {
    let printer = Printer::start_beside_klipper_on(pretend.host(), brisk()).await;

    printer.put("gcodes/job/now.gcode", EXTRUDING);
    printer.put("gcodes/long.gcode", LONG_PRINT);
    printer.put("gcodes/bad.gcode", OUT_OF_RANGE);
    printer
}

async fn call(printer: &Printer, line: &str, body: Value) -> Value {
    let reply = printer.json(line, body).await;

    assert_eq!(reply.status, 200, "{:?}", reply.json());

    reply.json()["result"].take()
}

async fn add(printer: &Printer, asked: Value) -> Value {
    call(printer, "POST /tiller/notices/receiver", asked).await
}

async fn refused(printer: &Printer, line: &str, body: Value) -> String {
    let reply = printer.json(line, body).await;

    assert_eq!(reply.status, 400);

    reply.json()["error"]["message"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn prints(printer: &Printer, name: &str, until: JobState) {
    printer.starts_to_print(name).await;
    goes_on(printer, until).await;
}

async fn goes_on(printer: &Printer, until: JobState) {
    let is_reached = printer
        .klipper()
        .advance_until(AN_HOUR, |status| {
            status.raw(PRINT_STATS).unwrap()["state"] == json!(until)
        })
        .unwrap();

    assert!(is_reached);

    printer.sees_job(until).await;
}

async fn resume(printer: &Printer) {
    let time_passes = async {
        loop {
            printer
                .klipper()
                .advance(Duration::from_millis(100))
                .unwrap();
            sleep(Duration::from_millis(5)).await;
        }
    };

    tokio::select! {
        _ = call(printer, "POST /printer/print/resume", json!({})) => {}
        () = time_passes => {}
    }
}

fn titles(letters: &[Letter]) -> Vec<String> {
    letters
        .iter()
        .map(|letter| letter.json()["title"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn a_yes_is_enough_for_ntfy_to_tell_that_a_print_finished() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;

    let added = ask(&printer, "POST /tiller/notices/receiver").await;

    prints(&printer, "job/now.gcode", JobState::Complete).await;

    let letters = pretend.gets_only("ntfy.sh", 1).await;
    let said = letters[0].json();
    let topic = added["subscription"]["topic"].as_str().unwrap();

    assert_eq!(topic.len(), 26);
    assert_eq!(
        added["subscription"]["address"],
        format!("https://ntfy.sh/{topic}")
    );
    assert_eq!(
        added["subscription"]["qr_code_for_iphone"],
        format!("https://ntfy.sh/{topic}")
    );
    assert!(
        added["subscription"]["qr_code_for_android"]
            .as_str()
            .unwrap()
            .starts_with(&format!("ntfy://ntfy.sh/{topic}?display="))
    );
    assert_eq!(
        added["receiver"]["events"],
        json!(["finished", "failed", "paused", "shutdown"])
    );

    assert_eq!(letters[0].line, "POST / HTTP/1.1");
    assert_eq!(said["topic"], topic);
    assert_eq!(said["title"], "Finished: now.gcode");
    assert_eq!(said["priority"], 3);
    assert_eq!(said.get("actions"), None);
    assert_eq!(said.get("click"), None);

    let message = said["message"].as_str().unwrap();

    assert!(message.starts_with("It took "), "{message}");
    assert!(message.ends_with(" and 40 mm of filament."), "{message}");
}

#[tokio::test]
async fn a_failed_print_is_told_with_klippers_words_and_urgently() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;

    add(&printer, json!({})).await;
    prints(&printer, "bad.gcode", JobState::Error).await;

    let letters = pretend.gets_only("ntfy.sh", 1).await;
    let said = letters[0].json();
    let klippers_words = printer.klipper().status().raw(PRINT_STATS).unwrap()["message"].clone();

    assert_eq!(said["title"], "Failed: bad.gcode");
    assert_eq!(said["priority"], 5);
    assert!(
        said["message"].as_str().unwrap().starts_with(&format!(
            "Klipper says: {}",
            klippers_words.as_str().unwrap()
        )),
        "{said}"
    );
}

#[tokio::test]
async fn what_happens_while_tillerd_is_off_is_told_once_when_it_is_back() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;

    add(&printer, json!({})).await;
    printer.starts_to_print("long.gcode").await;
    printer.klipper().run_out_of_filament().unwrap();
    goes_on(&printer, JobState::Paused).await;

    let paused = pretend.gets(HOSTS[0], 1).await[0].json();

    let printer = printer.started_anew_on(pretend.host(), brisk()).await;

    printer.sees_job(JobState::Paused).await;
    pretend.gets_only("ntfy.sh", 1).await;
    printer.klipper().insert_filament().unwrap();
    resume(&printer).await;

    let stopped = printer.stopped_while(|klipper| {
        let is_complete = klipper
            .advance_until(AN_HOUR, |status| {
                status.raw(PRINT_STATS).unwrap()["state"] == "complete"
            })
            .unwrap();

        assert!(is_complete);
    });
    let printer = stopped.await.started(pretend.host(), brisk()).await;
    let both = pretend.gets_only("ntfy.sh", 2).await;

    let _printer = printer.started_anew_on(pretend.host(), brisk()).await;

    pretend.gets_only("ntfy.sh", 2).await;

    assert_eq!(paused["title"], "Paused: long.gcode");
    assert_eq!(paused["priority"], 4);
    assert!(
        paused["message"]
            .as_str()
            .unwrap()
            .starts_with("The filament ran out, says the sensor runout.\nPaused after "),
        "{paused}"
    );
    assert_eq!(
        titles(&both),
        ["Paused: long.gcode", "Finished: long.gcode"]
    );
}

#[tokio::test]
async fn a_shutdown_in_a_print_makes_one_notice_and_klippers_reason_is_in_it() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;

    add(&printer, json!({})).await;
    printer.starts_to_print("long.gcode").await;
    printer
        .klipper()
        .shut_down("MCU 'mcu' shutdown: Timer too close")
        .unwrap();

    let letters = pretend.gets_only("ntfy.sh", 1).await;
    let said = letters[0].json();

    assert_eq!(said["title"], "Failed: long.gcode");
    assert!(
        said["message"]
            .as_str()
            .unwrap()
            .contains("Timer too close"),
        "{said}"
    );
}

#[tokio::test]
async fn a_receiver_that_hangs_delays_neither_the_others_nor_the_status() {
    let pretend = Pretend::start().await;
    let printer = Printer::start_beside_klipper_on(
        pretend.host(),
        Limits {
            notice_answer: AN_HOUR,
            ..brisk()
        },
    )
    .await;

    printer.put("gcodes/long.gcode", LONG_PRINT);
    printer.put("gcodes/bad.gcode", OUT_OF_RANGE);
    pretend.answers("hook.example", Answer::Silence);
    add(&printer, json!({"service": "webhook", "address": HOOK})).await;
    add(&printer, json!({})).await;

    prints(&printer, "long.gcode", JobState::Complete).await;
    pretend.gets(HOSTS[2], 1).await;
    pretend.gets(HOSTS[0], 1).await;

    let asked = timeout(Duration::from_secs(5), ask(&printer, "GET /server/info"));

    assert_eq!(asked.await.unwrap()["klippy_state"], "ready");

    prints(&printer, "bad.gcode", JobState::Error).await;

    let told = pretend.gets_only("ntfy.sh", 2).await;

    pretend.gets_only("hook.example", 1).await;

    assert_eq!(titles(&told), ["Finished: long.gcode", "Failed: bad.gcode"]);

    printer.stopped().await;
}

#[tokio::test]
async fn a_server_out_of_order_is_tried_again_with_the_same_notice() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;

    pretend.answers("ntfy.sh", Answer::says("503 Service Unavailable", ""));
    add(&printer, json!({})).await;
    prints(&printer, "long.gcode", JobState::Complete).await;
    pretend.gets("ntfy.sh", 3).await;
    pretend.answers("ntfy.sh", Answer::says("200 OK", "{}"));

    let settled = pretend.gets("ntfy.sh", 4).await;

    let ids = settled
        .iter()
        .map(|letter| letter.json()["sequence_id"].clone())
        .collect::<Vec<_>>();

    assert!(ids.iter().all(|id| *id == ids[0]), "{ids:?}");
}

#[tokio::test]
async fn a_notice_is_not_sent_after_a_redirect() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;

    pretend.answers(
        "hook.example",
        Answer::leads_to("https://ntfy.example/elsewhere"),
    );

    let added = add(
        &printer,
        json!({"service": "webhook", "address": HOOK, "token": TOKEN}),
    )
    .await;
    let tested = call(
        &printer,
        "POST /tiller/notices/test",
        json!({"id": added["receiver"]["id"]}),
    )
    .await;

    pretend
        .each_gets_only([("hook.example", 1), ("ntfy.example", 0)])
        .await;

    assert_eq!(tested["arrived"], false);
    assert_eq!(
        tested["outcome"],
        "hook.example points to another address (307 Temporary Redirect), where a notice is not \
         sent after it"
    );
}

fn every_service() -> [Value; 6] {
    [
        json!({"address": "https://ntfy.example", "token": TOKEN}),
        json!({"service": "webhook", "address": HOOK, "token": TOKEN}),
        json!({"service": "discord", "address": DISCORD_HOOK}),
        json!({"service": "telegram", "token": TELEGRAM_TOKEN, "to": "-1001234567890"}),
        json!({
            "service": "matrix",
            "address": "https://matrix.example",
            "token": TOKEN,
            "to": "!printers:matrix.example"
        }),
        json!({"service": "apprise_json", "address": APPRISE_HOOK, "token": TOKEN}),
    ]
}

#[tokio::test]
async fn every_service_is_spoken_to_in_its_own_way() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;

    for service in every_service() {
        let mut asked = service;

        asked["opens"] = json!("https://printer.example.com");
        add(&printer, asked).await;
    }

    prints(&printer, "job/now.gcode", JobState::Complete).await;

    let letters = pretend
        .each_gets_only([
            ("ntfy.example", 1),
            ("hook.example", 1),
            ("discord.com", 1),
            ("api.telegram.org", 1),
            ("matrix.example", 1),
            ("apprise.example", 1),
        ])
        .await;
    let [ntfy, webhook, discord, telegram, matrix, apprise] =
        letters.each_ref().map(|told| &told[0]);
    let bearer = format!("Bearer {TOKEN}");

    assert_eq!(ntfy.header("authorization"), bearer);
    assert_eq!(ntfy.json()["click"], "https://printer.example.com");

    let posted = webhook.json();
    let mut fields = posted.as_object().unwrap().keys().collect::<Vec<_>>();

    fields.sort();

    assert_eq!(
        webhook.line,
        "POST /in/aSecretPartOfThePath?key=andAnotherSecretThere HTTP/1.1"
    );
    assert_eq!(webhook.header("authorization"), bearer);
    assert_eq!(
        fields,
        [
            "event",
            "filament_mm",
            "file",
            "id",
            "opens",
            "picture",
            "seconds",
            "share",
            "text",
            "time",
            "title",
            "urgency",
            "version"
        ]
    );
    assert_eq!(posted["version"], 1);
    assert_eq!(posted["event"], "finished");
    assert_eq!(posted["urgency"], "normal");
    assert_eq!(posted["file"], "job/now.gcode");
    assert_eq!(posted["picture"], Value::Null);
    assert!(posted["seconds"].as_u64().unwrap() > 0);

    assert_eq!(
        discord.line,
        "POST /api/webhooks/1140000000000000000/w0rdsThatNobodyMayKnowAtAll?wait=true HTTP/1.1"
    );
    assert_eq!(discord.json()["allowed_mentions"], json!({"parse": []}));
    assert_eq!(discord.json()["embeds"][0]["title"], "Finished: now.gcode");

    assert_eq!(
        telegram.line,
        format!("POST /bot{TELEGRAM_TOKEN}/sendMessage HTTP/1.1")
    );
    assert_eq!(telegram.json()["chat_id"], "-1001234567890");
    assert!(
        telegram.json()["text"]
            .as_str()
            .unwrap()
            .starts_with("Finished: now.gcode\nIt took ")
    );

    assert!(matrix.line.starts_with(
        "PUT /_matrix/client/v3/rooms/%21printers%3Amatrix.example/send/m.room.message/"
    ));
    assert_eq!(matrix.header("authorization"), bearer);
    assert_eq!(matrix.json()["msgtype"], "m.text");

    assert_eq!(apprise.line, "POST /in/aSecretPartOfThePath/ HTTP/1.1");
    assert_eq!(apprise.header("authorization"), bearer);
    assert_eq!(
        apprise.json(),
        json!({
            "version": "1.0",
            "title": posted["title"],
            "message": posted["text"],
            "attachments": [],
            "type": "success"
        })
    );
}

#[tokio::test]
async fn a_json_notifier_of_moonrakers_is_brought_over_with_its_login() {
    let home = tempfile::tempdir().unwrap();
    let data = home.path().join("data");
    let conf = data.join("config/moonraker.conf");

    fs::create_dir_all(data.join("config")).unwrap();
    fs::write(
        &conf,
        "[notifier house]\nurl: jsons://ada:hunter2@apprise.example/in\nevents: *\n",
    )
    .unwrap();

    let mut config = Config::default();

    config.files.data = Some(data);

    let order = Order {
        conf: Some(conf),
        ..Order::default()
    };
    let report = import(order, &config.into()).await.unwrap().to_string();

    let pretend = Pretend::start().await;
    let printer = Printer::start_on(pretend.host(), home, None, brisk()).await;

    let listed = ask(&printer, "GET /tiller/notices/list").await;
    let receiver = &listed["receivers"][0];
    let tested = call(
        &printer,
        "POST /tiller/notices/test",
        json!({"id": receiver["id"]}),
    )
    .await;
    let letter = pretend.gets_only("apprise.example", 1).await.remove(0);

    assert!(!format!("{report}{listed}").contains("hunter2"));
    assert_eq!(receiver["name"], "house");
    assert_eq!(receiver["service"], "apprise_json");
    assert_eq!(receiver["has_token"], true);
    assert_eq!(tested["arrived"], true);
    assert_eq!(letter.line, "POST /in HTTP/1.1");
    assert_eq!(
        letter.header("authorization"),
        format!("Basic {}", STANDARD.encode("ada:hunter2"))
    );
    assert_eq!(letter.json()["type"], "info");
}

#[tokio::test]
async fn the_preview_of_the_file_goes_along_where_it_is_asked_for() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;
    let png = STANDARD.decode(IMAGE_64).unwrap();

    printer.put(
        "gcodes/pictured.gcode",
        format!(
            "; generated by PrusaSlicer 2.7.1 on 2024-01-01\n; thumbnail begin 64x64 {}\n\
             ; {IMAGE_64}\n; thumbnail end\n{LONG_PRINT}",
            IMAGE_64.len()
        ),
    );
    ask(
        &printer,
        "GET /server/files/metadata?filename=pictured.gcode",
    )
    .await;
    pretend.answers(
        "matrix.example",
        Answer::says("200 OK", r#"{"content_uri": "mxc://matrix.example/abc"}"#),
    );

    for service in every_service() {
        let mut asked = service;

        asked["picture"] = json!("preview");
        add(&printer, asked).await;
    }

    prints(&printer, "pictured.gcode", JobState::Complete).await;

    let [ntfy, webhook, discord, telegram, matrix, apprise] = pretend
        .each_gets_only([
            ("ntfy.example", 1),
            ("hook.example", 1),
            ("discord.com", 1),
            ("api.telegram.org", 1),
            ("matrix.example", 3),
            ("apprise.example", 1),
        ])
        .await;

    let [ntfy, webhook, discord, telegram] =
        [&ntfy, &webhook, &discord, &telegram].map(|told| &told[0]);

    let carries_it = |letter: &Letter| {
        letter
            .body
            .windows(png.len())
            .any(|window| window == png.as_slice())
    };

    assert!(ntfy.line.starts_with("PUT /"));
    assert_eq!(ntfy.header("x-filename"), "print.png");
    assert_eq!(
        ntfy.header("x-title"),
        format!(
            "=?UTF-8?B?{}?=",
            STANDARD.encode("Finished: pictured.gcode")
        )
    );
    assert_eq!(ntfy.body, png);
    assert_eq!(
        webhook.json()["picture"],
        json!({"type": "image/png", "data": STANDARD.encode(&png)})
    );
    assert_eq!(
        apprise[0].json()["attachments"],
        json!([{
            "filename": "print.png",
            "base64": STANDARD.encode(&png),
            "mimetype": "image/png"
        }])
    );
    assert!(carries_it(discord));
    assert!(discord.text().contains("name=\"payload_json\""));
    assert!(telegram.line.contains("/sendPhoto "));
    assert!(carries_it(telegram));
    assert!(matrix[1].line.starts_with("POST /_matrix/media/v3/upload"));
    assert_eq!(matrix[1].body, png);
    assert_eq!(matrix[2].json()["url"], "mxc://matrix.example/abc");
}

#[tokio::test]
async fn a_camera_gives_the_picture_unless_what_it_gives_is_none() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;
    let camera = pretend.plain.to_string();
    let jpeg = b"\xff\xd8\xff\xe0what the camera sees";

    call(
        &printer,
        "POST /server/webcams/item",
        json!({
            "name": "bed",
            "stream_url": "/stream",
            "snapshot_url": format!("http://viewer:pass@{camera}/snap?now=1")
        }),
    )
    .await;
    add(&printer, json!({"picture": "camera"})).await;
    pretend.answers(&camera, Answer::says("200 OK", *jpeg));
    prints(&printer, "long.gcode", JobState::Complete).await;
    pretend.gets("ntfy.sh", 1).await;
    pretend.answers(
        &camera,
        Answer::says("200 OK", "<html>Please log in</html>"),
    );
    prints(&printer, "bad.gcode", JobState::Error).await;

    let told = pretend.gets_only("ntfy.sh", 2).await;
    let asked = pretend.gets_only(&camera, 2).await;

    assert_eq!(asked[0].line, "GET /snap?now=1 HTTP/1.1");
    assert_eq!(asked[0].header("authorization"), "Basic dmlld2VyOnBhc3M=");
    assert!(told[0].line.starts_with("PUT /"));
    assert_eq!(told[0].header("content-type"), "image/jpeg");
    assert_eq!(told[0].body, jpeg);
    assert_eq!(told[1].line, "POST / HTTP/1.1");
}

#[tokio::test]
async fn a_camera_of_our_own_gives_the_picture_without_being_asked_over_the_network() {
    let pretend = Pretend::start().await;
    let programs = tempfile::tempdir().unwrap();
    let mut config = Config::default();

    install_ffmpeg(programs.path());
    config.cameras.programs = Some(programs.path().to_owned());

    let printer = Printer::start_beside_klipper_configured(pretend.host(), brisk(), config).await;

    printer.put("gcodes/long.gcode", LONG_PRINT);
    call(
        &printer,
        "POST /tiller/cameras/add",
        json!({"source": "test_picture"}),
    )
    .await;
    add(&printer, json!({"picture": "camera"})).await;
    prints(&printer, "long.gcode", JobState::Complete).await;

    let told = pretend.gets_only("ntfy.sh", 1).await;

    assert_eq!(told[0].header("content-type"), "image/jpeg");
    assert!(told[0].body.starts_with(b"\xff\xd8\xff"));
}

#[tokio::test]
async fn a_picture_a_service_refuses_does_not_cost_the_notice() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;

    printer.put(
        "gcodes/pictured.gcode",
        format!(
            "; generated by PrusaSlicer 2.7.1 on 2024-01-01\n; thumbnail begin 64x64 {}\n\
             ; {IMAGE_64}\n; thumbnail end\n{LONG_PRINT}",
            IMAGE_64.len()
        ),
    );
    ask(
        &printer,
        "GET /server/files/metadata?filename=pictured.gcode",
    )
    .await;
    pretend.answers(
        "ntfy.sh",
        Answer::says("413 Payload Too Large", r#"{"error": "too large"}"#),
    );
    add(&printer, json!({"picture": "preview"})).await;
    prints(&printer, "pictured.gcode", JobState::Complete).await;

    let letters = pretend.gets_only("ntfy.sh", 2).await;

    assert!(letters[0].line.starts_with("PUT /"));
    assert_eq!(letters[1].json()["title"], "Finished: pictured.gcode");
}

#[tokio::test]
async fn a_server_at_home_is_spoken_to_without_encryption_and_one_elsewhere_is_not() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;
    let at_home = format!("http://{}", pretend.plain);

    let added = add(&printer, json!({"address": at_home})).await;
    let tested = ask(
        &printer,
        &format!(
            "POST /tiller/notices/test?id={}",
            added["receiver"]["id"].as_str().unwrap()
        ),
    )
    .await;
    let elsewhere = refused(
        &printer,
        "POST /tiller/notices/receiver",
        json!({"address": "http://1.1.1.1"}),
    )
    .await;

    assert_eq!(tested["arrived"], true);
    assert_eq!(tested["outcome"], "127.0.0.1 took the notice");
    assert!(
        added["subscription"]["qr_code_for_android"]
            .as_str()
            .unwrap()
            .ends_with("&secure=false")
    );
    assert!(elsewhere.starts_with("1.1.1.1 is not on the home network"));

    pretend.gets_only(&pretend.plain.to_string(), 1).await;
}

#[tokio::test]
async fn another_server_means_another_topic_and_no_token_goes_there() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;

    let added = add(
        &printer,
        json!({"address": "https://ntfy.example", "token": TOKEN}),
    )
    .await;
    let id = &added["receiver"]["id"];

    let renamed = call(
        &printer,
        "POST /tiller/notices/change",
        json!({"id": id, "name": "phone"}),
    )
    .await;
    let moved = call(
        &printer,
        "POST /tiller/notices/change",
        json!({"id": id, "address": "https://ntfy.sh"}),
    )
    .await;

    call(&printer, "POST /tiller/notices/test", json!({"id": id})).await;

    let letters = pretend.gets_only("ntfy.sh", 1).await;

    assert_eq!(renamed["receiver"]["has_token"], true);
    assert_eq!(renamed.get("subscription"), None);
    assert_eq!(moved["receiver"]["has_token"], false);
    assert_ne!(
        moved["subscription"]["topic"],
        added["subscription"]["topic"]
    );
    assert_eq!(letters[0].header("authorization"), "");
    assert_eq!(letters[0].json()["topic"], moved["subscription"]["topic"]);
}

#[tokio::test]
async fn at_night_only_a_failure_is_told() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;

    let now = Timestamp::now();
    let clock = |moment: Timestamp| {
        let there = moment.to_zoned_datetime(TimeZone::system());

        format!("{:02}:{:02}", there.hour(), there.minute())
    };

    let quiet = json!({
        "enabled": true,
        "from": clock(now.checked_sub(1.hour()).unwrap()),
        "until": clock(now.checked_add(1.hour()).unwrap())
    });

    add(&printer, json!({"quiet": quiet})).await;
    prints(&printer, "long.gcode", JobState::Complete).await;
    prints(&printer, "bad.gcode", JobState::Error).await;

    let told = pretend.gets_only("ntfy.sh", 1).await;

    assert_eq!(titles(&told), ["Failed: bad.gcode"]);
}

#[tokio::test]
async fn the_first_layer_and_a_share_are_told_where_chosen() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;

    printer.put(
        "gcodes/layers.gcode",
        "G28\nSET_PRINT_STATS_INFO TOTAL_LAYER=2 CURRENT_LAYER=1\nG1 X200 F300\n\
         SET_PRINT_STATS_INFO CURRENT_LAYER=2\nG1 X0\nG1 X200\nG1 X0\nG1 X200\nG1 X0\n",
    );
    add(
        &printer,
        json!({"events": ["first_layer", "share"], "shares": [60, 70]}),
    )
    .await;
    printer.starts_to_print("layers.gcode").await;

    let advance_to = |share: f64| {
        let is_reached = printer
            .klipper()
            .advance_until(AN_HOUR, |status| {
                status.raw(VIRTUAL_SDCARD).unwrap()["progress"]
                    .as_f64()
                    .unwrap()
                    >= share
            })
            .unwrap();

        assert!(is_reached);
    };

    advance_to(0.75);

    let told = pretend.gets_only("ntfy.sh", 2).await;

    goes_on(&printer, JobState::Complete).await;
    pretend.gets_only("ntfy.sh", 2).await;

    let mut told = titles(&told);

    told.sort();

    assert_eq!(
        told,
        ["70 % done: layers.gcode", "First layer done: layers.gcode"]
    );
}

#[tokio::test]
async fn a_queue_that_waits_for_somebody_says_so() {
    let pretend = Pretend::start().await;
    let mut config = Config::default();

    config.job_queue.automatic_transition = true;

    let printer = Printer::start_beside_klipper_configured(pretend.host(), brisk(), config).await;

    printer.put("gcodes/bad.gcode", OUT_OF_RANGE);
    printer.put("gcodes/long.gcode", LONG_PRINT);

    add(&printer, json!({"events": ["queue_waits"]})).await;
    printer.starts_to_print("bad.gcode").await;
    call(
        &printer,
        "POST /server/job_queue/job",
        json!({"filenames": ["long.gcode"]}),
    )
    .await;
    goes_on(&printer, JobState::Error).await;

    let told = pretend.gets_only("ntfy.sh", 1).await;

    assert_eq!(titles(&told), ["The job queue waits for you"]);
    assert!(
        told[0].json()["message"]
            .as_str()
            .unwrap()
            .starts_with("It paused: ")
    );

    let _printer = printer.started_anew_on(pretend.host(), brisk()).await;
    let told = pretend.gets_only("ntfy.sh", 2).await;

    assert_eq!(titles(&told)[1], "The job queue waits for you");
    assert_eq!(
        told[1].json()["message"],
        "It paused: tillerd started again."
    );
}

#[tokio::test]
async fn a_macro_tells_whom_it_names() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;
    let says = |name: &str| {
        let arguments = json!({"name": name, "message": "Change to red"});

        printer
            .klipper()
            .call_remote_method("notify", arguments.as_object().unwrap())
            .unwrap();
    };

    add(&printer, json!({"name": "phone", "events": []})).await;
    says("somebody else");
    says("phone");

    let told = pretend.gets_only("ntfy.sh", 1).await;

    assert_eq!(told[0].json()["title"], "Message from the printer");
    assert_eq!(told[0].json()["message"], "Change to red");
}

#[tokio::test]
async fn a_receiver_that_was_removed_or_switched_off_hears_nothing() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;

    let removed = add(&printer, json!({})).await;
    let switched_off = add(&printer, json!({"address": "https://ntfy.example"})).await;

    call(
        &printer,
        "DELETE /tiller/notices/receiver",
        json!({"id": removed["receiver"]["id"]}),
    )
    .await;
    call(
        &printer,
        "POST /tiller/notices/change",
        json!({"id": switched_off["receiver"]["id"], "enabled": false}),
    )
    .await;
    prints(&printer, "long.gcode", JobState::Complete).await;

    let list = ask(&printer, "GET /tiller/notices/list").await;
    let unknown = printer
        .json(
            "POST /tiller/notices/test",
            json!({"id": removed["receiver"]["id"]}),
        )
        .await;

    pretend
        .each_gets_only([("ntfy.sh", 0), ("ntfy.example", 0)])
        .await;

    assert_eq!(list["receivers"].as_array().unwrap().len(), 1);
    assert_eq!(unknown.status, 404);
}

#[tokio::test]
async fn a_restored_store_brings_its_receivers_back() {
    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;

    let kept = add(&printer, json!({})).await;

    call(
        &printer,
        "POST /server/database/backup",
        json!({"filename": "before.db"}),
    )
    .await;
    add(&printer, json!({"address": "https://ntfy.example"})).await;
    call(
        &printer,
        "POST /server/database/restore",
        json!({"filename": "before.db"}),
    )
    .await;

    let list = ask(&printer, "GET /tiller/notices/list").await;

    assert_eq!(list["receivers"], json!([kept["receiver"]]));
}

#[tokio::test]
async fn no_secret_shows_in_an_answer_an_error_or_the_log() {
    let log = RecentLog::default();

    tracing::subscriber::set_global_default(
        registry()
            .with(EnvFilter::new("trace"))
            .with(layer().with_ansi(false).with_writer(log.clone())),
    )
    .unwrap();

    let pretend = Pretend::start().await;
    let printer = beside(&pretend).await;
    let mut told = String::new();
    let mut secrets = vec![
        TOKEN.to_owned(),
        "AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw".to_owned(),
        "w0rdsThatNobodyMayKnowAtAll".to_owned(),
        "aSecretPartOfThePath".to_owned(),
        "andAnotherSecretThere".to_owned(),
    ];

    for (host, secret) in [
        ("ntfy.example", TOKEN),
        ("hook.example", "aSecretPartOfThePath"),
        ("discord.com", "w0rdsThatNobodyMayKnowAtAll"),
        ("api.telegram.org", TELEGRAM_TOKEN),
        ("matrix.example", TOKEN),
        ("apprise.example", "aSecretPartOfThePath"),
    ] {
        let gives_it_away = json!({"error": format!("no {secret} here")});

        pretend.answers(
            host,
            Answer::says("403 Forbidden", gives_it_away.to_string()),
        );
    }

    for service in every_service() {
        let added = add(&printer, service).await;

        if let Some(topic) = added["subscription"]["topic"].as_str() {
            secrets.push(topic.to_owned());
        }

        told += &added["receiver"].to_string();
        told += &call(
            &printer,
            "POST /tiller/notices/test",
            json!({"id": added["receiver"]["id"]}),
        )
        .await
        .to_string();
        told += &call(
            &printer,
            "POST /tiller/notices/change",
            json!({"id": added["receiver"]["id"], "enabled": true}),
        )
        .await
        .to_string();
    }

    prints(&printer, "long.gcode", JobState::Complete).await;

    for host in &HOSTS[1..] {
        pretend.gets(host, 2).await;
    }

    for path in [
        "/tiller/notices/list",
        "/server/notifiers/list",
        "/server/config",
        "/server/database/list",
        "/server/database/item?namespace=notices",
    ] {
        told += &printer.get(path).await.json().to_string();
    }

    told += &refused(
        &printer,
        "POST /tiller/notices/receiver",
        json!({"service": "webhook", "address": format!("ftp://{TOKEN}")}),
    )
    .await;

    printer.stopped().await;

    let logged = String::from_utf8(log.text().unwrap()).unwrap();

    assert!(logged.contains("a notice was not delivered and is dropped"));

    for secret in secrets {
        assert!(!told.contains(&secret), "{secret} in {told}");
        assert!(!logged.contains(&secret), "{secret} in the log");
    }
}
