use std::{collections::BTreeMap, time::Duration};

use serde_json::{Value, json};
use tiller_client::{
    Destination, Icon, Page, Phase, PrinterElsewhere, Session, SessionOptions, Switcher,
    SwitcherAround, SwitcherRow,
};
use tiller_protocol::{Request, calls::server::ClientKind};

const NOW: Duration = Duration::from_hours(499_475);

struct Bench {
    session: Session,
    files: Vec<(String, f64)>,
    cameras: Vec<&'static str>,
    printers: Vec<PrinterElsewhere>,
    asked: Vec<String>,
}

impl Bench {
    fn new() -> Self {
        Self {
            session: Session::new(SessionOptions::new("test", "1", ClientKind::Other)),
            files: Vec::new(),
            cameras: Vec::new(),
            printers: Vec::new(),
            asked: Vec::new(),
        }
    }

    fn with_files(files: &[(&str, f64)]) -> Self {
        let mut bench = Self::new();

        bench.files = files
            .iter()
            .map(|(path, modified)| ((*path).to_owned(), *modified))
            .collect();
        bench.connect();
        bench
    }

    fn connect(&mut self) {
        self.session.opened(NOW);
        self.converse();

        assert_eq!(self.session.phase(), Phase::Live);
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let params = serde_json::to_value(&request).unwrap()["params"].clone();

            let mut answer =
                json!({"jsonrpc": "2.0", "result": self.result(&request.method, &params)});

            answer["id"] = serde_json::to_value(&request.id).unwrap();

            self.asked.push(request.method);
            self.session.received(NOW, &answer.to_string()).unwrap();
        }
    }

    fn result(&self, method: &str, params: &Value) -> Value {
        match method {
            "server.info" => json!({
                "klippy_connected": true, "klippy_state": "ready", "moonraker_version": "v0.9.3",
                "components": ["file_manager", "webcam", "tiller"]
            }),
            "printer.info" => json!({"state": "ready", "state_message": ""}),
            "printer.objects.list" => json!({"objects": ["print_stats"]}),
            "printer.objects.subscribe" => json!({"eventtime": 1.0, "status": {
                "print_stats": {"state": "standby", "filename": ""}
            }}),

            "server.files.roots" => {
                json!([{"name": "gcodes", "path": "/g", "permissions": "rw"}])
            }

            "server.files.get_directory" => self.listing(params["path"].as_str().unwrap()),
            "server.webcams.list" => json!({"webcams": []}),
            "tiller.cameras.list" => json!({
                "cameras": self.cameras.iter().map(|name| json!({
                    "uid": format!("uid of {name}"), "is_saved": true,
                    "settings": {"name": name, "source": "test_picture"},
                    "standing": {"phase": "resting", "trouble": null, "viewers": 0,
                        "is_on_trial": false, "running": null},
                    "best_shown_as": "video", "stream_url": "/a", "snapshot_url": "/b",
                    "video_url": "/c"
                })).collect::<Vec<_>>(),
                "found": [], "ffmpeg": "7.1", "trouble": null
            }),
            "server.temperature_store" => json!({}),
            "server.gcode_store" => json!({"gcode_store": []}),
            _ => json!("ok"),
        }
    }

    fn listing(&self, folder: &str) -> Value {
        let mut folders = BTreeMap::new();
        let mut files = Vec::new();

        for (path, modified) in &self.files {
            let Some(rest) = format!("gcodes/{path}")
                .strip_prefix(folder)
                .and_then(|rest| rest.strip_prefix('/'))
                .map(str::to_owned)
            else {
                continue;
            };

            if let Some((name, _)) = rest.split_once('/') {
                folders.insert(
                    name.to_owned(),
                    json!({"modified": 1.0, "size": 4096, "permissions": "rw", "dirname": name}),
                );
            } else {
                files.push(
                    json!({"modified": modified, "size": 1, "permissions": "rw", "filename": rest}),
                );
            }
        }

        json!({
            "dirs": folders.into_values().collect::<Vec<_>>(),
            "files": files,
            "disk_usage": {"total": 10, "used": 4, "free": 6},
            "root_info": {"name": "gcodes", "permissions": "rw"}
        })
    }

    fn open(&mut self) -> Switcher {
        Switcher::ask_for_what_it_lists(&mut self.session);
        self.converse();

        Switcher::open(self.around(None))
    }

    fn around<'a>(&'a self, here: Option<&'a Destination>) -> SwitcherAround<'a> {
        SwitcherAround {
            session: &self.session,
            here,
            printers: &self.printers,
        }
    }

    fn typed(&mut self, text: &str) -> Switcher {
        let mut switcher = self.open();

        switcher.typed(text, self.around(None));
        switcher
    }

    fn titles(&mut self, text: &str) -> Vec<String> {
        titles(&self.typed(text))
    }

    fn first(&mut self, text: &str) -> Option<Destination> {
        self.typed(text).destination().cloned()
    }
}

fn titles(switcher: &Switcher) -> Vec<String> {
    switcher
        .rows()
        .iter()
        .map(|row| row.title.clone())
        .collect()
}

