use serde_json::{Value, json};
use tiller_client::{Credential, FileOrder, FileWork, SessionOptions, UploadStage};
use tiller_protocol::{Request, calls::server::ClientKind};

use super::{about::follow_one, check::follow_the_check, *};
use crate::browser::{Answered, Parcel, Posting};

const THOUSANDS: u32 = 5_000;
const PIXELS: u32 = 40;
const LISTING: &str = "server.files.get_directory";
const CHECK_FILE: &str = "tiller.files.check";
const DELETE_FILE: &str = "server.files.delete_file";

struct Bench {
    link: Link,
    files: StoredValue<Vec<Value>>,
    print: StoredValue<Value>,
    refusal: StoredValue<Option<&'static str>>,
    check: StoredValue<Value>,
    open: RwSignal<FilePath>,
    search: RwSignal<FileSearch>,
    layout: RwSignal<FileLayout>,
    _owner: Owner,
}

impl Bench {
    fn with(files: Vec<Value>) -> Self {
        Self::printing(files, "")
    }

    fn printing(files: Vec<Value>, printed: &str) -> Self {
        let owner = Owner::new();

        owner.set();

        let state = if printed.is_empty() {
            "standby"
        } else {
            "printing"
        };
        let bench = Self {
            link: Link::over(Session::new(SessionOptions::new(
                "test",
                "1",
                ClientKind::Web,
            ))),
            files: StoredValue::new(files),
            print: StoredValue::new(json!({"filename": printed, "state": state})),
            refusal: StoredValue::new(None),
            check: StoredValue::new(json!({"filename": "a.gcode", "standing": "running"})),
            open: RwSignal::default(),
            search: RwSignal::default(),
            layout: RwSignal::new(FileLayout {
                gcodes: FileOrder::BY_NAME,
                ..FileLayout::default()
            }),
            _owner: owner,
        };

        bench
            .link
            .change(|session| session.opened(since_the_epoch()));
        bench.answer_everything();
        bench.link.read_files(&FilePath::default(), Depth::Here);
        bench.answer_everything();
        bench
    }

    fn found(&self) -> Memo<FoundFiles> {
        find(
            self.link,
            self.open.into(),
            self.search.into(),
            self.layout.into(),
        )
    }

    fn rows(&self, window: Signal<Range<usize>>) -> Memo<ShownRows> {
        follow_the_rows(
            self.link,
            self.found(),
            self.open.into(),
            Signal::stored(vec![FileColumn::Size]),
            window,
            PIXELS,
        )
    }

    fn answer_everything(&self) -> Vec<String> {
        let mut asked = Vec::new();

        while let Some(frame) = self.link.change(Session::next_frame) {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let result = match request.method.as_str() {
                "server.info" => json!({
                    "klippy_connected": true,
                    "klippy_state": "ready",
                    "moonraker_version": "v0.9.3",
                    "components": ["file_manager", "job_queue", "tiller"]
                }),
                "printer.info" => json!({"state": "ready", "state_message": ""}),
                "printer.objects.list" => json!({"objects": ["print_stats", "virtual_sdcard"]}),

                "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                    "print_stats": self.print.get_value(),
                    "virtual_sdcard": {"progress": 0.0}
                }}),

                "server.files.roots" => json!([
                    {"name": "gcodes", "path": "/g", "permissions": "rw"}
                ]),

                LISTING => json!({
                    "dirs": [],
                    "files": self.files.get_value(),
                    "disk_usage": {"total": 10, "used": 4, "free": 6},
                    "root_info": {"name": "gcodes", "permissions": "rw"}
                }),

                CHECK_FILE => self.check.get_value(),
                "server.temperature_store" => json!({}),
                "server.gcode_store" => json!({"gcode_store": []}),
                _ => json!("ok"),
            };

            let answer = match self.refusal.get_value() {
                Some(words) if request.method == DELETE_FILE => json!({
                    "jsonrpc": "2.0",
                    "id": request.id,
                    "error": {"code": 403, "message": words}
                }),
                _ => json!({"jsonrpc": "2.0", "id": request.id, "result": result}),
            };

            asked.push(request.method.clone());
            self.hear(&answer);
        }

        asked
    }

    fn hear(&self, message: &Value) {
        self.link.change(|session| {
            session
                .received(since_the_epoch(), &message.to_string())
                .unwrap();
        });
    }
}

