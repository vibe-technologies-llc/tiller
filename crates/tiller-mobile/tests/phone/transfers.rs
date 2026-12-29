use std::{
    fs,
    io::{Cursor, Read, Write},
    net::{SocketAddr, TcpStream},
    path::Path,
    sync::{Arc, mpsc::channel},
};

use axum::{
    Router,
    extract::ws::{Message, WebSocket, WebSocketUpgrade},
    response::IntoResponse,
    routing::get,
};
use serde_json::{Value, json};
use tiller_mobile::{
    PrinterAction, PrinterConnection, PrinterDownloadWay, PrinterFileDeed, PrinterFileWork,
    PrinterHaul, PrinterPack, PrinterTransferId, PrinterTransferTrouble, PrinterTransfers,
    ShownTransferRow,
};
use tokio::{net::TcpListener, runtime::Runtime, sync::oneshot};
use zip::ZipArchive;

use crate::bench::{Bench, Phone, Telling};

const GCODE: &str = "G28\nG1 X10 Y10 F1200\n";

fn with_a_file() -> (Bench, Phone) {
    let bench = Bench::start();

    bench.write_gcode("cube.gcode", GCODE);

    let phone = Phone::connected(&bench);

    phone.printer.open_folder("gcodes".to_owned()).unwrap();
    phone.hears("the files", |printer| {
        printer.files(0, 10).is_some_and(|files| files.total == 1)
    });

    (bench, phone)
}

fn next_of(phone: &Phone, transfers: &Arc<PrinterTransfers>) -> PrinterHaul {
    let mut haul = None;

    phone.until_told(|| {
        haul = haul.take().or_else(|| transfers.go_on());
        haul.is_some()
    });

    haul.unwrap()
}

fn row(transfers: &PrinterTransfers, number: usize) -> ShownTransferRow {
    transfers.shown().rows[number].clone()
}

#[test]
fn an_upload_says_where_it_goes_and_offers_to_print_once_it_is_there() {
    let (bench, phone) = with_a_file();
    let transfers = phone.printer.transfers();

    transfers
        .add("gcodes".to_owned(), "boat.gcode".to_owned(), 20)
        .unwrap();

    let haul = next_of(&phone, &transfers);

    assert!(haul.address.ends_with("/server/files/upload"));
    assert_eq!(haul.name, "boat.gcode");
    assert_eq!(
        haul.fields
            .iter()
            .map(|field| (field.name.as_str(), field.value.as_str()))
            .collect::<Vec<_>>(),
        [("root", "gcodes"), ("path", "")]
    );

    bench.write_gcode("boat.gcode", GCODE);
    transfers.has_moved(haul.id, 10);
    transfers.answered(haul.id, 201, Vec::new(), false);

    phone.until_told(|| {
        transfers
            .shown()
            .rows
            .first()
            .and_then(|row| row.print.as_ref())
            .is_some_and(|button| button.refused.is_none())
    });

    assert_eq!(
        row(&transfers, 0).print.unwrap().action,
        PrinterAction::Start {
            file: "boat.gcode".to_owned()
        }
    );
    assert!(!transfers.shown().is_busy);
}

#[test]
fn a_name_that_is_taken_is_asked_about_and_keeping_it_sends_nothing() {
    let (_bench, phone) = with_a_file();
    let transfers = phone.printer.transfers();

    transfers
        .add("gcodes".to_owned(), "cube.gcode".to_owned(), 20)
        .unwrap();

    phone.until_told(|| {
        let _ = transfers.go_on();
        transfers.question().is_some()
    });

    assert_eq!(transfers.go_on(), None);

    let question = transfers.question().unwrap();

    assert_eq!(question.title, "Replace cube.gcode in G-codes?");

    transfers.answer(false);

    assert_eq!(transfers.question(), None);
    assert_eq!(transfers.go_on(), None);
    assert_eq!(row(&transfers, 0).words, "Called off");
}

