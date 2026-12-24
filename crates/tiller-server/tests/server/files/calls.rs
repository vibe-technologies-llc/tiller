use std::{collections::BTreeSet, fs};

use serde_json::{Value, json};
use tiller_server::Limits;

use crate::files::printer::{Client, LONG_PRINT, Printer};

fn assert_shaped_like(reply: &Value, documented: &Value) {
    match (reply, documented) {
        (Value::Object(reply), Value::Object(documented)) => {
            assert_eq!(
                reply.keys().collect::<BTreeSet<_>>(),
                documented.keys().collect::<BTreeSet<_>>()
            );

            for (key, value) in documented {
                assert_shaped_like(&reply[key], value);
            }
        }

        (Value::Array(reply), Value::Array(documented)) => {
            assert_ne!(*reply, Vec::<Value>::new());

            for item in reply {
                assert_shaped_like(item, &documented[0]);
            }
        }

        (reply, documented) => assert_eq!(
            std::mem::discriminant(reply),
            std::mem::discriminant(documented),
            "{reply} {documented}"
        ),
    }
}

async fn change(
    printer: &Printer,
    client: &mut Client,
    line: &str,
    body: Value,
    documented: Value,
) -> Value {
    let reply = printer.json(line, body).await;

    assert_eq!(reply.status, 200, "{:?}", reply.json());

    let result = reply.json()["result"].take();
    let announced = client.changed().await;

    assert_eq!(result["action"], documented["action"]);

    assert_shaped_like(&result, &documented);

    if result["action"] == "zip_files" {
        assert_eq!(announced["action"], "create_file");
        assert_eq!(announced["item"], result["destination"]);
    } else {
        assert_eq!(announced, result);
    }

    result
}

#[tokio::test]
async fn reading_answers_as_documented_over_both_ways_in() {
    let printer = Printer::start_over(&[
        ("gcodes/test_dir/A-Wing.gcode", "G28"),
        ("gcodes/calicat.gcode", "G28"),
        ("config/printer.cfg", "[mcu]"),
    ])
    .await;
    let mut client = printer.connect().await;

    let entry = json!({"modified": 1.5, "size": 4096, "permissions": "rw"});
    let named = |key: &str| {
        let mut entry = entry.clone();

        entry[key] = json!("test");

        json!([entry])
    };

    for (method, path, params, query, documented) in [
        (
            "server.files.list",
            "/server/files/list",
            json!({"root": "config"}),
            "?root=config",
            named("path"),
        ),
        (
            "server.files.roots",
            "/server/files/roots",
            json!({}),
            "",
            json!([{"name": "config", "path": "/home/pi", "permissions": "rw"}]),
        ),
        (
            "server.files.get_directory",
            "/server/files/directory",
            json!({"path": "gcodes"}),
            "?path=gcodes",
            json!({
                "dirs": named("dirname"),
                "files": named("filename"),
                "disk_usage": {"total": 7, "used": 4, "free": 2},
                "root_info": {"name": "gcodes", "permissions": "rw"}
            }),
        ),
    ] {
        let over_http = printer.get(&format!("{path}{query}")).await.json();
        let over_the_socket = client.ask(method, params).await;

        assert_shaped_like(&over_http["result"], &documented);
        assert_shaped_like(&over_the_socket["result"], &documented);
    }

    let gcodes = client.ask("server.files.list", json!({})).await;
    let roots = client.ask("server.files.roots", json!({})).await;
    let info = client.ask("server.info", json!({})).await;

    assert_eq!(gcodes["result"][0]["path"], "calicat.gcode");
    assert_eq!(gcodes["result"][1]["path"], "test_dir/A-Wing.gcode");
    assert_eq!(
        roots["result"]
            .as_array()
            .unwrap()
            .iter()
            .map(|root| (
                root["name"].as_str().unwrap(),
                root["permissions"].as_str().unwrap()
            ))
            .collect::<Vec<_>>(),
        [
            ("gcodes", "rw"),
            ("config", "rw"),
            ("logs", "r"),
            ("timelapse", "rw"),
            ("timelapse_frames", "r"),
            ("config_examples", "r"),
            ("docs", "r")
        ]
    );
    assert_eq!(
        info["result"]["registered_directories"],
        json!([
            "gcodes",
            "config",
            "logs",
            "timelapse",
            "timelapse_frames",
            "config_examples",
            "docs"
        ])
    );
}

