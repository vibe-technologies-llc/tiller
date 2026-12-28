mod dropping;
mod pack;
mod uploads;
mod work;

use std::{collections::BTreeMap, sync::Arc, time::Duration};

use serde_json::{Value, json};
use tiller_client::{
    AboutFile, Action, Depth, FileBlank, FileColumn, FileItem, FileLayout, FileOrder, FilePath,
    FileRow, FileSearch, Jump, Offer, Phase, Question, Reach, Selection, Session, SessionOptions,
    Topic,
};
use tiller_protocol::{Request, calls::server::ClientKind};

const NOW: Duration = Duration::from_hours(499_475);
const AN_HOUR_AGO: f64 = 1_798_106_400.0;
const PIXELS: u32 = 64;

struct Bench {
    session: Session,
    components: Vec<&'static str>,
    tree: BTreeMap<String, Value>,
    print: Value,
    refusals: BTreeMap<&'static str, &'static str>,
    asked: Vec<(String, Value)>,
}

impl Bench {
    fn new(files: &[(&str, Value)]) -> Self {
        Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            components: vec!["file_manager", "job_queue", "history"],
            tree: files
                .iter()
                .map(|(path, file)| ((*path).to_owned(), file.clone()))
                .collect(),
            print: json!({"state": "standby", "filename": ""}),
            refusals: BTreeMap::new(),
            asked: Vec::new(),
        }
    }

    fn live(files: &[(&str, Value)]) -> Self {
        let mut bench = Self::new(files);

        bench.connect();
        bench
    }

    fn usual() -> Self {
        Self::live(&[
            ("gcodes/benchy.gcode", a_gcode(3000.0, 12.0)),
            ("gcodes/part 10.gcode", a_gcode(9000.0, 80.0)),
            ("gcodes/part 2.gcode", a_gcode(600.0, 2.0)),
            ("gcodes/.hidden.gcode", a_gcode(1.0, 1.0)),
            ("gcodes/parts/clip.gcode", a_gcode(60.0, 0.5)),
            ("gcodes/parts/deep/part 7.gcode", a_gcode(120.0, 1.5)),
            ("gcodes/notes.txt", a_text(20)),
            ("config/printer.cfg", a_text(4321)),
            ("logs/klippy.log", a_text(9)),
        ])
    }

    fn connect(&mut self) {
        self.session.opened(NOW);
        self.converse();

        assert_eq!(self.session.phase(), Phase::Live);
    }

    fn open(&mut self, folder: &str) {
        self.session.read_files(&path(folder), Depth::Here);
        self.converse();
    }

    fn open_below(&mut self, folder: &str) {
        self.session.read_files(&path(folder), Depth::Below);
        self.converse();
    }

    fn converse(&mut self) {
        while self.answer_one() {}
    }

    fn answer_one(&mut self) -> bool {
        let Some(frame) = self.session.next_frame() else {
            return false;
        };

        let request: Request = serde_json::from_str(&frame).unwrap();
        let params = serde_json::to_value(&request).unwrap()["params"].clone();

        let mut answer = match self.refusals.get(request.method.as_str()) {
            Some(words) => json!({"error": {"code": 403, "message": words}}),
            None => match self.result(&request.method, &params) {
                Some(result) => json!({"result": result}),
                None => json!({"error": {"code": 404, "message": "It does not exist"}}),
            },
        };

        answer["jsonrpc"] = json!("2.0");
        answer["id"] = serde_json::to_value(&request.id).unwrap();

        self.asked.push((request.method, params));
        self.session.received(NOW, &answer.to_string()).unwrap();
        true
    }

    fn result(&mut self, method: &str, asked: &Value) -> Option<Value> {
        Some(match method {
            "server.info" => json!({
                "klippy_connected": true,
                "klippy_state": "ready",
                "moonraker_version": "v0.9.3",
                "components": self.components
            }),
            "printer.info" => json!({"state": "ready", "state_message": ""}),
            "printer.objects.list" => json!({"objects": ["print_stats", "virtual_sdcard"]}),

            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                "print_stats": self.print,
                "virtual_sdcard": {"is_active": false, "progress": 0.0}
            }}),

            "server.files.roots" => json!([
                {"name": "logs", "path": "/l", "permissions": "r"},
                {"name": "docs", "path": "/d", "permissions": "r"},
                {"name": "config", "path": "/c", "permissions": "rw"},
                {"name": "gcodes", "path": "/g", "permissions": "rw"}
            ]),

            "server.files.get_directory" => self.listing(asked["path"].as_str().unwrap())?,

            "server.files.metadata" => {
                let name = asked["filename"].as_str().unwrap();
                let mut file = self.tree.get(&format!("gcodes/{name}"))?.clone();

                file["filename"] = json!(name);
                file
            }

            "server.history.list" => json!({"count": 1, "jobs": [{
                "job_id": "000001",
                "filename": "benchy.gcode",
                "exists": true,
                "status": "cancelled",
                "start_time": AN_HOUR_AGO,
                "end_time": AN_HOUR_AGO + 60.0,
                "print_duration": 50.0,
                "total_duration": 60.0,
                "filament_used": 1.0,
                "metadata": {},
                "auxiliary_data": []
            }]}),

            "server.temperature_store" => json!({}),
            "server.gcode_store" => json!({"gcode_store": []}),
            _ => json!("ok"),
        })
    }

    fn listing(&self, folder: &str) -> Option<Value> {
        let mut folders = BTreeMap::new();
        let mut files = Vec::new();

        for (path, file) in &self.tree {
            let Some(rest) = path
                .strip_prefix(folder)
                .and_then(|rest| rest.strip_prefix('/'))
            else {
                continue;
            };

            if let Some((name, _)) = rest.split_once('/') {
                folders.insert(
                    name.to_owned(),
                    json!({
                        "modified": 5.0, "size": 4096, "permissions": "rw", "dirname": name
                    }),
                );
            } else if !rest.is_empty() {
                let mut file = file.clone();

                file["filename"] = json!(rest);
                files.push(file);
            }
        }

        let is_a_root = !folder.contains('/');

        (is_a_root || !files.is_empty() || !folders.is_empty()).then(|| {
            json!({
                "dirs": folders.into_values().collect::<Vec<_>>(),
                "files": files,
                "disk_usage": {"total": 10, "used": 4, "free": 6_000_000_000_u64},
                "root_info": {"name": "gcodes", "permissions": "rw"}
            })
        })
    }

    fn hear(&mut self, action: &str, item: &str, source: Option<&str>) {
        let of = |path: &str| {
            let (root, rest) = path.split_once('/').unwrap();
            let file = self.tree.get(path);
            let told = |field: &str| file.map_or(json!(0), |file| file[field].clone());

            json!({
                "root": root,
                "path": rest,
                "modified": told("modified"),
                "size": told("size"),
                "permissions": "rw"
            })
        };
        let mut change = json!({"action": action, "item": of(item)});

        if let Some(source) = source {
            change["source_item"] = of(source);
        }

        self.notify("notify_filelist_changed", &change);
    }

    fn notify(&mut self, method: &str, news: &Value) {
        let frame = json!({"jsonrpc": "2.0", "method": method, "params": [news]});

        self.session.received(NOW, &frame.to_string()).unwrap();
        self.converse();
    }

    fn prints(&mut self, file: &str) {
        self.status(&json!({"print_stats": {"state": "printing", "filename": file}}));
    }

    fn status(&mut self, status: &Value) {
        let frame = json!({
            "jsonrpc": "2.0",
            "method": "notify_status_update",
            "params": [status, 2.0]
        });

        self.session.received(NOW, &frame.to_string()).unwrap();
        self.converse();
    }

    fn times_asked(&self, method: &str) -> usize {
        self.asked
            .iter()
            .filter(|(asked, _)| asked == method)
            .count()
    }

    fn asked_of(&self, method: &str) -> Vec<Value> {
        self.asked
            .iter()
            .filter(|(asked, _)| asked == method)
            .map(|(_, params)| params.clone())
            .collect()
    }

    fn found(&self, folder: &str, text: &str, layout: &FileLayout) -> Vec<Arc<FileItem>> {
        let search = FileSearch {
            text: text.to_owned(),
        };

        search
            .find(self.session.files(), &path(folder), layout)
            .items
            .to_vec()
    }

    fn names(&self, folder: &str) -> Vec<String> {
        named(&self.found(folder, "", &by_name()))
    }

    fn words(&self, folder: &str, text: &str) -> String {
        let search = FileSearch {
            text: text.to_owned(),
        };

        search
            .find(self.session.files(), &path(folder), &by_name())
            .words
    }

    fn blank(&self, folder: &str) -> FileBlank {
        FileBlank::of(&self.session, &path(folder), &FileSearch::default(), 0).unwrap()
    }

    fn row(&self, file: &str, open: &str) -> FileRow {
        let item = self.session.files().item(&path(file)).unwrap();

        FileRow::of(
            &self.session,
            item,
            &path(open),
            &FileColumn::ALL,
            PIXELS,
            NOW,
            in_utc,
        )
    }

    fn question(&self, action: &Action) -> Question {
        match self.session.offer(action) {
            Offer::Ask(question) => question,
            offer => panic!("{action:?} is {offer:?}"),
        }
    }

    fn reason(&self, action: &Action) -> String {
        match self.session.offer(action) {
            Offer::Refused(reason) => reason.to_string(),
            offer => panic!("{action:?} is {offer:?}"),
        }
    }
}