#[test]
fn what_the_server_says_to_a_refusal_and_what_a_phone_could_not_do_are_shown() {
    let (_bench, phone) = with_a_file();
    let transfers = phone.printer.transfers();

    transfers.add_to_print("photo.jpg".to_owned(), 3);

    transfers
        .add("gcodes".to_owned(), "../x.gcode".to_owned(), 3)
        .unwrap();
    transfers
        .add("gcodes".to_owned(), "a.gcode".to_owned(), 3)
        .unwrap();

    let haul = next_of(&phone, &transfers);

    let refusal = br#"{"error":{"message":"Disk full"}}"#.to_vec();

    transfers.answered(haul.id, 400, refusal, false);

    assert_eq!(
        row(&transfers, 0).words,
        "photo.jpg is no file Klipper prints"
    );
    assert!(row(&transfers, 1).words.contains("../x.gcode"));
    assert_eq!(row(&transfers, 2).words, "Disk full");

    let download = transfers.download("gcodes/cube.gcode".to_owned()).unwrap();

    assert!(
        download
            .address
            .ends_with("/server/files/gcodes/cube.gcode")
    );
    assert!(matches!(download.id, PrinterTransferId::Download { .. }));

    transfers.gave_up(download.id, PrinterTransferTrouble::Unwritable, true);

    assert_eq!(
        row(&transfers, 3).words,
        "The phone could not write the file there. Part of it is left where it was to go."
    );

    transfers.put_away();

    assert_eq!(transfers.shown().rows, []);
}

#[test]
fn several_are_chosen_and_a_folder_to_move_them_into_is_walked() {
    let (bench, phone) = with_a_file();
    let printer = &phone.printer;

    bench.write_gcode("boat.gcode", GCODE);
    phone.hears("the second file", |printer| {
        printer.files(0, 10).is_some_and(|files| files.total == 2)
    });
    printer
        .press(
            PrinterAction::Files {
                work: PrinterFileWork::NewFolder {
                    folder: "gcodes".to_owned(),
                    name: "parts".to_owned(),
                },
            },
            None,
        )
        .unwrap();
    phone.hears("the new folder", |printer| {
        printer.files(0, 10).is_some_and(|files| files.total == 3)
    });

    let items = vec![
        "gcodes/cube.gcode".to_owned(),
        "gcodes/boat.gcode".to_owned(),
        "gcodes/gone.gcode".to_owned(),
    ];
    let chosen = printer.chosen_files(items.clone());

    assert_eq!(chosen.items, items[..2]);
    assert_eq!(chosen.words, "2 items selected");
    assert!(
        chosen
            .deeds
            .iter()
            .any(|deed| deed.deed == PrinterFileDeed::Move)
    );

    let choice = printer
        .folder_choice("gcodes".to_owned(), chosen.items.clone())
        .unwrap();

    assert_eq!(choice.title, "Into G-codes");
    assert_eq!(choice.folders[0].path, "gcodes/parts");
    assert!(choice.go.refused.is_some());

    let into = printer
        .folder_choice("gcodes/parts".to_owned(), chosen.items)
        .unwrap();

    assert_eq!(into.above.unwrap().path, "gcodes");
}

#[test]
fn every_file_given_gets_a_row_also_one_that_cannot_be_read_or_has_no_name() {
    let (_bench, phone) = with_a_file();
    let transfers = phone.printer.transfers();

    transfers.cannot_be_read("boat.gcode".to_owned());
    transfers.cannot_be_read(String::new());
    transfers
        .add("gcodes".to_owned(), String::new(), 3)
        .unwrap();

    let said: Vec<_> = transfers
        .shown()
        .rows
        .into_iter()
        .map(|row| (row.name, row.words))
        .collect();

    assert_eq!(
        said,
        [
            ("boat.gcode", "The phone could not read the file."),
            ("", "A file that was given could not be read."),
            ("", "A file that was given has no name."),
        ]
        .map(|(name, words)| (name.to_owned(), words.to_owned()))
    );
    assert_eq!(transfers.go_on(), None);
    assert_eq!(transfers.stopping(), None);
}

