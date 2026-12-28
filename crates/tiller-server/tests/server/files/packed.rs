use std::{
    collections::BTreeMap,
    fs,
    io::{Cursor, Read as _},
    os::unix::fs::symlink,
    path::Path,
    time::Duration,
};

use serde_json::{Value, json};
use tiller_config::Config;
use tiller_server::Limits;
use tokio::{
    io::{AsyncReadExt as _, AsyncWriteExt as _},
    net::{TcpSocket, TcpStream},
    time::{sleep, timeout},
};
use zip::ZipArchive;

use crate::files::printer::{PATIENCE, Printer, no_computer};

const ROOTS: [&str; 5] = ["gcodes", "config", "logs", "timelapse", "timelapse_frames"];
const PACK: &str = "POST /tiller/files/pack";
const MORE_THAN_SOCKETS_HOLD: usize = 16 * 1024 * 1024;

struct Fetched {
    head: String,
    body: Vec<u8>,
    is_whole: bool,
}

struct Download {
    stream: TcpStream,
    answer: Vec<u8>,
}

impl Fetched {
    fn status(&self) -> u16 {
        self.head.split(' ').nth(1).unwrap().parse().unwrap()
    }

    fn header(&self, name: &str) -> Option<&str> {
        self.head.lines().find_map(|line| {
            let (key, value) = line.split_once(": ")?;

            key.eq_ignore_ascii_case(name).then_some(value)
        })
    }

    fn read(answer: &[u8]) -> Self {
        let end = answer
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .unwrap();
        let head = String::from_utf8(answer[..end].to_vec()).unwrap();
        let rest = &answer[end + 4..];
        let is_chunked = head
            .to_ascii_lowercase()
            .contains("transfer-encoding: chunked");

        let (body, is_whole) = if is_chunked {
            dechunked(rest)
        } else {
            (rest.to_vec(), true)
        };

        Self {
            head,
            body,
            is_whole,
        }
    }
}

fn dechunked(mut rest: &[u8]) -> (Vec<u8>, bool) {
    let mut body = Vec::new();

    while let Some(end) = rest.windows(2).position(|window| window == b"\r\n") {
        let size = std::str::from_utf8(&rest[..end]).unwrap();
        let size = usize::from_str_radix(size, 16).unwrap();

        rest = &rest[end + 2..];

        if size == 0 {
            return (body, true);
        }

        let Some(chunk) = rest.get(..size) else {
            body.extend_from_slice(rest);
            break;
        };

        body.extend_from_slice(chunk);
        rest = rest.get(size + 2..).unwrap_or_default();
    }

    (body, false)
}

impl Download {
    async fn begin(printer: &Printer, path: &str) -> Self {
        let socket = TcpSocket::new_v4().unwrap();

        socket.set_recv_buffer_size(4096).unwrap();

        let mut stream = socket.connect(printer.address).await.unwrap();
        let request =
            format!("GET {path} HTTP/1.1\r\nhost: printer.local:7125\r\nconnection: close\r\n\r\n");
        let mut answer = vec![0; 100_000];

        stream.write_all(request.as_bytes()).await.unwrap();
        timeout(PATIENCE, stream.read_exact(&mut answer))
            .await
            .unwrap()
            .unwrap();

        assert!(answer.starts_with(b"HTTP/1.1 200"));

        Self { stream, answer }
    }

    async fn rest(mut self) -> Fetched {
        let _a_broken_connection_is_an_end_too =
            timeout(PATIENCE, self.stream.read_to_end(&mut self.answer))
                .await
                .unwrap();

        Fetched::read(&self.answer)
    }
}

async fn fetch(printer: &Printer, line: &str, headers: &[(&str, &str)]) -> Fetched {
    let mut request =
        format!("{line} HTTP/1.1\r\nhost: printer.local:7125\r\nconnection: close\r\n");

    for (name, value) in headers {
        request.extend([name, ": ", value, "\r\n"]);
    }

    request.push_str("\r\n");

    let mut stream = printer.stream().await;
    let mut answer = Vec::new();

    stream.write_all(request.as_bytes()).await.unwrap();

    let _a_broken_connection_is_an_end_too = timeout(PATIENCE, stream.read_to_end(&mut answer))
        .await
        .unwrap();

    Fetched::read(&answer)
}