fn a_file(name: &str) -> Value {
    json!({
        "filename": name, "modified": 1_706_359_465.0, "size": 2_000, "permissions": "rw"
    })
}

fn path(name: &str) -> FilePath {
    FilePath::default().join(name).unwrap()
}

fn names(rows: Memo<ShownRows>) -> Vec<(usize, String)> {
    rows.get_untracked()
        .into_iter()
        .map(|(index, row)| (index, row.name))
        .collect()
}

fn parcel(name: &str) -> Parcel {
    Parcel {
        name: name.to_owned(),
        size: 100,
        ..Parcel::default()
    }
}

fn stages(desk: UploadDesk) -> Vec<String> {
    desk.uploads()
        .shown(since_the_epoch())
        .into_iter()
        .map(|shown| shown.transfer.words)
        .collect()
}

#[test]
fn of_a_folder_of_thousands_only_the_rows_in_sight_are_drawn() {
    let bench = Bench::with(
        (0..THOUSANDS)
            .map(|number| a_file(&format!("{number}.gcode")))
            .collect(),
    );
    let window = RwSignal::new(0..20);

    let rows = bench.rows(window.into());

    assert_eq!(bench.found().get_untracked().items.len(), 5_000);
    assert_eq!(names(rows).len(), 20);
    assert_eq!(names(rows)[2], (2, "2.gcode".to_owned()));

    window.set(4_990..5_010);

    assert_eq!(names(rows).len(), 10);
    assert_eq!(names(rows)[9], (4_999, "4999.gcode".to_owned()));

    bench.search.update(|search| search.text = "499".to_owned());
    window.set(0..20);

    assert_eq!(names(rows).len(), 15);
}

#[test]
fn a_file_that_comes_or_goes_meanwhile_is_shown_without_reading_the_folder_again() {
    let bench = Bench::with(vec![a_file("a.txt")]);
    let rows = bench.rows(Signal::stored(0..20));

    bench.hear(&json!({
        "jsonrpc": "2.0",
        "method": "notify_filelist_changed",
        "params": [{"action": "create_file", "item": {
            "root": "gcodes", "path": "b.txt", "modified": 5.0, "size": 1, "permissions": "rw"
        }}]
    }));

    assert_eq!(
        names(rows),
        [(0, "a.txt".to_owned()), (1, "b.txt".to_owned())]
    );
    assert!(!bench.answer_everything().contains(&LISTING.to_owned()));
}

#[test]
fn the_file_being_printed_is_not_deleted_and_a_refusal_keeps_its_words() {
    let bench = Bench::printing(vec![a_file("a.gcode"), a_file("b.gcode")], "a.gcode");
    let controls = Controls::new(bench.link);
    let sent = RwSignal::new(None::<Sent>);
    let deletion = |name: &str| {
        bench
            .link
            .read(|session| FileWork::delete(session, [path(name)]))
    };

    controls.press(&deletion("a.gcode"), sent);

    assert_eq!(controls.question(), None);
    assert_eq!(bench.answer_everything(), Vec::<String>::new());

    let about = follow_one(bench.link, Signal::stored(path("a.gcode")), PIXELS);

    assert_eq!(about.get_untracked().unwrap().headline, "Being printed now");

    bench.refusal.set_value(Some("File currently in use"));
    controls.press(&deletion("b.gcode"), sent);

    assert_eq!(controls.question().unwrap().title, "Delete b.gcode?");

    controls.answer_yes();

    assert_eq!(bench.answer_everything(), [DELETE_FILE]);
    assert_eq!(
        sent.get_untracked()
            .unwrap()
            .outcome()
            .unwrap()
            .as_ref()
            .unwrap_err()
            .to_string(),
        "File currently in use"
    );
}