#[test]
fn leaving_is_asked_about_only_while_something_moves_or_waits_and_names_it() {
    let (_bench, phone) = with_a_file();
    let transfers = phone.printer.transfers();

    assert_eq!(transfers.stopping(), None);

    transfers
        .add("gcodes".to_owned(), "boat.gcode".to_owned(), 20)
        .unwrap();

    assert_eq!(
        transfers.stopping().unwrap().title,
        "Stop moving boat.gcode?"
    );

    let haul = next_of(&phone, &transfers);

    transfers.download("gcodes/cube.gcode".to_owned()).unwrap();

    let question = transfers.stopping().unwrap();

    assert_eq!(question.title, "Stop moving 2 files?");
    assert_eq!(
        question.consequence,
        "boat.gcode and cube.gcode are called off, and are not begun again."
    );

    transfers.answered(haul.id, 201, Vec::new(), false);

    assert_eq!(
        transfers.stopping().unwrap().title,
        "Stop moving cube.gcode?"
    );
}

#[test]
fn an_empty_folder_invites_to_nothing_a_phone_cannot_do() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);

    phone.printer.open_folder("gcodes".to_owned()).unwrap();
    phone.hears("the empty folder", |printer| {
        printer
            .files(0, 10)
            .and_then(|files| files.blank)
            .is_some_and(|blank| blank.title == "No files here yet")
    });

    let blank = phone.printer.files(0, 10).unwrap().blank.unwrap();

    assert_eq!(
        blank.words,
        "Send one from the slicer or choose one to upload."
    );
}

#[test]
fn download_is_offered_for_files_folders_and_selections_and_one_file_stays_plain() {
    let bench = Bench::start();

    bench.write_gcode("cube.gcode", GCODE);
    bench.write_gcode("boat.gcode", GCODE);

    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.open_folder("gcodes".to_owned()).unwrap();
    phone.hears("the files", |printer| {
        printer.files(0, 10).is_some_and(|files| files.total == 2)
    });
    printer
        .press(
            PrinterAction::Files {
                work: PrinterFileWork::NewFolder {
                    folder: "gcodes".to_owned(),
                    name: "parts".to_owned(),
                },
            },
            None,
        )
        .unwrap();
    phone.hears("the new folder", |printer| {
        printer.files(0, 10).is_some_and(|files| files.total == 3)
    });

    let rows = printer.files(0, 10).unwrap().rows;
    let folder = rows.iter().find(|row| row.name == "parts").unwrap();
    let file = rows.iter().find(|row| row.name == "cube.gcode").unwrap();
    let download_of = |deeds: &[tiller_mobile::ShownFileDeed]| {
        deeds
            .iter()
            .find(|deed| deed.deed == PrinterFileDeed::Download)
            .cloned()
    };

    assert!(folder.is_folder);
    assert!(folder.fetch.is_none());
    assert_eq!(download_of(&folder.deeds).unwrap().refused, None);

    assert!(!file.is_folder);
    assert!(file.fetch.is_some());
    assert_eq!(download_of(&file.deeds).unwrap().refused, None);

    let several = printer.chosen_files(vec![
        "gcodes/cube.gcode".to_owned(),
        "gcodes/boat.gcode".to_owned(),
    ]);
    let one_file = printer.chosen_files(vec!["gcodes/cube.gcode".to_owned()]);
    let one_folder = printer.chosen_files(vec!["gcodes/parts".to_owned()]);

    assert_eq!(download_of(&several.deeds).unwrap().refused, None);
    assert_eq!(download_of(&one_file.deeds).unwrap().refused, None);
    assert_eq!(download_of(&one_folder.deeds).unwrap().refused, None);

    assert_eq!(
        printer.download_way(vec!["gcodes/cube.gcode".to_owned()]),
        Some(PrinterDownloadWay::Direct {
            file: "gcodes/cube.gcode".to_owned(),
            name: "cube.gcode".to_owned(),
        })
    );

    let Some(PrinterDownloadWay::Pack {
        items,
        suggested_name,
    }) = printer.download_way(several.items)
    else {
        panic!("expected a packed download for several files");
    };

    assert_eq!(items, ["gcodes/boat.gcode", "gcodes/cube.gcode"]);
    assert!(
        Path::new(&suggested_name)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("zip"))
    );

    let Some(PrinterDownloadWay::Pack { items, .. }) =
        printer.download_way(vec!["gcodes/parts".to_owned()])
    else {
        panic!("expected a packed download for a folder");
    };

    assert_eq!(items, ["gcodes/parts"]);
}