fn in_utc(_moment: Duration) -> i32 {
    0
}

fn path(text: &str) -> FilePath {
    FilePath::parse(text).unwrap()
}

fn a_gcode(seconds: f64, grams: f64) -> Value {
    json!({
        "size": 1000,
        "modified": AN_HOUR_AGO + seconds / 10.0,
        "permissions": "rw",
        "estimated_time": seconds,
        "filament_weight_total": grams,
        "filament_total": grams * 300.0,
        "layer_height": 0.2,
        "slicer": "OrcaSlicer",
        "slicer_version": "2.1",
        "filament_type": "PLA",
        "thumbnails": [{
            "width": 300, "height": 300, "size": 900, "relative_path": ".thumbs/a-300x300.png"
        }],
        "print_start_time": null,
        "job_id": null
    })
}

fn a_text(size: u64) -> Value {
    json!({"size": size, "modified": AN_HOUR_AGO, "permissions": "rw"})
}

fn named(items: &[Arc<FileItem>]) -> Vec<String> {
    items.iter().map(|item| item.name().to_owned()).collect()
}

fn by_name() -> FileLayout {
    FileLayout {
        gcodes: FileOrder::BY_NAME,
        ..FileLayout::default()
    }
}

#[test]
fn nothing_is_read_before_the_page_is_wanted() {
    let mut bench = Bench::usual();

    assert_eq!(bench.times_asked("server.files.roots"), 0);
    assert_eq!(bench.times_asked("server.files.get_directory"), 0);

    bench.hear("create_file", "gcodes/benchy.gcode", None);

    assert_eq!(bench.times_asked("server.files.metadata"), 0);

    bench.open("gcodes");

    assert_eq!(
        bench.asked_of("server.files.get_directory"),
        [json!({"path": "gcodes", "extended": true})]
    );
    assert_eq!(
        bench.session.files().roots().collect::<Vec<_>>(),
        ["gcodes", "config", "logs", "docs"]
    );
}

