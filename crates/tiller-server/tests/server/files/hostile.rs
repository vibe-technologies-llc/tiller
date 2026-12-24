use std::{
    fs,
    os::unix::fs::{MetadataExt as _, symlink},
};

use serde_json::json;

use crate::files::printer::{Form, Printer};

#[tokio::test]
async fn no_name_reaches_outside_a_root() {
    let printer = Printer::start().await;
    let mut client = printer.connect().await;
    let secret = printer.home.path().join("secret");

    fs::write(&secret, "secret").unwrap();
    symlink(&secret, printer.at("config/leak")).unwrap();
    symlink(printer.home.path(), printer.at("config/home")).unwrap();
    printer.put("config/.git/config", "secret");
    printer.put("gcodes/a.gcode", "G28");

    let long = "a".repeat(5000);
    let store = fs::metadata(printer.at("tiller.redb")).unwrap().ino();

    for name in [
        "../../secret",
        "..",
        "sub/../../../secret",
        "..\\..\\secret",
        "%2e%2e/%2e%2e/secret",
        "%2e%2e%2f%2e%2e%2fsecret",
        "..%5c..%5csecret",
        "a.gcode%00.png",
        "../tiller.redb",
        "leak",
        "home/secret",
        "home/data/tiller.redb",
        ".git/config",
        "/etc/passwd",
        "%ff",
        &long,
    ] {
        let got = printer.get(&format!("/server/files/config/{name}")).await;
        let deleted = printer
            .http(&format!("DELETE /server/files/config/{name}"), &[], b"")
            .await;

        assert!(
            [400, 403, 404].contains(&got.status),
            "{name} {}",
            got.status
        );
        assert!(
            name == "leak" || [400, 403, 404].contains(&deleted.status),
            "{name}"
        );
    }

    symlink(&secret, printer.at("config/leak2")).unwrap();

    for name in [
        "../../secret",
        "a/../../../secret",
        "..\\secret",
        "a\0b",
        "leak2",
        "home/secret",
        ".git/config",
        &long,
    ] {
        let path = format!("config/{name}");

        for (method, params) in [
            ("get_directory", json!({"path": path})),
            ("post_directory", json!({"path": path})),
            ("delete_directory", json!({"path": path, "force": true})),
            ("copy", json!({"source": path, "dest": "gcodes/taken"})),
            ("copy", json!({"source": "gcodes/a.gcode", "dest": path})),
            ("zip", json!({"items": [path], "dest": "gcodes/taken.zip"})),
            ("zip", json!({"items": ["gcodes/a.gcode"], "dest": path})),
        ] {
            let answer = client.ask(&format!("server.files.{method}"), params).await;

            assert!(
                answer["error"]["code"].is_i64(),
                "{method} {name:?} {answer}"
            );
        }

        let upload = printer
            .upload(&Form::default().field("root", "config").file(name, "evil"))
            .await;

        assert!(
            [400, 403].contains(&upload.status),
            "{name:?} {}",
            upload.status
        );
    }

    assert_eq!(fs::read_to_string(&secret).unwrap(), "secret");
    assert_eq!(
        fs::metadata(printer.at("tiller.redb")).unwrap().ino(),
        store
    );
    assert!(
        fs::read(printer.at("tiller.redb"))
            .unwrap()
            .starts_with(b"redb")
    );
    assert_eq!(printer.text("config/.git/config"), "secret");
    assert_eq!(printer.names("gcodes"), ["a.gcode"]);
    assert_eq!(printer.names("config"), [".git", "home", "leak2"]);
}

#[tokio::test]
async fn a_refusal_names_the_link() {
    let printer = Printer::start().await;

    symlink(printer.home.path(), printer.at("config/usb")).unwrap();

    let refused = printer.get("/server/files/config/usb/secret").await;

    assert_eq!(refused.status, 403);
    assert_eq!(
        refused.message(),
        "the link config/usb leads out of the folders served here, and into none that `[files] linked` in tiller.toml lists"
    );
}