#[test]
fn a_selection_and_a_folder_come_as_one_zip_and_the_address_stays_out_of_debug() {
    let bench = Bench::start();

    bench.write_gcode("cube.gcode", "G28\nG1 X10\n");
    bench.write_gcode("boat.gcode", "G28 Z\n");

    let parts = bench.gcodes_path().join("parts");

    fs::create_dir_all(&parts).unwrap();
    fs::write(parts.join("clip.gcode"), "G1 Y5\n").unwrap();

    let phone = Phone::connected(&bench);
    let printer = &phone.printer;
    let transfers = printer.transfers();

    printer.open_folder("gcodes".to_owned()).unwrap();
    phone.hears("the files and folder", |printer| {
        printer.files(0, 10).is_some_and(|files| files.total == 3)
    });

    let packed = transfers
        .pack(
            vec![
                "gcodes/cube.gcode".to_owned(),
                "gcodes/boat.gcode".to_owned(),
            ],
            "picked.zip".to_owned(),
        )
        .unwrap();
    let PrinterPack::Ready { haul } = &packed else {
        panic!("expected a ready archive haul, got {packed:?}");
    };
    let secret_part = haul.address.rsplit('/').next().unwrap();

    assert!(!haul.needs_a_token);
    assert!(!format!("{haul:?}").contains(&haul.address));
    assert!(!format!("{haul:?}").contains(secret_part));
    assert!(!format!("{packed:?}").contains(secret_part));
    assert_eq!(row(&transfers, 0).fraction, None);
    assert!(row(&transfers, 0).words.ends_with(" downloaded"));
    assert!(row(&transfers, 0).can_be_called_off);

    let (status, bytes) = fetch_http(&haul.address);

    assert_eq!(status, 200);

    let entries = unzip_texts(&bytes);

    assert_eq!(
        entries,
        [
            ("gcodes/boat.gcode".to_owned(), "G28 Z\n".to_owned()),
            ("gcodes/cube.gcode".to_owned(), "G28\nG1 X10\n".to_owned()),
        ]
    );

    transfers.has_moved(haul.id, bytes.len() as u64);
    transfers.answered(haul.id, status, Vec::new(), false);

    assert!(row(&transfers, 0).words.starts_with("Downloaded, "));
    assert!(!row(&transfers, 0).can_be_called_off);

    let folder_pack = transfers
        .pack(vec!["gcodes/parts".to_owned()], "parts.zip".to_owned())
        .unwrap();
    let PrinterPack::Ready { haul: folder_haul } = folder_pack else {
        panic!("expected a ready archive haul for the folder");
    };
    let (status, folder_bytes) = fetch_http(&folder_haul.address);

    assert_eq!(status, 200);
    assert_eq!(
        unzip_texts(&folder_bytes),
        [("gcodes/parts/clip.gcode".to_owned(), "G1 Y5\n".to_owned())]
    );
}

#[test]
fn archive_refusals_are_told_in_archive_words() {
    let (_bench, phone) = with_a_file();
    let transfers = phone.printer.transfers();

    let missing = transfers
        .pack(
            vec!["gcodes/missing.gcode".to_owned()],
            "missing.zip".to_owned(),
        )
        .unwrap();

    assert!(matches!(missing, PrinterPack::Refused { .. }));
    assert!(!row(&transfers, 0).can_be_called_off);
    assert_ne!(row(&transfers, 0).words, "");

    let busy = transfers
        .pack(vec!["gcodes/cube.gcode".to_owned()], "busy.zip".to_owned())
        .unwrap();
    let PrinterPack::Ready { haul: busy_haul } = busy else {
        panic!("expected ready haul");
    };

    transfers.answered(busy_haul.id, 503, Vec::new(), false);

    assert_eq!(
        row(&transfers, 1).words,
        "Too many archives are being made at once. Try again shortly."
    );

    let expired = transfers
        .pack(
            vec!["gcodes/cube.gcode".to_owned()],
            "expired.zip".to_owned(),
        )
        .unwrap();
    let PrinterPack::Ready { haul: expired_haul } = expired else {
        panic!("expected ready haul");
    };

    transfers.answered(expired_haul.id, 404, Vec::new(), false);

    assert_eq!(
        row(&transfers, 2).words,
        "The archive link is no longer valid. Try again."
    );

    let broken = transfers
        .pack(
            vec!["gcodes/cube.gcode".to_owned()],
            "broken.zip".to_owned(),
        )
        .unwrap();
    let PrinterPack::Ready { haul: broken_haul } = broken else {
        panic!("expected ready haul");
    };

    transfers.gave_up(broken_haul.id, PrinterTransferTrouble::Lost, true);

    assert_eq!(
        row(&transfers, 3).words,
        "The archive broke off before it was finished. Part of it is left where it was to go."
    );
}