#[test]
fn files_dropped_onto_the_page_go_one_after_another_into_the_open_folder() {
    let bench = Bench::with(vec![a_file("old.gcode")]);
    let desk = UploadDesk::new(bench.link);
    let before = Posting::all().len();

    desk.take(
        &FilePath::default(),
        vec![
            parcel("old.gcode"),
            parcel("one.gcode"),
            parcel("two.gcode"),
        ],
    );
    desk.go_on();

    let posted = Posting::all().split_off(before);

    assert_eq!(posted.len(), 1);
    assert_eq!(posted[0].name, "one.gcode");
    assert_eq!(posted[0].address, "/server/files/upload");
    assert_eq!(
        posted[0].fields,
        [
            ("root".to_owned(), "gcodes".to_owned()),
            ("path".to_owned(), String::new())
        ]
    );
    assert_eq!(
        desk.uploads().question().unwrap().title,
        "Replace old.gcode in G-codes?"
    );

    (posted[0].has_sent)(50);

    assert_eq!(stages(desk)[1], "50 % of 100 B");

    desk.answer(true);
    (posted[0].has_ended)(Answered {
        status: 500,
        body: br#"{"error": {"code": 500, "message": "No space left on device"}}"#.to_vec(),
    });
    desk.go_on();

    let posted = Posting::all().split_off(before);

    assert_eq!(posted[1].name, "old.gcode");
    assert_eq!(stages(desk)[1], "No space left on device");

    let sending = desk.uploads().shown(since_the_epoch())[0].id;

    desk.call_off(sending);
    desk.go_on();

    assert!(!*posted[1].is_wanted.borrow());
    assert_eq!(
        desk.uploads().get(sending).unwrap().stage,
        UploadStage::CalledOff
    );
    assert_eq!(Posting::all().split_off(before)[2].name, "two.gcode");
}

#[test]
fn behind_a_login_every_upload_brings_a_token_of_its_own() {
    let bench = Bench::with(Vec::new());

    bench.link.change(|session| {
        session.sign_in(since_the_epoch(), Credential::ApiKey("key".to_owned()));
    });
    bench.answer_everything();

    let desk = UploadDesk::new(bench.link);
    let before = Posting::all().len();

    desk.take(&FilePath::default(), vec![parcel("a.gcode")]);
    bench.answer_everything();
    desk.go_on();

    assert_eq!(Posting::all().len(), before);
    assert!(
        bench
            .answer_everything()
            .contains(&"access.oneshot_token".to_owned())
    );

    desk.enter_once_let_in();

    assert_eq!(
        Posting::all()[before].address,
        "/server/files/upload?token=ok"
    );
}

#[test]
fn a_file_being_checked_says_so_and_fills_in_once_it_is_done() {
    let bench = Bench::with(vec![a_file("a.gcode")]);
    let shown = follow_the_check(bench.link, path("a.gcode"));

    bench.link.read_check(&path("a.gcode"));

    assert_eq!(bench.answer_everything(), [CHECK_FILE]);

    let while_running = shown.get_untracked().unwrap();

    bench.check.set_value(json!({
        "filename": "a.gcode",
        "standing": "checked",
        "report": {
            "findings": [{
                "check": "reach", "severity": "ends_the_print", "certainty": "certain",
                "title": "X 300 mm is out of reach", "explanation": "The axis ends at 250 mm.",
                "place": {"line": 40, "line_starts_at": 0, "from": 0, "to": 2}, "count": 1
            }],
            "left_out": 0, "lines": 120, "bytes": 4000, "lines_too_long": 0,
            "is_complete": true, "knows_the_printer": true, "looked_at": [],
            "not_followed": [], "summary": "One thing was found."
        }
    }));
    bench.hear(&json!({
        "jsonrpc": "2.0",
        "method": "notify_tiller_file_checked",
        "params": [{"filename": "a.gcode", "standing": "checked"}]
    }));

    assert_eq!(bench.answer_everything(), [CHECK_FILE]);

    let after = shown.get_untracked().unwrap();
    let finding = &after.groups[0].shown(false)[0];

    assert!(while_running.words.contains("being checked right now"));
    assert_eq!(after.words, "One thing was found.");
    assert_eq!(finding.place.as_deref(), Some("Line 40"));
    assert_eq!(finding.explanation, "The axis ends at 250 mm.");
}