#[tokio::test]
async fn every_change_answers_as_documented_and_is_announced_once() {
    let printer = Printer::start().await;
    let mut client = printer.connect().await;
    let item = json!({
        "path": "x", "root": "gcodes", "modified": 1.5, "size": 4096, "permissions": "rw"
    });

    printer.put("gcodes/my_file.gcode", "G28");

    assert_eq!(client.changed().await["action"], "create_file");

    let created = change(
        &printer,
        &mut client,
        "POST /server/files/directory",
        json!({"path": "gcodes/my_new_dir"}),
        json!({"item": item, "action": "create_dir"}),
    )
    .await;
    let moved = change(
        &printer,
        &mut client,
        "POST /server/files/move",
        json!({"source": "gcodes/my_file.gcode", "dest": "gcodes/my_new_dir/my_file.gcode"}),
        json!({
            "item": item,
            "source_item": {"path": "x", "root": "gcodes"},
            "action": "move_file"
        }),
    )
    .await;
    let copied = change(
        &printer,
        &mut client,
        "POST /server/files/copy",
        json!({"source": "gcodes/my_new_dir/my_file.gcode", "dest": "gcodes/copy.gcode"}),
        json!({"item": item, "action": "create_file"}),
    )
    .await;
    let zipped = change(
        &printer,
        &mut client,
        "POST /server/files/zip",
        json!({"items": ["gcodes/copy.gcode", "gcodes/my_new_dir"], "store_only": false}),
        json!({"destination": item, "action": "zip_files"}),
    )
    .await;
    let deleted = change(
        &printer,
        &mut client,
        "DELETE /server/files/directory?path=gcodes/my_new_dir&force=true",
        json!({}),
        json!({"item": item, "action": "delete_dir"}),
    )
    .await;
    let deleted_file = change(
        &printer,
        &mut client,
        "DELETE /server/files/gcodes/copy.gcode",
        json!({}),
        json!({"item": item, "action": "delete_file"}),
    )
    .await;

    assert_eq!(created["item"]["path"], "my_new_dir");
    assert_eq!(moved["item"]["path"], "my_new_dir/my_file.gcode");
    assert_eq!(
        moved["source_item"],
        json!({"path": "my_file.gcode", "root": "gcodes"})
    );
    assert_eq!(copied["item"]["size"], 3);
    assert_eq!(zipped["destination"]["root"], "config");
    assert_eq!(deleted["item"]["permissions"], "");
    assert_eq!(deleted_file["item"]["size"], 0);
    assert_eq!(printer.names("gcodes"), Vec::<String>::new());

    printer.put("gcodes/socket.gcode", "G28");

    assert_eq!(client.changed().await["action"], "create_file");

    let id = client
        .send(
            "server.files.delete_file",
            json!({"path": "gcodes/socket.gcode"}),
        )
        .await;
    let (first, second) = (client.receive().await, client.receive().await);

    let answer = if first["id"] == id { first } else { second };

    assert_eq!(answer["result"]["action"], "delete_file");
    assert!(!printer.at("gcodes/socket.gcode").exists());
}

#[tokio::test]
async fn refusals_carry_moonrakers_status() {
    let printer = Printer::start_beside_klipper(Limits::default()).await;
    let mut client = printer.connect().await;

    printer.put("gcodes/full/a.gcode", "G28");
    printer.put("gcodes/printing/now.gcode", LONG_PRINT);
    printer.put("logs/klippy.log", "log");
    printer.starts_to_print("printing/now.gcode").await;

    for (method, params, code) in [
        ("list", json!({"root": "none"}), 400),
        ("get_directory", json!({"path": "gcodes/none"}), 400),
        ("post_directory", json!({"path": "gcodes/full"}), 400),
        ("post_directory", json!({"path": "logs/new"}), 405),
        ("post_directory", json!({}), 400),
        ("delete_directory", json!({"path": "gcodes/full"}), 400),
        (
            "delete_directory",
            json!({"path": "gcodes", "force": true}),
            400,
        ),
        (
            "delete_directory",
            json!({"path": "gcodes/printing", "force": true}),
            403,
        ),
        (
            "delete_file",
            json!({"path": "gcodes/printing/now.gcode"}),
            403,
        ),
        ("delete_file", json!({"path": "logs/klippy.log"}), 405),
        ("delete_file", json!({"path": "gcodes/none"}), 400),
        (
            "move",
            json!({"source": "gcodes/none", "dest": "gcodes/b"}),
            400,
        ),
        (
            "move",
            json!({"source": "gcodes/printing", "dest": "gcodes/b"}),
            403,
        ),
        (
            "move",
            json!({"source": "logs/klippy.log", "dest": "gcodes/b"}),
            400,
        ),
        (
            "copy",
            json!({"source": "gcodes/full", "dest": "docs/b"}),
            400,
        ),
        ("zip", json!({"items": []}), 400),
        ("metadata", json!({"filename": "a.gcode"}), -32601),
    ] {
        let answer = client
            .ask(&format!("server.files.{method}"), params.clone())
            .await;

        assert_eq!(answer["error"]["code"], code, "{method} {params} {answer}");
    }

    assert_eq!(printer.names("gcodes"), ["full", "printing"]);
}

#[tokio::test]
async fn long_work_holds_up_no_other_call() {
    let printer = Printer::start_with(Limits {
        long_file_work: 0,
        ..Limits::default()
    })
    .await;
    let mut client = printer.connect().await;

    printer.put("gcodes/a.gcode", "G28");
    client
        .send(
            "server.files.copy",
            json!({"source": "gcodes/a.gcode", "dest": "gcodes/b.gcode"}),
        )
        .await;

    let listed = client.ask("server.files.list", json!({})).await;
    let deleted = client
        .ask(
            "server.files.delete_file",
            json!({"path": "gcodes/a.gcode"}),
        )
        .await;

    assert_eq!(listed["result"].as_array().unwrap().len(), 1);
    assert_eq!(deleted["result"]["action"], "delete_file");
}

#[tokio::test]
async fn what_a_crash_left_is_gone_after_the_start() {
    let home = tempfile::tempdir().unwrap();
    let left = home.path().join("data/gcodes/.tiller-1-1.part");

    fs::create_dir_all(left.parent().unwrap()).unwrap();
    fs::write(&left, "half").unwrap();

    let _printer = Printer::start_in(home, Limits::default()).await;

    tokio::time::timeout(crate::files::printer::PATIENCE, async {
        while left.exists() {
            tokio::task::yield_now().await;
        }
    })
    .await
    .unwrap();
}