#[test]
fn folders_come_first_and_names_are_ordered_as_a_person_reads_them() {
    let mut bench = Bench::usual();

    bench.open("gcodes");

    assert_eq!(
        bench.names("gcodes"),
        [
            "parts",
            "benchy.gcode",
            "notes.txt",
            "part 2.gcode",
            "part 10.gcode"
        ]
    );
    assert_eq!(bench.words("gcodes", ""), "1 folder and 4 files");

    let with_hidden = FileLayout {
        shows_hidden: true,
        ..by_name()
    };

    assert!(named(&bench.found("gcodes", "", &with_hidden)).contains(&".hidden.gcode".to_owned()));
}

#[test]
fn what_a_file_does_not_tell_comes_last_whichever_way_it_is_sorted() {
    let mut bench = Bench::usual();
    let gcodes = path("gcodes");
    let mut layout = by_name();

    bench.open("gcodes");
    layout.sort_by(&gcodes, Some(FileColumn::Weight));

    assert_eq!(
        named(&bench.found("gcodes", "", &layout)),
        [
            "parts",
            "part 10.gcode",
            "benchy.gcode",
            "part 2.gcode",
            "notes.txt"
        ]
    );

    layout.sort_by(&gcodes, Some(FileColumn::Weight));

    assert_eq!(
        named(&bench.found("gcodes", "", &layout)),
        [
            "parts",
            "part 2.gcode",
            "benchy.gcode",
            "part 10.gcode",
            "notes.txt"
        ]
    );
}