#[test]
fn a_stock_moonraker_offers_archive_downloads_as_refused_and_refuses_packing() {
    let stock = StockMoonraker::start();
    let (tell, heard) = channel();

    let printer = PrinterConnection::new(
        "Stock".to_owned(),
        stock.address.to_string(),
        None,
        None,
        None,
        None,
        Box::new(Telling::new(tell)),
    )
    .unwrap();
    let stock_phone = Phone { printer, heard };

    stock_phone.printer.connect().unwrap();
    stock_phone.hears("stock ready", |printer| {
        printer.standing().headline == "Ready"
    });
    stock_phone
        .printer
        .open_folder("gcodes".to_owned())
        .unwrap();
    stock_phone.hears("stock files", |printer| {
        printer.files(0, 10).is_some_and(|files| files.total == 3)
    });

    let rows = stock_phone.printer.files(0, 10).unwrap().rows;
    let folder = rows.iter().find(|row| row.name == "parts").unwrap();
    let folder_download = folder
        .deeds
        .iter()
        .find(|deed| deed.deed == PrinterFileDeed::Download)
        .unwrap();
    let chosen = stock_phone.printer.chosen_files(vec![
        "gcodes/cube.gcode".to_owned(),
        "gcodes/boat.gcode".to_owned(),
    ]);
    let chosen_download = chosen
        .deeds
        .iter()
        .find(|deed| deed.deed == PrinterFileDeed::Download)
        .unwrap();

    assert_eq!(
        folder_download.refused.as_deref(),
        Some("This server does not pack files into an archive")
    );
    assert_eq!(
        chosen_download.refused.as_deref(),
        Some("This server does not pack files into an archive")
    );

    let stock_transfers = stock_phone.printer.transfers();
    let refused = stock_transfers
        .pack(
            vec![
                "gcodes/cube.gcode".to_owned(),
                "gcodes/boat.gcode".to_owned(),
            ],
            "stock.zip".to_owned(),
        )
        .unwrap();

    assert!(matches!(refused, PrinterPack::Refused { .. }));
    assert_eq!(
        row(&stock_transfers, 0).words,
        "This tillerd cannot pack files yet. Update it first."
    );
}

fn fetch_http(url: &str) -> (u16, Vec<u8>) {
    let rest = url.strip_prefix("http://").unwrap();
    let (host, path) = rest.split_once('/').unwrap();
    let mut stream = TcpStream::connect(host).unwrap();

    write!(
        stream,
        "GET /{path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();

    let mut raw = Vec::new();

    stream.read_to_end(&mut raw).unwrap();

    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .unwrap();
    let head = std::str::from_utf8(&raw[..split]).unwrap();
    let status = head
        .lines()
        .next()
        .unwrap()
        .split_whitespace()
        .nth(1)
        .unwrap()
        .parse()
        .unwrap();
    let is_chunked = head.lines().any(|line| {
        line.to_ascii_lowercase()
            .contains("transfer-encoding: chunked")
    });
    let body = &raw[split + 4..];

    let body = if is_chunked {
        unchunk(body)
    } else {
        body.to_vec()
    };

    (status, body)
}

fn unchunk(mut data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();

    loop {
        let end = data
            .windows(2)
            .position(|window| window == b"\r\n")
            .unwrap();
        let size =
            usize::from_str_radix(std::str::from_utf8(&data[..end]).unwrap().trim(), 16).unwrap();

        data = &data[end + 2..];

        if size == 0 {
            break;
        }

        out.extend_from_slice(&data[..size]);
        data = &data[size + 2..];
    }

    out
}

fn unzip_texts(bytes: &[u8]) -> Vec<(String, String)> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).unwrap();

    let mut entries = Vec::with_capacity(archive.len());

    for index in 0..archive.len() {
        let mut file = archive.by_index(index).unwrap();
        let mut text = String::new();

        file.read_to_string(&mut text).unwrap();
        entries.push((file.name().unwrap().into_owned(), text));
    }

    entries.sort();
    entries
}

