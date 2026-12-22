use serde_json::json;
use tiller_files::Address;
use tiller_server::Limits;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use crate::printer::{Form, PATIENCE, Printer};

const SHA256_OF_G28: &str = "f3bfcb90d1ca0282a1cb6d92840f62cf518698cac0fa47cce82950da1b566b3a";

#[tokio::test]
async fn a_slicer_uploads_as_orcaslicer_does() {
    let printer = Printer::start().await;
    let mut client = printer.connect().await;

    let form = Form::default()
        .field("root", "gcodes")
        .field("path", "calibration/łódka")
        .field("print", "true")
        .file("Lock Body Shim 1mm.gcode", "G28\r\n");
    let reply = printer.upload(&form).await;

    let mut uploaded = reply.json();
    let folders = [client.changed().await, client.changed().await];
    let announced = client.changed().await;

    assert_eq!(reply.status, 201);
    assert_eq!(
        reply.header("location"),
        Some(
            "http://printer.local:7125/server/files/gcodes/calibration/%C5%82%C3%B3dka/\
             Lock%20Body%20Shim%201mm.gcode"
        )
    );
    assert_eq!(uploaded["print_started"], false);
    assert_eq!(uploaded["print_queued"], false);
    assert_eq!(uploaded["action"], "create_file");
    assert_eq!(
        folders.map(|folder| folder["action"].clone()),
        ["create_dir"; 2]
    );
    assert_eq!(announced["item"], uploaded["item"]);
    assert!(uploaded["item"]["modified"].take().as_f64().unwrap() > 1.0);
    assert_eq!(
        uploaded["item"],
        json!({
            "root": "gcodes",
            "path": "calibration/łódka/Lock Body Shim 1mm.gcode",
            "modified": null,
            "size": 5,
            "permissions": "rw"
        })
    );
    assert_eq!(
        printer.text("gcodes/calibration/łódka/Lock Body Shim 1mm.gcode"),
        "G28\r\n"
    );
}

#[tokio::test]
async fn an_editor_uploads_the_file_before_saying_where_as_mainsail_does() {
    let printer = Printer::start().await;

    printer.put("config/macros/a.cfg", "old");

    let form = Form::default()
        .file("a.cfg", "G28")
        .field("root", "config")
        .field("path", "macros")
        .field("checksum", SHA256_OF_G28);
    let empty = Form::default()
        .file("new.cfg", "")
        .field("root", "config")
        .field("path", "");

    let reply = printer.upload(&form).await;

    assert_eq!(reply.status, 201);
    assert_eq!(reply.json().get("print_started"), None);
    assert_eq!(printer.text("config/macros/a.cfg"), "G28");
    assert_eq!(printer.upload(&empty).await.status, 201);
    assert_eq!(printer.text("config/new.cfg"), "");
    assert_eq!(printer.names("gcodes"), Vec::<String>::new());
}

#[tokio::test]
async fn a_refused_upload_leaves_nothing_and_says_why() {
    let printer = Printer::start_with(Limits {
        upload_bytes: 64 * 1024,
        ..Limits::default()
    })
    .await;

    printer.put("gcodes/now.gcode", "printing");
    printer
        .app
        .files()
        .all()
        .hold_while_printing(Address::parse("gcodes/now.gcode").unwrap());

    let file = |name: &str| Form::default().file(name, "G28");

    for (form, status) in [
        (file("a.gcode").field("checksum", &"0".repeat(64)), 422),
        (file("now.gcode"), 403),
        (file("a.gcode").field("root", "logs"), 400),
        (file("a.gcode").field("root", "none"), 400),
        (Form::default().field("root", "docs").file("a", ""), 400),
        (file("missing/a.gcode"), 400),
        (file("  "), 400),
        (file("a.gcode").file("b.gcode", ""), 400),
        (file("a.gcode").field("path", &"a".repeat(9000)), 400),
        (Form::default().field("root", "gcodes"), 400),
        (Form::default().file("a.gcode", vec![0; 100_000]), 413),
    ] {
        let reply = printer.upload(&form).await;

        assert_eq!(reply.status, status, "{}", reply.message());
    }

    let no_form = printer
        .json("POST /server/files/upload", json!({"root": "gcodes"}))
        .await;

    assert_eq!(no_form.status, 400);
    assert_eq!(printer.names("gcodes"), ["now.gcode"]);
    assert_eq!(printer.text("gcodes/now.gcode"), "printing");
}

#[tokio::test]
async fn an_upload_cut_off_halfway_leaves_nothing_behind() {
    let printer = Printer::start().await;
    let mut stream = printer.stream().await;

    printer.put("gcodes/a.gcode", "old");

    let head = format!(
        "POST /server/files/upload HTTP/1.1\r\nhost: a\r\ncontent-type: {}\r\n\
         content-length: 4000000\r\n\r\n",
        Form::KIND
    );

    stream.write_all(head.as_bytes()).await.unwrap();
    stream
        .write_all(Form::file_head("a.gcode").as_bytes())
        .await
        .unwrap();
    stream.write_all(&vec![b'G'; 1_000_000]).await.unwrap();

    let until = async |count: usize| {
        tokio::time::timeout(PATIENCE, async {
            while printer.names("gcodes").len() != count {
                tokio::time::sleep(std::time::Duration::from_millis(1)).await;
            }
        })
        .await
        .unwrap();
    };

    until(2).await;
    drop(stream);
    until(1).await;

    assert_eq!(printer.text("gcodes/a.gcode"), "old");
}

#[tokio::test]
async fn a_page_from_elsewhere_can_neither_upload_nor_delete() {
    let printer = Printer::start().await;
    let foreign = ("origin", "http://evil.example");

    printer.put("gcodes/a.gcode", "mine");

    let form = Form::default().file("b.gcode", "G28").whole();
    let upload = printer
        .http(
            "POST /server/files/upload",
            &[foreign, ("content-type", Form::KIND)],
            &form,
        )
        .await;
    let delete = printer
        .http("DELETE /server/files/gcodes/a.gcode", &[foreign], b"")
        .await;

    assert_eq!((upload.status, delete.status), (403, 403));
    assert_eq!(printer.names("gcodes"), ["a.gcode"]);
}

#[tokio::test]
async fn a_client_that_asks_first_is_told_to_go_on() {
    let printer = Printer::start().await;
    let mut stream = printer.stream().await;
    let form = Form::default().file("a.gcode", "G28").whole();
    let head = format!(
        "POST /server/files/upload HTTP/1.1\r\nhost: a\r\nconnection: close\r\n\
         expect: 100-continue\r\ncontent-type: {}\r\ncontent-length: {}\r\n\r\n",
        Form::KIND,
        form.len()
    );
    let mut go_on = [0; 25];
    let mut answer = String::new();

    stream.write_all(head.as_bytes()).await.unwrap();
    stream.read_exact(&mut go_on).await.unwrap();
    stream.write_all(&form).await.unwrap();
    stream.read_to_string(&mut answer).await.unwrap();

    assert_eq!(&go_on, b"HTTP/1.1 100 Continue\r\n\r\n");
    assert!(answer.starts_with("HTTP/1.1 201"), "{answer}");
}