fn file(path: &str) -> tiller_client::FilePath {
    tiller_client::FilePath::of_a_gcode(path).unwrap()
}

fn printer(name: &str) -> PrinterElsewhere {
    PrinterElsewhere {
        key: format!("http://{}", name.to_lowercase()),
        name: name.to_owned(),
    }
}

#[test]
fn without_anything_typed_the_offered_pages_come_first_then_the_printers_and_never_the_page_one_is_on()
 {
    let mut bench = Bench::with_files(&[("benchy.gcode", 5.0)]);

    bench.printers = vec![printer("Voron"), printer("Ender")];

    let mut switcher = bench.open();
    let here = Destination::Page(Page::Console);

    switcher.look(bench.around(Some(&here)));

    let pages: Vec<_> = Page::ALL
        .into_iter()
        .filter(|page| !matches!(page, Page::Lights | Page::Console))
        .map(|page| page.title().to_owned())
        .collect();
    let printers = ["All printers", "Voron", "Ender"].map(str::to_owned);

    assert_eq!(titles(&switcher), [pages, printers.to_vec()].concat());
    assert_eq!(switcher.groups(), [("Pages", 0..10), ("Printers", 10..13)]);
}

#[test]
fn a_name_in_whole_comes_before_its_start_before_the_start_of_a_word_before_the_middle_of_one_before_initials()
 {
    let mut bench = Bench::with_files(&[
        ("Boat hull.gcode", 1.0),
        ("Big old art t.gcode", 9.0),
        ("Rowboat.gcode", 9.0),
        ("My boat.gcode", 9.0),
        ("Boat.gcode", 1.0),
    ]);

    let found: Vec<_> = bench
        .typed("boat")
        .rows()
        .iter()
        .filter(|row| row.icon == Icon::File)
        .map(|row| row.title.clone())
        .collect();

    assert_eq!(
        found,
        [
            "Boat.gcode",
            "Boat hull.gcode",
            "My boat.gcode",
            "Rowboat.gcode",
            "Big old art t.gcode",
        ]
    );
}

#[test]
fn words_are_taken_in_any_order_and_without_their_case_or_accents() {
    let mut bench = Bench::with_files(&[("Żółw gear.gcode", 1.0)]);

    assert_eq!(
        bench.first("mesh bed"),
        Some(Destination::Page(Page::BedMesh))
    );
    assert_eq!(bench.first("MESH"), Some(Destination::Page(Page::BedMesh)));
    assert_eq!(
        bench.first("gear zolw"),
        Some(Destination::File(file("Żółw gear.gcode")))
    );
    assert_eq!(bench.first("boat mesh"), None);
}

#[test]
fn letters_at_the_start_of_words_find_a_page() {
    let mut bench = Bench::with_files(&[]);

    assert_eq!(bench.first("bm"), Some(Destination::Page(Page::BedMesh)));
    assert_eq!(bench.first("gcv"), Some(Destination::Page(Page::Viewer)));
}

#[test]
fn another_word_for_a_page_finds_it() {
    let mut bench = Bench::with_files(&[]);

    for (word, page) in [
        ("temperatures", Page::Dashboard),
        ("updates", Page::Machine),
        ("themes", Page::Settings),
        ("levelling", Page::BedMesh),
    ] {
        assert_eq!(bench.first(word), Some(Destination::Page(page)), "{word}");
    }
}

#[test]
fn a_page_that_is_not_offered_is_not_found() {
    let mut bench = Bench::with_files(&[]);

    assert_eq!(bench.titles("lights"), Vec::<String>::new());
    assert_eq!(bench.titles("leds"), Vec::<String>::new());
    assert!(!titles(&bench.open()).contains(&"Lights".to_owned()));
}

#[test]
fn among_equals_pages_keep_their_order_and_the_newest_file_comes_first() {
    let mut bench = Bench::with_files(&[
        ("cube old.gcode", 1.0),
        ("cube new.gcode", 50.0),
        ("cube middle.gcode", 20.0),
    ]);

    let found = bench.titles("cube");

    assert_eq!(found[0], "cube new.gcode");
    assert_eq!(found[2..], ["cube middle.gcode", "cube old.gcode"]);
}

#[test]
fn pages_that_fit_equally_stand_in_the_order_of_the_navigation() {
    let mut bench = Bench::with_files(&[]);

    assert_eq!(bench.titles("co")[..2], ["Files", "Console"]);
}

#[test]
fn moving_goes_round_and_typing_goes_back_to_the_first() {
    let mut bench = Bench::with_files(&[]);

    let mut switcher = bench.open();

    let last = switcher.rows().len() - 1;

    assert_eq!(switcher.reached(), Some(0));

    switcher.up();

    assert_eq!(switcher.reached(), Some(last));

    switcher.down();

    assert_eq!(switcher.reached(), Some(0));

    switcher.down();
    switcher.down();

    assert_eq!(switcher.reached(), Some(2));

    switcher.last();

    assert_eq!(switcher.reached(), Some(last));

    switcher.first();
    switcher.down();
    switcher.typed("s", bench.around(None));

    assert_eq!(switcher.reached(), Some(0));
    assert_eq!(switcher.text(), "s");
}