pub struct StockMoonraker {
    pub address: SocketAddr,
    stop: Option<oneshot::Sender<()>>,
    _runtime: Runtime,
}

impl StockMoonraker {
    pub fn start() -> Self {
        let runtime = Runtime::new().unwrap();
        let (address, stop) = runtime.block_on(async {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let address = listener.local_addr().unwrap();
            let (stop, stopped) = oneshot::channel();
            let app = Router::new().route("/websocket", get(stock_ws));

            tokio::spawn(async move {
                let _ = axum::serve(listener, app)
                    .with_graceful_shutdown(async {
                        let _ = stopped.await;
                    })
                    .await;
            });

            (address, stop)
        });

        Self {
            address,
            stop: Some(stop),
            _runtime: runtime,
        }
    }
}

impl Drop for StockMoonraker {
    fn drop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
    }
}

async fn stock_ws(ws: WebSocketUpgrade) -> impl IntoResponse {
    ws.on_upgrade(handle_stock_ws)
}

async fn handle_stock_ws(mut socket: WebSocket) {
    while let Some(Ok(Message::Text(text))) = socket.recv().await {
        let Ok(call) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        let id = call["id"].clone();
        let method = call["method"].as_str().unwrap_or_default();

        let reply = match method {
            "server.connection.identify" => {
                json!({"jsonrpc": "2.0", "id": id, "result": {"connection_id": 1}})
            }

            "server.info" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "klippy_connected": true,
                    "klippy_state": "ready",
                    "components": ["file_manager", "database"],
                    "failed_components": [],
                    "registered_directories": ["gcodes"],
                    "warnings": [],
                    "websocket_count": 1,
                    "moonraker_version": "v0.9.3"
                }
            }),
            "printer.info" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "state": "ready",
                    "state_message": "Printer is ready",
                    "hostname": "stock",
                    "software_version": "v0.12.0"
                }
            }),

            "printer.objects.list" => {
                json!({"jsonrpc": "2.0", "id": id, "result": {"objects": ["print_stats"]}})
            }

            "printer.objects.subscribe" | "printer.objects.query" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {"eventtime": 1.0, "status": {"print_stats": {"state": "standby", "filename": ""}}}
            }),
            "server.files.roots" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": [{"name": "gcodes", "path": "/data/gcodes", "permissions": "rw"}]
            }),
            "server.files.get_directory" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "dirs": [{"dirname": "parts", "modified": 1.0, "size": 0, "permissions": "rw"}],
                    "files": [
                        {"filename": "cube.gcode", "modified": 1.0, "size": 10, "permissions": "rw"},
                        {"filename": "boat.gcode", "modified": 1.0, "size": 10, "permissions": "rw"}
                    ],
                    "disk_usage": {"total": 1000, "used": 100, "free": 900},
                    "root_info": {"name": "gcodes", "permissions": "rw"}
                }
            }),
            "tiller.files.pack" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": -32601, "message": "Method not found"}
            }),

            "server.gcode_store" => {
                json!({"jsonrpc": "2.0", "id": id, "result": {"gcode_store": []}})
            }

            _ => json!({"jsonrpc": "2.0", "id": id, "result": {}}),
        };
        let _ = socket.send(Message::Text(reply.to_string().into())).await;
    }
}