async fn get(printer: &Printer, path: &str) -> Fetched {
    fetch(printer, &format!("GET {path}"), &[]).await
}

async fn packed(printer: &Printer, items: &[&str]) -> String {
    let reply = printer.json(PACK, json!({"items": items})).await;

    assert_eq!(reply.status, 200, "{}", reply.json());

    reply.json()["result"]["path"].as_str().unwrap().to_owned()
}

async fn served_once_a_turn_is_free(printer: &Printer, path: &str) -> Fetched {
    timeout(PATIENCE, async {
        loop {
            let fetched = get(printer, path).await;

            if fetched.status() != 503 {
                return fetched;
            }

            sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap()
}

fn held(bytes: &[u8]) -> BTreeMap<String, Vec<u8>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();
    let mut held = BTreeMap::new();

    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).unwrap();
        let mut contents = Vec::new();

        entry.read_to_end(&mut contents).unwrap();
        held.insert(entry.name().unwrap().to_string(), contents);
    }

    held
}

fn everything_in_the_roots(printer: &Printer) -> Vec<String> {
    let mut waiting = ROOTS.map(|root| printer.at(root)).to_vec();
    let mut found = Vec::new();

    while let Some(folder) = waiting.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };

        for entry in entries {
            let path = entry.unwrap().path();

            if path.is_dir() {
                waiting.push(path.clone());
            }

            found.push(path.display().to_string());
        }
    }

    found.sort();

    found
}

fn noise() -> Vec<u8> {
    (0..u32::try_from(MORE_THAN_SOCKETS_HOLD / 4).unwrap())
        .flat_map(|at| at.wrapping_mul(2_654_435_761).to_le_bytes())
        .collect()
}

async fn with_a_slow_selection(limits: Limits) -> (Printer, String, String) {
    let printer = Printer::start_with(limits).await;

    printer.put("gcodes/big.mp4", noise());
    printer.put("gcodes/small.gcode", "G28");

    let big = packed(&printer, &["gcodes/big.mp4", "gcodes/small.gcode"]).await;
    let small = packed(&printer, &["gcodes/small.gcode"]).await;

    (printer, big, small)
}

#[tokio::test]
async fn a_selection_comes_as_one_archive_and_nothing_is_written() {
    let printer = Printer::start().await;

    printer.put("gcodes/a.gcode", "G28\n".repeat(50_000));
    printer.put("gcodes/folder/b.gcode", "G1 X1");
    printer.put("gcodes/folder/deeper/c.gcode", noise());
    printer.put("config/printer.cfg", "[mcu]");

    let before = everything_in_the_roots(&printer);

    let reply = printer
        .json(
            PACK,
            json!({"items": ["gcodes/a.gcode", "gcodes/folder", "config/printer.cfg"]}),
        )
        .await;
    let result = reply.json()["result"].clone();
    let path = result["path"].as_str().unwrap().to_owned();
    let filename = result["filename"].as_str().unwrap();

    let fetched = fetch(&printer, &format!("GET {path}"), &[("range", "bytes=0-1")]).await;

    let held = held(&fetched.body);

    assert!(path.starts_with("/tiller/files/packed/"));
    assert_eq!(path.len(), "/tiller/files/packed/".len() + 43);
    assert!(
        filename.starts_with("collection-")
            && Path::new(filename).extension() == Some("zip".as_ref())
    );
    assert_eq!((fetched.status(), fetched.is_whole), (200, true));
    assert_eq!(fetched.header("content-type"), Some("application/zip"));
    assert_eq!(fetched.header("cache-control"), Some("no-store"));
    assert_eq!(
        fetched.header("content-disposition"),
        Some(format!("attachment; filename=\"{filename}\"; filename*=UTF-8''{filename}").as_str())
    );
    assert_eq!(fetched.header("content-length"), None);
    assert_eq!(fetched.header("accept-ranges"), None);
    assert_eq!(
        held.keys().collect::<Vec<_>>(),
        [
            "config/printer.cfg",
            "gcodes/a.gcode",
            "gcodes/folder/b.gcode",
            "gcodes/folder/deeper/c.gcode",
        ]
    );
    assert!(
        held.iter()
            .all(|(name, contents)| *contents == fs::read(printer.at(name)).unwrap())
    );
    assert_eq!(everything_in_the_roots(&printer), before);
}

