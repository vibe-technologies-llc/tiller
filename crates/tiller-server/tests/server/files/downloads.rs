use crate::files::printer::Printer;

#[tokio::test]
async fn a_file_comes_whole_or_in_part() {
    let printer = Printer::start().await;
    let path = "GET /server/files/gcodes/a%20b/c.gcode";

    printer.put("gcodes/a b/c.gcode", "0123456789");

    let whole = printer.http(path, &[], b"").await;
    let head = printer
        .http("HEAD /server/files/gcodes/a%20b/c.gcode", &[], b"")
        .await;
    let part = printer.http(path, &[("range", "bytes=2-4")], b"").await;
    let end = printer.http(path, &[("range", "bytes=-3")], b"").await;
    let beyond = printer.http(path, &[("range", "bytes=10-")], b"").await;

    assert_eq!(
        (whole.status, whole.body.as_slice()),
        (200, b"0123456789".as_slice())
    );
    assert_eq!(whole.header("content-length"), Some("10"));
    assert_eq!(whole.header("accept-ranges"), Some("bytes"));
    assert_eq!((head.status, head.body.len()), (200, 0));
    assert_eq!(head.header("content-length"), Some("10"));
    assert_eq!(
        (part.status, part.body.as_slice()),
        (206, b"234".as_slice())
    );
    assert_eq!(part.header("content-range"), Some("bytes 2-4/10"));
    assert_eq!((end.status, end.body.as_slice()), (206, b"789".as_slice()));
    assert_eq!((beyond.status, beyond.body.len()), (416, 0));
    assert_eq!(beyond.header("content-range"), Some("bytes */10"));
}

#[tokio::test]
async fn a_file_known_already_is_not_sent_again_until_it_changes() {
    let printer = Printer::start().await;
    let path = "GET /server/files/config/printer.cfg";

    printer.put("config/printer.cfg", "[mcu]");

    let first = printer.http(path, &[], b"").await;
    let tag = first.header("etag").unwrap();
    let modified = first.header("last-modified").unwrap();

    let same_tag = printer.http(path, &[("if-none-match", tag)], b"").await;
    let same_time = printer
        .http(path, &[("if-modified-since", modified)], b"")
        .await;
    let resumed = printer
        .http(path, &[("if-range", tag), ("range", "bytes=1-")], b"")
        .await;

    printer.put("config/printer.cfg", "[mcu]\nserial:");

    let changed = printer.http(path, &[("if-none-match", tag)], b"").await;
    let not_resumed = printer
        .http(path, &[("if-range", tag), ("range", "bytes=1-")], b"")
        .await;

    assert_eq!((same_tag.status, same_time.status), (304, 304));
    assert_eq!(same_tag.header("etag"), Some(tag));
    assert_eq!(resumed.status, 206);
    assert_eq!(changed.status, 200);
    assert_eq!(not_resumed.status, 200);
    assert_eq!(not_resumed.body, b"[mcu]\nserial:");
}

#[tokio::test]
async fn nothing_from_a_root_runs_as_our_website() {
    let printer = Printer::start().await;

    for name in ["a.html", "a.svg", "a.js", "a.xhtml", "a.png", "a.gcode"] {
        printer.put(&format!("gcodes/{name}"), "<script>alert(1)</script>");

        let reply = printer.get(&format!("/server/files/gcodes/{name}")).await;

        assert_eq!(reply.status, 200);
        assert_eq!(reply.header("x-content-type-options"), Some("nosniff"));
        assert_eq!(
            reply.header("content-security-policy"),
            Some("default-src 'none'; sandbox")
        );
        assert!(
            reply
                .header("content-disposition")
                .unwrap()
                .starts_with("attachment; ")
        );
    }
}

#[tokio::test]
async fn a_hostile_file_name_adds_no_header() {
    let printer = Printer::start().await;

    printer.put("gcodes/a\r\nset-cookie: x=\"1\"", "G28");

    let reply = printer
        .get("/server/files/gcodes/a%0D%0Aset-cookie%3A%20x%3D%221%22")
        .await;

    assert_eq!(reply.status, 200);
    assert_eq!(reply.header("set-cookie"), None);
}

#[tokio::test]
async fn the_logs_have_their_own_paths() {
    let printer = Printer::start().await;

    printer.put("logs/klippy.log", "Start printer");

    let klippy = printer.get("/server/files/klippy.log").await;
    let moonraker = printer.get("/server/files/moonraker.log").await;

    assert_eq!(
        (klippy.status, klippy.body.as_slice()),
        (200, b"Start printer".as_slice())
    );
    assert_eq!(moonraker.status, 404);
}