#[test]
fn a_search_looks_through_every_folder_below_and_says_when_it_is_done() {
    let mut bench = Bench::usual();

    bench.open("gcodes");

    assert_eq!(
        bench.words("gcodes", "part gcode"),
        "2 files so far, still looking"
    );

    bench.open_below("gcodes");

    assert_eq!(
        named(&bench.found("gcodes", "PART gcode", &by_name())),
        ["part 2.gcode", "part 7.gcode", "part 10.gcode"]
    );
    assert_eq!(bench.words("gcodes", "part gcode"), "3 files found");
    assert_eq!(
        bench.row("gcodes/parts/deep/part 7.gcode", "gcodes").folder,
        "parts/deep"
    );
    assert_eq!(
        bench.asked_of("server.files.get_directory"),
        [
            json!({"path": "gcodes", "extended": true}),
            json!({"path": "gcodes/parts", "extended": true}),
            json!({"path": "gcodes/parts/deep", "extended": true}),
        ]
    );
}

#[test]
fn a_change_told_is_followed_without_reading_the_folder_anew() {
    let mut bench = Bench::usual();

    bench.open("gcodes");
    bench.session.take_changes();
    bench
        .tree
        .insert("gcodes/new.gcode".to_owned(), a_gcode(77.0, 3.0));
    bench.hear("create_file", "gcodes/new.gcode", None);

    let new = bench
        .session
        .files()
        .item(&path("gcodes/new.gcode"))
        .cloned()
        .unwrap();

    assert_eq!(new.estimated(), Some(Duration::from_secs(77)));
    assert!(bench.session.take_changes().is_about(Topic::Files));

    bench.hear("delete_file", "gcodes/part 2.gcode", None);
    bench.hear(
        "move_file",
        "gcodes/parts/new.gcode",
        Some("gcodes/new.gcode"),
    );
    bench.hear("create_dir", "gcodes/empty", None);
    bench.hear("move_dir", "gcodes/clips", Some("gcodes/parts"));

    assert_eq!(
        bench.names("gcodes"),
        [
            "clips",
            "empty",
            "benchy.gcode",
            "notes.txt",
            "part 10.gcode"
        ]
    );
    assert_eq!(bench.times_asked("server.files.get_directory"), 1);
    assert_eq!(bench.times_asked("server.files.metadata"), 1);
}

#[test]
fn many_new_files_at_once_are_read_with_their_folder_and_not_one_by_one() {
    let mut bench = Bench::usual();

    bench.open("gcodes");

    for number in 0..200 {
        let name = format!("gcodes/many {number}.gcode");

        bench.tree.insert(name.clone(), a_gcode(5.0, 1.0));

        let frame = json!({
            "jsonrpc": "2.0",
            "method": "notify_filelist_changed",
            "params": [{"action": "create_file", "item": {
                "root": "gcodes",
                "path": name.strip_prefix("gcodes/"),
                "modified": 9.0,
                "size": 3,
                "permissions": "rw"
            }}]
        });

        bench.session.received(NOW, &frame.to_string()).unwrap();
    }

    bench.converse();

    assert!(bench.times_asked("server.files.metadata") <= 13);
    assert!(bench.times_asked("server.files.get_directory") <= 4);

    let all_are_told = bench
        .found("gcodes", "many", &by_name())
        .iter()
        .all(|item| item.estimated() == Some(Duration::from_secs(5)));

    assert!(all_are_told);
}

#[test]
fn a_folder_that_changes_while_it_is_read_is_read_again() {
    let mut bench = Bench::usual();

    bench.session.read_files(&path("gcodes"), Depth::Here);

    assert!(bench.answer_one());

    let old_listing = bench.session.next_frame().unwrap();
    let id = serde_json::from_str::<Value>(&old_listing).unwrap()["id"].clone();
    let answer = json!({"jsonrpc": "2.0", "id": id, "result": bench.listing("gcodes")});

    bench.tree.remove("gcodes/benchy.gcode");
    bench.hear("delete_file", "gcodes/benchy.gcode", None);
    bench.session.received(NOW, &answer.to_string()).unwrap();
    bench.converse();

    assert!(!bench.names("gcodes").contains(&"benchy.gcode".to_owned()));
}

#[test]
fn after_a_reconnect_the_open_folder_is_read_anew_and_shown_until_then() {
    let mut bench = Bench::usual();

    bench.open("gcodes/parts");
    bench.open("gcodes");
    bench.session.closed();

    assert_eq!(bench.names("gcodes").len(), 5);

    bench.tree.remove("gcodes/notes.txt");
    bench.asked.clear();
    bench.connect();

    assert_eq!(bench.names("gcodes").len(), 4);
    assert_eq!(
        bench.asked_of("server.files.get_directory"),
        [json!({"path": "gcodes", "extended": true})]
    );
}