#[tokio::test]
async fn an_address_works_once_and_looking_at_it_does_not_spend_it() {
    let printer = Printer::start().await;

    printer.put("gcodes/a.gcode", "G28");

    let path = packed(&printer, &["gcodes/a.gcode"]).await;

    let foreign = fetch(
        &printer,
        &format!("GET {path}"),
        &[("origin", "http://evil.example")],
    )
    .await;
    let first_look = fetch(&printer, &format!("HEAD {path}"), &[]).await;
    let second_look = fetch(&printer, &format!("HEAD {path}"), &[]).await;
    let first = get(&printer, &path).await;
    let again = get(&printer, &path).await;
    let looked_at_after = fetch(&printer, &format!("HEAD {path}"), &[]).await;
    let unknown = get(
        &printer,
        &format!("/tiller/files/packed/{}", "A".repeat(43)),
    )
    .await;

    assert_eq!(foreign.status(), 403);
    assert_eq!(first_look.status(), 200);
    assert_eq!(first_look.header("content-type"), Some("application/zip"));
    assert_eq!(first_look.header("content-length"), None);
    assert_eq!(first_look.body, b"");
    assert_eq!(second_look.status(), 200);
    assert_eq!(first.status(), 200);
    assert_eq!(held(&first.body)["gcodes/a.gcode"], b"G28");
    assert_eq!((again.status(), looked_at_after.status()), (404, 404));
    assert_eq!((unknown.status(), &again.body), (404, &unknown.body));
}

#[tokio::test]
async fn an_address_is_gone_after_its_time() {
    let limits = Limits {
        packed_address_lasts: Duration::ZERO,
        ..Limits::default()
    };
    let printer = Printer::start_with(limits).await;

    printer.put("gcodes/a.gcode", "G28");

    let path = packed(&printer, &["gcodes/a.gcode"]).await;

    let late = get(&printer, &path).await;
    let unknown = get(&printer, "/tiller/files/packed/never").await;

    assert_eq!(late.status(), 404);
    assert_eq!(late.body, unknown.body);
}