#[test]
fn what_is_reached_stays_reached_when_files_arrive() {
    let mut bench = Bench::with_files(&[]);

    let mut switcher = bench.typed("e");

    switcher.down();

    let reached = switcher.destination().cloned();

    bench.files.push(("e.gcode".to_owned(), 1.0));
    bench.session.read_files_again();
    bench.converse();
    switcher.look(bench.around(None));

    assert_eq!(switcher.destination().cloned(), reached);
}

#[test]
fn nothing_found_is_said_in_words() {
    let mut bench = Bench::with_files(&[]);

    let mut switcher = bench.typed("zzz");

    assert_eq!(switcher.rows(), []);
    assert_eq!(switcher.reached(), None);
    assert_eq!(switcher.destination(), None);
    assert_eq!(
        switcher.nothing(),
        Some("Nothing found. Try another name or fewer letters.")
    );

    switcher.down();
    switcher.up();

    assert_eq!(switcher.reached(), None);
}

#[test]
fn until_the_files_are_read_nothing_found_says_that_they_are_being_read() {
    let mut bench = Bench::new();

    bench.connect();
    Switcher::ask_for_what_it_lists(&mut bench.session);

    let mut switcher = Switcher::open(bench.around(None));

    switcher.typed("zzz", bench.around(None));

    assert_eq!(
        switcher.nothing(),
        Some("Nothing found so far. Still reading the files.")
    );
}

#[test]
fn every_kind_of_place_is_led_to() {
    let mut bench = Bench::with_files(&[("parts/benchy.gcode", 2.0), (".secret.gcode", 3.0)]);

    bench.cameras = vec!["Nozzle cam"];
    bench.printers = vec![printer("Voron")];

    assert_eq!(bench.first("queue"), Some(Destination::Page(Page::Queue)));
    assert_eq!(bench.first("all printers"), Some(Destination::AllPrinters));
    assert_eq!(
        bench.first("voron"),
        Some(Destination::Printer("http://voron".to_owned()))
    );
    assert_eq!(
        bench.first("set up klipper"),
        Some(Destination::KlipperSetup)
    );
    assert_eq!(
        bench.first("nozzle"),
        Some(Destination::Camera("uid of Nozzle cam".to_owned()))
    );

    let switcher = bench.typed("bench");
    let rows: Vec<_> = switcher
        .rows()
        .iter()
        .map(|row| {
            (
                row.title.as_str(),
                row.detail.as_deref(),
                row.group,
                row.destination.clone(),
            )
        })
        .collect();

    assert_eq!(
        rows,
        [
            (
                "benchy.gcode",
                Some("parts"),
                "Files",
                Destination::File(file("parts/benchy.gcode"))
            ),
            (
                "benchy.gcode",
                Some("Toolpaths · parts"),
                "Files",
                Destination::Toolpaths(file("parts/benchy.gcode"))
            ),
        ]
    );
    assert_eq!(bench.titles("secret"), Vec::<String>::new());
    assert_eq!(bench.titles("benchy.gcode")[0], "benchy.gcode");
}

#[test]
fn a_row_only_ever_leads_somewhere_and_opening_the_switcher_only_reads() {
    let mut bench = Bench::with_files(&[("benchy.gcode", 1.0)]);

    bench.printers = vec![printer("Voron")];
    bench.cameras = vec!["Cam"];

    for text in [
        "", "c", "benchy", "stop", "restart", "reboot", "cancel", "home",
    ] {
        for row in bench.typed(text).rows() {
            let SwitcherRow {
                icon: _,
                title: _,
                detail: _,
                group: _,
                destination,
            } = row;

            match destination {
                Destination::Page(_)
                | Destination::AllPrinters
                | Destination::Printer(_)
                | Destination::KlipperSetup
                | Destination::File(_)
                | Destination::Toolpaths(_)
                | Destination::Camera(_) => {}
            }
        }
    }

    let reads = [
        "server.info",
        "server.connection.identify",
        "printer.info",
        "printer.gcode.help",
        "printer.objects.list",
        "printer.objects.subscribe",
        "server.temperature_store",
        "server.gcode_store",
        "server.files.roots",
        "server.files.get_directory",
        "server.webcams.list",
        "tiller.cameras.list",
        "tiller.power.waiting",
    ];

    for method in &bench.asked {
        assert!(reads.contains(&method.as_str()), "{method}");
    }
}

#[test]
fn no_more_than_fifty_rows_are_shown() {
    let names: Vec<_> = (0..200)
        .map(|number| format!("part {number}.gcode"))
        .collect();
    let files: Vec<_> = names.iter().map(|name| (name.as_str(), 1.0)).collect();
    let mut bench = Bench::with_files(&files);

    assert_eq!(bench.typed("part").rows().len(), 50);
}