#[test]
fn a_row_tells_what_is_known_and_how_the_last_print_ended() {
    let mut bench = Bench::usual();

    let benchy = bench.tree.get_mut("gcodes/benchy.gcode").unwrap();

    benchy["job_id"] = json!("000001");
    benchy["print_start_time"] = json!(AN_HOUR_AGO);
    bench.session.read_prints(Reach::newest(100));
    bench.open("gcodes");

    let row = bench.row("gcodes/benchy.gcode", "gcodes");
    let texts: Vec<_> = row.cells.iter().map(|cell| cell.text.as_str()).collect();

    assert_eq!(
        texts,
        [
            "Today 10:05",
            "1.0 kB",
            "50 min 00 s",
            "12.0 g",
            "3.60 m",
            "0.20 mm",
            "Today 10:00"
        ]
    );
    assert_eq!(row.cells[6].outcome.unwrap().0, "Cancelled");
    assert_eq!(
        row.picture.as_deref(),
        Some("/server/files/gcodes/.thumbs/a-300x300.png?modified=1798106700")
    );
    assert!(
        row.in_words
            .starts_with("benchy.gcode. modified Today 10:05")
    );

    let folder = bench.row("gcodes/parts", "gcodes");

    assert_eq!(folder.in_short, "Thu 1 Jan 1970 00:00");
    assert!(folder.in_words.starts_with("Folder parts."));
}

#[test]
fn a_file_tells_what_the_slicer_said_and_what_can_be_done_with_it() {
    let mut bench = Bench::usual();

    bench.open("gcodes/parts");

    let item = bench
        .session
        .files()
        .item(&path("gcodes/parts/clip.gcode"))
        .unwrap();
    let about = AboutFile::of(&bench.session, item, 400, NOW, in_utc);
    let titles: Vec<_> = about.sections.iter().map(|section| section.title).collect();

    assert_eq!(about.headline, "Not printed yet");
    assert_eq!(about.folder, "parts");
    assert_eq!(titles, ["Print", "Settings", "File"]);
    assert_eq!(
        about.printing,
        Some(Action::Start {
            file: "parts/clip.gcode".to_owned()
        })
    );

    bench.open("config");

    let item = bench
        .session
        .files()
        .item(&path("config/printer.cfg"))
        .unwrap();
    let about = AboutFile::of(&bench.session, item, 400, NOW, in_utc);

    assert_eq!(about.printing, None);
    assert_eq!(about.headline, "");
}

#[test]
fn an_empty_place_says_why_it_is_empty() {
    let mut bench = Bench::live(&[]);

    assert_eq!(bench.blank("gcodes").title, "Reading the folder");

    bench.open("gcodes");

    let empty = bench.blank("gcodes");

    assert_eq!(empty.title, "No files here yet");
    assert!(empty.can_upload);

    bench.open("logs");

    assert!(!bench.blank("logs").can_upload);

    bench.open("gcodes/nowhere");

    let nowhere = bench.blank("gcodes/nowhere");

    assert_eq!(nowhere.title, "This folder could not be read");
    assert_eq!(nowhere.words, "It does not exist");
    assert!(nowhere.can_try_again);

    bench.open("timelapse");

    assert_eq!(bench.blank("timelapse").title, "This folder is not there");

    bench.session.closed();

    assert_eq!(bench.blank("gcodes/nowhere").title, "No files to show");
}

#[test]
fn the_keyboard_walks_and_marks_a_range_of_files() {
    let mut bench = Bench::usual();

    bench.open("gcodes");

    let items = bench.found("gcodes", "", &by_name());
    let mut selection = Selection::default();
    let chosen = |selection: &Selection| {
        selection
            .targets()
            .iter()
            .map(|path| path.name().to_owned())
            .collect::<Vec<_>>()
    };

    assert_eq!(selection.go(&items, Jump::Down, false), Some(0));
    assert_eq!(selection.go(&items, Jump::Down, false), Some(1));
    assert_eq!(chosen(&selection), ["benchy.gcode"]);
    assert!(selection.is_empty());

    selection.go(&items, Jump::Down, true);
    selection.go(&items, Jump::Down, true);

    assert_eq!(
        chosen(&selection),
        ["benchy.gcode", "notes.txt", "part 2.gcode"]
    );

    selection.go(&items, Jump::Up, true);

    assert_eq!(selection.count(), 2);

    selection.choose_all(&items);

    assert!(selection.has_all(&items));

    bench.hear("delete_file", "gcodes/notes.txt", None);
    selection.keep(&bench.found("gcodes", "", &by_name()));

    assert_eq!(selection.words(), "4 items selected");
    assert_eq!(selection.lead(), None);
}