#[tokio::test]
async fn a_protected_printer_gives_the_address_only_to_somebody_let_in() {
    let mut config = Config::default();

    config.access.force_logins = true;

    let printer =
        Printer::start_beside_klipper_configured(no_computer(), Limits::default(), config).await;
    let key = printer.app.access().api_key().reveal().to_owned();
    let json = ("content-type", "application/json");
    let items = json!({"items": ["gcodes/a.gcode"]}).to_string();

    printer.put("gcodes/a.gcode", "G28");

    let account = json!({"username": "ada", "password": "a long enough password"}).to_string();
    let created = printer
        .http(
            "POST /access/user",
            &[json, ("x-api-key", &key)],
            account.as_bytes(),
        )
        .await;
    let token = created.json()["result"]["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let bearer = format!("Bearer {token}");
    let signed_in = [json, ("authorization", bearer.as_str())];
    let ask = async |headers: &[(&str, &str)]| printer.http(PACK, headers, items.as_bytes()).await;
    let path_of = |answer: &Value| answer["result"]["path"].as_str().unwrap().to_owned();

    let stranger = ask(&[json]).await;
    let kept = path_of(&ask(&signed_in).await.json());
    let left = path_of(&ask(&signed_in).await.json());

    let fetched = get(&printer, &kept).await;

    printer
        .http("POST /access/logout", &[("authorization", &bearer)], b"")
        .await;

    let after_leaving = get(&printer, &left).await;
    let then = get(&printer, &left).await;

    assert_eq!(stranger.status, 401);
    assert_eq!(fetched.status(), 200);
    assert_eq!(held(&fetched.body)["gcodes/a.gcode"], b"G28");
    assert_eq!(after_leaving.status(), 401);
    assert_eq!(then.status(), 404);
}

#[tokio::test]
async fn a_selection_is_refused_and_left_out_as_an_archive_on_the_printer_is() {
    let limits = Limits {
        packed_items: 3,
        ..Limits::default()
    };
    let printer = Printer::start_with(limits).await;
    let outside = printer.home.path().join("outside");
    let database = printer.at("database");

    fs::create_dir_all(&outside).unwrap();
    fs::create_dir_all(&database).unwrap();
    fs::write(outside.join("secret"), "secret").unwrap();
    fs::write(database.join("key"), "key").unwrap();
    printer.put("config/printer.cfg", "[mcu]");
    symlink(outside.join("secret"), printer.at("config/client.cfg")).unwrap();
    symlink(&database, printer.at("config/kept")).unwrap();

    for items in [
        json!([]),
        json!(["config/none"]),
        json!(["config/../database/key"]),
        json!(["config/client.cfg"]),
        json!(["config/kept"]),
        json!(["config/kept/key"]),
        json!(["nowhere/a"]),
    ] {
        let ours = printer.json(PACK, json!({"items": items})).await;
        let zips = printer
            .json("POST /server/files/zip", json!({"items": items}))
            .await;

        assert_eq!(
            (ours.status, ours.message()),
            (zips.status, zips.message()),
            "{items}"
        );
        assert!(ours.status >= 400, "{items}");
    }

    let too_many = printer
        .json(
            PACK,
            json!({"items": ["config", "config", "config", "config"]}),
        )
        .await;
    let path = packed(&printer, &["config", "config/printer.cfg"]).await;
    let fetched = get(&printer, &path).await;

    assert_eq!(too_many.status, 400);
    assert_eq!(
        held(&fetched.body).keys().collect::<Vec<_>>(),
        ["config/printer.cfg"]
    );
}

#[tokio::test]
async fn a_client_that_leaves_ends_the_work_and_one_too_many_may_try_again() {
    let limits = Limits {
        packed_at_once: 1,
        packed_stall: Duration::from_hours(1),
        long_file_work: 1,
        ..Limits::default()
    };
    let (printer, big, small) = with_a_slow_selection(limits).await;

    let slow = Download::begin(&printer, &big).await;
    let too_many = get(&printer, &small).await;
    let copied = printer
        .json(
            "POST /server/files/copy",
            json!({"source": "gcodes/small.gcode", "dest": "gcodes/copy.gcode"}),
        )
        .await;

    drop(slow);

    let served = served_once_a_turn_is_free(&printer, &small).await;

    assert_eq!(too_many.status(), 503);
    assert_eq!(copied.status, 200);
    assert_eq!(served.status(), 200);
    assert_eq!(held(&served.body)["gcodes/small.gcode"], b"G28");
}

#[tokio::test]
async fn a_client_that_stops_reading_is_given_up_on() {
    let limits = Limits {
        packed_at_once: 1,
        packed_stall: Duration::from_millis(200),
        ..Limits::default()
    };
    let (printer, big, small) = with_a_slow_selection(limits).await;

    let stalled = Download::begin(&printer, &big).await;
    let served = served_once_a_turn_is_free(&printer, &small).await;
    let broken = stalled.rest().await;

    assert_eq!(served.status(), 200);
    assert!(!broken.is_whole);
    assert!(broken.body.len() < MORE_THAN_SOCKETS_HOLD);
}

#[tokio::test]
async fn a_file_that_fails_in_the_middle_breaks_the_download_off() {
    for harm in [
        (|second: &Path, _big: &Path| fs::remove_file(second).unwrap()) as fn(&Path, &Path),
        |_second: &Path, big: &Path| {
            fs::File::options()
                .write(true)
                .open(big)
                .unwrap()
                .set_len(10)
                .unwrap();
        },
    ] {
        let (printer, big, _) = with_a_slow_selection(Limits::default()).await;

        let download = Download::begin(&printer, &big).await;

        harm(
            &printer.at("gcodes/small.gcode"),
            &printer.at("gcodes/big.mp4"),
        );

        let broken = download.rest().await;

        assert!(
            !broken.is_whole,
            "{} bytes, {}",
            broken.body.len(),
            broken.head
        );
        assert!(ZipArchive::new(Cursor::new(broken.body)).is_err());
    }
}
