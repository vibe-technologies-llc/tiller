use std::{cell::RefCell, rc::Rc, time::Duration};

use serde_json::{Value, json};
use tiller_client::{
    Action, Arranging, CallError, CardRow, CheckRow, Clock, ColumnWidth, DashboardCard,
    DashboardColumn, DashboardDeed, Degrees, DropPlace, FirstDay, JobCard, Look, Offer,
    OfferedPreset, OwnTestForm, OwnTestKind, OwnTestRow, PresetForm, PresetRow, Reason, Session,
    SessionOptions, SettingsDeed, SettingsReason, ShownDashboard, ShownTemperature, ShownThemes,
    ThemeChoice, ThemeForm, ThemeRow, Thermal, Topic, UnitChoice, file_name_of_a_theme,
    take_in_a_theme,
};
use tiller_protocol::calls::server::ClientKind;
use tiller_theme::{Colour, Scheme, Theme, Token, default_theme};

const NOW: Duration = Duration::from_hours(499_475);
const OURS: &str = "tiller_settings";
const POST: &str = "server.database.post_item";

type Database = Rc<RefCell<Value>>;

struct Bench {
    session: Session,
    database: Database,
    state: &'static str,
    components: Vec<&'static str>,
    refuses_the_write: Option<usize>,
    is_unreadable: bool,
    asked: Vec<(String, Value)>,
}

impl Bench {
    fn beside(database: &Database) -> Self {
        Self::reading(database, true)
    }

    fn reading(database: &Database, reads_the_settings: bool) -> Self {
        let mut options = SessionOptions::new("test", "1", ClientKind::Other);

        options.reads_the_settings = reads_the_settings;

        Self::with(database, options)
    }

    fn remembering(database: &Database, dashboard: &str) -> Self {
        let mut options = SessionOptions::new("test", "1", ClientKind::Other);

        options.reads_the_settings = true;
        options.dashboard_as_seen = Some(dashboard.to_owned());

        Self::with(database, options)
    }

    fn with(database: &Database, options: SessionOptions) -> Self {
        Self {
            session: Session::new(options),
            database: Rc::clone(database),
            state: "standby",
            components: vec!["database"],
            refuses_the_write: None,
            is_unreadable: false,
            asked: Vec::new(),
        }
    }

    fn is_told(&mut self, namespace: &str) {
        let told = json!({
            "jsonrpc": "2.0",
            "method": "notify_tiller_settings_changed",
            "params": [{"namespace": namespace}]
        });

        self.session.received(NOW, &told.to_string()).unwrap();
    }

    fn readings_of(&self, namespace: &str) -> usize {
        self.asked
            .iter()
            .filter(|(method, params)| {
                method == "server.database.get_item" && params["namespace"] == namespace
            })
            .count()
    }

    fn printing(self) -> Self {
        Self {
            state: "printing",
            ..self
        }
    }

    fn with_spoolman(mut self) -> Self {
        self.components.push("spoolman");
        self
    }

    fn open(mut self) -> Self {
        self.session.opened(NOW);
        self.converse();
        self.asked.clear();
        self.session.take_changes();
        self
    }

    fn converse(&mut self) {
        while let Some(frame) = self.session.next_frame() {
            let request: Value = serde_json::from_str(&frame).unwrap();
            let method = request["method"].as_str().unwrap().to_owned();

            let mut answer = self.answer(&method, &request["params"]);

            answer["jsonrpc"] = json!("2.0");
            answer["id"] = request["id"].clone();

            self.asked.push((method, request["params"].clone()));
            self.session.received(NOW, &answer.to_string()).unwrap();
        }
    }

    fn answer(&mut self, method: &str, params: &Value) -> Value {
        let missing = json!({"error": {"code": -32601, "message": "Not found"}});

        match method {
            "server.info" => json!({"result": {
                "klippy_connected": true, "klippy_state": "ready", "components": self.components,
                "moonraker_version": "v0.9.3"
            }}),

            "printer.info" => json!({"result": {
                "state": "ready", "state_message": "", "hostname": "voron"
            }}),

            "printer.objects.list" => json!({"result": {
                "objects": self.status().as_object().unwrap().keys().collect::<Vec<_>>()
            }}),

            "printer.objects.subscribe" => {
                json!({"result": {"eventtime": 1.0, "status": self.status()}})
            }

            "printer.gcode.script" => json!({"result": "ok"}),

            "server.database.get_item" if self.is_unreadable => {
                json!({"error": {"code": 500, "message": "The disk is gone"}})
            }

            "server.database.get_item" => {
                let kept = place(&self.database.borrow(), params);

                match kept {
                    Value::Null => missing,
                    kept => json!({"result": {
                        "namespace": params["namespace"], "key": params["key"], "value": kept
                    }}),
                }
            }

            POST | "server.database.delete_item" => self.write(method, params, missing),
            _ => missing,
        }
    }

    fn write(&mut self, method: &str, params: &Value, missing: Value) -> Value {
        assert_eq!(params["namespace"], OURS);

        match &mut self.refuses_the_write {
            Some(0) => return json!({"error": {"code": 500, "message": "The disk is full"}}),
            Some(left) => *left -= 1,
            None => {}
        }

        let mut database = self.database.borrow_mut();
        let path: Vec<_> = path(params).collect();
        let (last, above) = path.split_last().unwrap();

        let above = above
            .iter()
            .fold(&mut *database, |place, part| &mut place[part]);

        if method == POST {
            above[last] = params["value"].clone();
        } else if above
            .as_object_mut()
            .and_then(|above| above.remove(last))
            .is_none()
        {
            return missing;
        }

        json!({"result": {"namespace": OURS, "key": params["key"], "value": null}})
    }

    fn status(&self) -> Value {
        json!({
            "webhooks": {"state": "ready", "state_message": ""},
            "extruder": {"temperature": 25.0, "target": 0.0, "can_extrude": false},
            "heater_bed": {"temperature": 24.0, "target": 60.0},
            "heater_generic chamber": {"temperature": 24.0, "target": 0.0},
            "heaters": {"available_sensors": []},
            "print_stats": {
                "state": self.state, "filename": "cube.gcode", "print_duration": 3600.0
            },
            "virtual_sdcard": {"is_active": self.state == "printing", "progress": 0.5},
            "configfile": {"settings": {
                "extruder": {"min_temp": 0.0, "max_temp": 281.0},
                "heater_bed": {"min_temp": 0.0, "max_temp": 110.0},
                "heater_generic chamber": {"min_temp": 0.0, "max_temp": 70.0}
            }}
        })
    }

    fn press(&mut self, action: &Action) -> Result<(), String> {
        let offer = self.session.offer(action);
        let ticket = self
            .session
            .press(NOW, action, offer.question())
            .map_err(|problem| problem.to_string())?;

        self.converse();

        match ticket.outcome() {
            Some(Ok(_)) => Ok(()),
            Some(Err(problem)) => Err(problem.to_string()),
            None => panic!("nobody answered {action:?}"),
        }
    }

    fn take_in(&mut self, file: &str) -> Result<(), String> {
        let deed = take_in_a_theme(&self.session, file.as_bytes())?;

        self.press(&deed.action())
    }

    fn themes(&self, look: &Look) -> Vec<ThemeRow> {
        ShownThemes::of(Some(&self.session), look, true).rows
    }

    fn theme(&self, id: &str) -> ThemeRow {
        let mut rows = self.themes(&Look::default()).into_iter();

        rows.find(|row| row.id == id).unwrap()
    }

    fn presets(&self) -> Vec<(String, String)> {
        PresetRow::all(&self.session)
            .into_iter()
            .map(|row| (row.name, row.words))
            .collect()
    }

    fn scripts(&self) -> Vec<&str> {
        self.asked
            .iter()
            .filter(|(method, _)| method == "printer.gcode.script")
            .map(|(_, params)| params["script"].as_str().unwrap())
            .collect()
    }

    fn writes(&self) -> usize {
        self.asked
            .iter()
            .filter(|(method, _)| method == POST)
            .count()
    }
}

fn path(params: &Value) -> impl Iterator<Item = String> {
    let key = params["key"].as_array().cloned().unwrap_or_default();

    [params["namespace"].clone()]
        .into_iter()
        .chain(key)
        .map(|part| part.as_str().unwrap().to_owned())
        .collect::<Vec<_>>()
        .into_iter()
}

fn place(database: &Value, params: &Value) -> Value {
    path(params)
        .fold(database, |place, part| &place[part])
        .clone()
}

fn database(kept: Value) -> Database {
    Rc::new(RefCell::new(kept))
}

fn empty() -> Database {
    database(json!({}))
}

fn nord() -> Theme {
    let mut theme = Theme {
        name: "Nord".to_owned(),
        ..default_theme()
    };

    theme.palette.paint(Token::Accent, Colour::hex(0x0088_c0d0));
    theme
}

fn measure(choice: UnitChoice) -> Action {
    SettingsDeed::Measure(choice).action()
}

fn pla() -> Value {
    json!({"name": "PLA", "targets": {"extruder": 210.0, "heater_bed": 60.0}})
}

#[test]
fn a_theme_imported_in_one_app_is_offered_in_the_other_and_shown_where_the_printers_is() {
    let kept = empty();
    let mut desktop = Bench::beside(&kept).open();
    let mut website = Bench::beside(&kept).open();
    let mut look = Look::default();

    desktop.take_in(&nord().to_toml().unwrap()).unwrap();
    website.session.read_settings();
    website.converse();

    assert_eq!(website.theme("nord").theme, nord());
    assert_eq!(website.theme("nord").words, "Dark, kept with the printer");
    assert!(website.session.take_changes().is_about(Topic::Settings));

    let for_all = look.pick("nord", &nord()).unwrap();

    website.press(&for_all).unwrap();
    desktop.session.read_settings();
    desktop.converse();

    assert!(look.follow(desktop.session.settings()));
    assert_eq!(look.theme(true), nord());
    assert!(
        desktop
            .themes(&look)
            .iter()
            .any(|row| row.is_picked && row.id == "nord")
    );

    look.choose(ThemeChoice::One, true);

    assert_eq!(look.pick("fjord", &nord()), None);
    assert_eq!(look.theme(true).name, "Fjord");
}

#[test]
fn a_theme_file_is_a_strangers_and_taken_only_as_far_as_it_is_one() {
    let mut bench = Bench::beside(&empty()).open();
    let written = nord().to_toml().unwrap();
    let mut melted = nord();
    let mut faint = nord();

    melted.palette.paint(Token::Danger, melted.palette.panel);
    faint.palette.paint(Token::Muted, faint.palette.border);
    faint.name = "  Fa\u{202e}int\n\u{7} ".to_owned();

    let refused = [
        ("not = [toml".to_owned(), "That file is no theme"),
        (written.replace("#88c0d0", "red"), "is not a colour"),
        ("#".repeat(100_000), "too large"),
        (melted.to_toml().unwrap(), "emergency stop"),
    ];

    for (file, words) in refused {
        let told = bench.take_in(&file).unwrap_err();

        assert!(told.contains(words) && !told.contains('\n'), "{told}");
    }

    assert_eq!(bench.writes(), 0);

    bench.take_in(&faint.to_toml().unwrap()).unwrap();
    bench.take_in(&written).unwrap();

    let faint = bench.theme("faint");

    assert_eq!(faint.name, "Faint");
    assert_eq!(faint.faint, Some("Some of it is hard to read"));
    assert_eq!(bench.theme("nord").faint, None);
    assert_eq!(
        bench.take_in(&written).unwrap_err(),
        "Nord is there already"
    );

    bench
        .take_in(&written.replace("#88c0d0", "#81a1c1"))
        .unwrap();
    bench
        .take_in(&written.replace("\"Nord\"", "\"Glacier\""))
        .unwrap();

    assert_eq!(bench.theme("nord 2").name, "Nord 2");
    assert_eq!(bench.theme("glacier 2").name, "Glacier 2");
    assert_eq!(file_name_of_a_theme("Nørd / 2"), "nørd---2.toml");
}

#[test]
fn a_deleted_theme_is_asked_about_and_leaves_no_app_without_one() {
    let kept = database(json!({OURS: {
        "theme": "nord", "themes": {"nord": nord()}
    }}));
    let mut bench = Bench::beside(&kept).open();
    let mut look = Look::default();

    assert_eq!(bench.session.settings().theme_for_all(), nord());

    let deletion = bench.theme("nord").deletion.unwrap();

    assert!(
        matches!(bench.session.offer(&deletion), Offer::Ask(question)
        if question.title == "Delete the theme Nord?")
    );

    bench.press(&deletion).unwrap();

    assert_eq!(kept.borrow()[OURS], json!({"themes": {}}));
    assert_eq!(bench.session.settings().theme_for_all(), default_theme());
    assert!(!look.follow(bench.session.settings()));
    assert_eq!(bench.theme("glacier").deletion, None);
}

#[test]
fn a_theme_is_changed_in_a_form_that_says_what_can_hardly_be_read() {
    let kept = database(json!({OURS: {"themes": {"nord": nord()}}}));
    let mut bench = Bench::beside(&kept).open();

    let mut own = ThemeForm::like(&bench.session, &bench.theme("glacier"));
    let mut form = ThemeForm::of(&bench.theme("nord"));

    assert_eq!(
        (own.name(), own.title()),
        ("Glacier 2", "A theme of your own")
    );
    assert_eq!((form.name(), form.title()), ("Nord", "Change the theme"));

    form.type_colour(Token::Muted, "#2f2f2f".to_owned());
    form.type_colour(Token::Accent, "blu".to_owned());

    assert_eq!(form.colour(Token::Accent), nord().palette.accent);
    assert_eq!(
        form.faint().unwrap(),
        "Hard to read: Quiet words on under the pointer."
    );
    assert_eq!(form.colour_problem(Token::Accent), None);
    assert_eq!(form.enter(&bench.session), None);
    assert!(form.colour_problem(Token::Accent).is_some());

    form.type_colour(Token::Accent, " 8fbcbb ".to_owned());
    form.choose_scheme(Scheme::Light);
    form.type_name("Midnight".to_owned());

    assert_eq!(form.enter(&bench.session), None);
    assert_eq!(
        form.problem(&bench.session).unwrap(),
        "There is a Midnight here already"
    );

    form.type_name("Polar".to_owned());

    let action = form.enter(&bench.session).unwrap();

    bench.press(&action).unwrap();

    let changed = bench.theme("nord").theme;

    assert_eq!(
        (changed.name.as_str(), changed.scheme),
        ("Polar", Scheme::Light)
    );
    assert_eq!(changed.palette.accent, Colour::hex(0x008f_bcbb));

    own.type_colour(Token::Danger, "#131313".to_owned());

    assert_eq!(own.enter(&bench.session), None);
    assert_eq!(
        own.problem(&bench.session).unwrap(),
        SettingsReason::HidesTheStop.to_string()
    );
}

#[test]
fn a_preset_kept_in_one_app_heats_from_the_other() {
    let kept = empty();
    let mut desktop = Bench::beside(&kept).open();
    let mut website = Bench::beside(&kept).open();
    let mut form = PresetForm::new(&desktop.session);

    assert_eq!(PresetForm::why_not(&desktop.session), None);
    assert_eq!(
        form.heaters().collect::<Vec<_>>(),
        ["Extruder", "Bed", "Chamber"]
    );
    assert_eq!((form.target(0), form.target(1)), ("", "60"));

    form.type_target(0, "500".to_owned());

    assert_eq!(form.enter(&desktop.session), None);
    assert_eq!(form.target_problem(0).unwrap(), "At most 281");

    form.type_target(0, "210".to_owned());

    assert_eq!(form.enter(&desktop.session), None);
    assert_eq!(form.problem(&desktop.session).unwrap(), "It needs a name");

    form.type_name(" PLA ".to_owned());

    let action = form.enter(&desktop.session).unwrap();

    desktop.press(&action).unwrap();

    assert_eq!(kept.borrow()[OURS]["presets"], json!({"pla": pla()}));

    website.session.read_settings();
    website.converse();

    let row = PresetRow::all(&website.session).remove(0);

    assert_eq!(row.words, "Extruder 210 °C, Bed 60 °C");
    assert_eq!(website.session.offer(&row.press), Offer::Ready);

    website.press(&row.press).unwrap();

    assert_eq!(
        website.scripts(),
        ["SET_HEATER_TEMPERATURE HEATER=extruder TARGET=210\n\
          SET_HEATER_TEMPERATURE HEATER=heater_bed TARGET=60"]
    );
}

#[test]
fn a_preset_is_refused_whole_as_its_heaters_are_and_asked_about_during_a_print() {
    let kept = database(json!({OURS: {"presets": {
        "pla": pla(),
        "too hot": {"name": "Too hot", "targets": {"extruder": 300.0, "heater_bed": 60.0}},
        "other printer": {"name": "Other printer", "targets": {"extruder1": 210.0}}
    }}}));
    let mut bench = Bench::beside(&kept).printing().open();

    let rows = PresetRow::all(&bench.session);
    let [other, pla, too_hot] = &rows[..] else {
        panic!("{rows:?}");
    };

    assert_eq!(other.words, "Extruder 1 210 °C");
    assert_eq!(
        bench.session.offer(&other.press).reason(),
        Some(&Reason::NotFound("extruder1".to_owned()))
    );
    assert_eq!(
        bench
            .session
            .offer(&too_hot.press)
            .reason()
            .unwrap()
            .to_string(),
        "At most 281 °C"
    );

    let question = bench.session.offer(&pla.press).question().cloned().unwrap();

    assert_eq!(question.title, "Set PLA now?");
    assert_eq!(
        question.consequence,
        "cube.gcode is under way, and goes on with Extruder 210 °C, Bed 60 °C."
    );
    assert!(bench.session.press(NOW, &pla.press, None).is_err());
    assert_eq!(
        bench.session.offer(&pla.deletion).question().unwrap().yes,
        "Delete"
    );

    bench.press(&pla.deletion).unwrap();

    assert_eq!(bench.presets().len(), 2);

    bench.session.closed();

    assert_eq!(
        bench.session.offer(&pla.press).reason(),
        Some(&Reason::NotConnected)
    );
    assert_eq!(bench.presets().len(), 2);
}

#[test]
fn what_a_newer_app_keeps_survives_and_what_cannot_be_read_counts_as_not_there() {
    let mut newer = json!(nord());

    newer["palette"]["glow"] = json!("#ffffff");
    newer["author"] = json!("somebody");

    let kept = database(json!({OURS: {
        "theme": 3,
        "themes": {"nord": newer, "torn": {"name": "Torn"}, "": nord()},
        "presets": {
            "pla": {"name": "PLA", "targets": {"extruder": 210.0}, "fan": 0.5},
            "torn": {"targets": {"extruder": "hot", "heater_bed": 1e99}},
            "nothing": []
        },
        "units": {"temperature": "kelvin", "clock": "12", "length": "inch"}
    }}));
    let mut bench = Bench::beside(&kept).open();

    assert_eq!(bench.themes(&Look::default()).len(), 5);
    assert_eq!(
        bench.presets(),
        [("PLA".to_owned(), "Extruder 210 °C".to_owned())]
    );
    assert_eq!(bench.session.units().degrees, Degrees::Celsius);
    assert_eq!(bench.session.units().clock, Clock::TwelveHours);

    let mut theme = ThemeForm::of(&bench.theme("nord"));

    theme.type_colour(Token::Accent, "#8fbcbb".to_owned());

    let theme = theme.enter(&bench.session).unwrap();
    let row = PresetRow::all(&bench.session).remove(0);
    let mut preset = PresetForm::of(&bench.session, &row.id, &row.preset);

    preset.type_target(0, String::new());
    preset.type_target(1, "0".to_owned());

    let preset = preset.enter(&bench.session).unwrap();

    bench.press(&theme).unwrap();
    bench.press(&preset).unwrap();
    bench
        .press(&measure(UnitChoice::Week(FirstDay::Sunday)))
        .unwrap();

    let kept = kept.borrow()[OURS].clone();

    assert_eq!(kept["themes"]["nord"]["author"], "somebody");
    assert_eq!(kept["themes"]["nord"]["palette"]["glow"], "#ffffff");
    assert_eq!(kept["themes"]["nord"]["palette"]["accent"], "#8fbcbb");
    assert_eq!(
        kept["presets"]["pla"],
        json!({"name": "PLA", "targets": {"heater_bed": 0.0}, "fan": 0.5})
    );
    assert_eq!(kept["presets"]["torn"]["targets"]["extruder"], "hot");
    assert_eq!(
        kept["units"],
        json!({"temperature": "kelvin", "clock": "12", "length": "inch", "week": "sunday"})
    );
}

#[test]
fn the_units_of_the_printer_are_those_of_every_word_about_it() {
    let kept = empty();
    let mut bench = Bench::beside(&kept).open();
    let bed = |bench: &Bench| ShownTemperature::of(&bench.session, "heater_bed").temperature;
    let refusal = |bench: &Bench| {
        let extruder = Thermal::all(&bench.session).remove(0);

        bench
            .session
            .offer(&extruder.set_to(300.0))
            .reason()
            .unwrap()
            .to_string()
    };

    assert_eq!(
        (bed(&bench), refusal(&bench)),
        ("24.0 °C".to_owned(), "At most 281 °C".to_owned())
    );

    bench
        .press(&measure(UnitChoice::Degrees(Degrees::Fahrenheit)))
        .unwrap();

    assert!(bench.session.take_changes().is_about(Topic::Units));
    assert_eq!(
        (bed(&bench), refusal(&bench)),
        ("75.2 °F".to_owned(), "At most 537 °F".to_owned())
    );

    let mut form = PresetForm::new(&bench.session);

    form.type_name("Dry".to_owned());
    form.type_target(1, "140".to_owned());

    let action = form.enter(&bench.session).unwrap();

    bench.press(&action).unwrap();

    assert_eq!(form.unit(), "°F");
    assert_eq!(
        kept.borrow()[OURS]["presets"]["dry"]["targets"],
        json!({"heater_bed": 60.0})
    );

    bench.session.take_changes();
    bench.session.read_settings();
    bench.converse();

    let changes = bench.session.take_changes();

    assert!(!changes.is_about(Topic::Units) && !changes.is_about(Topic::Settings));

    bench.session.closed();

    assert_eq!(bed(&bench), "75.2 °F");
}

#[test]
fn a_clock_of_twelve_hours_is_read_wherever_a_time_stands() {
    let kept = database(json!({OURS: {"units": {"clock": "12"}}}));
    let bench = Bench::beside(&kept).printing().open();
    let card = JobCard::of(&bench.session, |_| 3_600).unwrap();
    let done = card.facts.iter().find(|fact| fact.label == "Done at");

    assert_eq!(done.unwrap().value, "1:00 pm");
}

#[test]
fn presets_of_mainsail_and_fluidd_are_offered_and_nothing_is_written_there() {
    let theirs = json!({
        "mainsail": {"presets": {"presets": {
            "1": {"name": "ABS", "gcode": "PREHEAT_CHAMBER", "values": {
                "extruder": {"bool": true, "type": "heater", "value": 240},
                "heater_bed": {"bool": true, "type": "heater", "value": "100"},
                "heater_generic chamber": {"bool": false, "type": "heater", "value": 60}
            }},
            "2": {"name": "PLA", "gcode": "", "values": {
                "extruder": {"bool": true, "type": "heater", "value": 210},
                "heater_bed": {"bool": true, "type": "heater", "value": 60}
            }},
            "3": {"name": "Only G-code", "gcode": "M117 hi", "values": {}}
        }}},
        "fluidd": {"uiSettings": {"dashboard": {"tempPresets": [
            {"id": "1", "name": "PLA", "values": {
                "extruder": {"value": 205, "type": "heater", "active": true},
                "chamber": {"value": 40, "type": "heater", "active": true},
                "shed": {"value": 40, "type": "fan", "active": true}
            }},
            "torn"
        ]}}},
        OURS: {"presets": {"pla": pla()}}
    });
    let kept = database(theirs.clone());
    let mut bench = Bench::beside(&kept).open();

    assert_eq!(OfferedPreset::all(&bench.session), []);

    bench.session.look_for_presets_elsewhere();
    bench.converse();

    let offered = OfferedPreset::all(&bench.session);
    let told: Vec<_> = offered
        .iter()
        .map(|one| {
            (
                one.from,
                one.name.as_str(),
                one.words.as_str(),
                one.note.as_deref(),
            )
        })
        .collect();

    assert_eq!(
        told,
        [
            (
                "Mainsail",
                "ABS",
                "Extruder 240 °C, Bed 100 °C",
                Some("Its G-code stays in Mainsail.")
            ),
            (
                "Fluidd",
                "PLA",
                "Extruder 205 °C, Chamber 40 °C",
                Some("Comes without shed, which this printer has not.")
            ),
        ]
    );

    bench
        .press(&OfferedPreset::take_all(&offered).unwrap())
        .unwrap();

    assert_eq!(OfferedPreset::all(&bench.session), []);
    assert_eq!(
        bench
            .presets()
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>(),
        ["ABS", "PLA", "PLA 2"]
    );
    assert_eq!(kept.borrow()["mainsail"], theirs["mainsail"]);
    assert_eq!(kept.borrow()["fluidd"], theirs["fluidd"]);
}

#[test]
fn a_write_that_fails_half_way_is_told_and_what_was_kept_is_shown() {
    let kept = database(json!({"mainsail": {"presets": {"presets": {
        "1": {"name": "ABS", "values": {"extruder": {"bool": true, "value": 240}}},
        "2": {"name": "PLA", "values": {"extruder": {"bool": true, "value": 210}}}
    }}}}));
    let mut bench = Bench::beside(&kept).open();

    bench.session.look_for_presets_elsewhere();
    bench.converse();
    bench.refuses_the_write = Some(1);

    let all = OfferedPreset::take_all(&OfferedPreset::all(&bench.session)).unwrap();
    let problem = bench.press(&all).unwrap_err();

    assert!(problem.contains("The disk is full"), "{problem}");
    assert_eq!(bench.presets().len(), 1);
    assert_eq!(OfferedPreset::all(&bench.session).len(), 1);
}

#[test]
fn nothing_is_kept_before_it_was_read_and_an_app_that_does_not_ask_never_reads() {
    let kept = database(json!({OURS: {"units": {"temperature": "fahrenheit"}}}));
    let mut waiting = Bench::beside(&kept);
    let twelve = measure(UnitChoice::Clock(Clock::TwelveHours));

    assert_eq!(
        waiting.session.offer(&twelve).reason(),
        Some(&Reason::NotConnected)
    );

    waiting.session.opened(NOW);

    assert_eq!(
        waiting.session.offer(&twelve).reason(),
        Some(&Reason::StillReading)
    );

    let mut phone = Bench::reading(&kept, false).open();

    phone.session.read_settings();
    phone.converse();

    assert_eq!(phone.asked, []);
    assert_eq!(phone.session.units().degrees, Degrees::Celsius);
}

fn arrange(deed: DashboardDeed) -> Action {
    SettingsDeed::Arrange(deed).action()
}

fn arranging(bench: &Bench) -> Arranging {
    Arranging::of(&bench.session)
}

fn row(bench: &Bench, card: DashboardCard) -> CardRow {
    arranging(bench).row(card).unwrap().clone()
}

fn columns(bench: &Bench) -> [Vec<&'static str>; 2] {
    let Arranging { first, second, .. } = arranging(bench);

    [first, second].map(|column| column.iter().map(|row| row.card.name()).collect())
}

fn shown(bench: &Bench) -> [Vec<&'static str>; 2] {
    let shown = ShownDashboard::of(&bench.session);

    [shown.first, shown.second].map(|column| column.into_iter().map(DashboardCard::name).collect())
}

const USUAL: [&[&str]; 2] = [
    &["print", "camera", "extrude-and-tune", "outputs", "lights"],
    &["temperatures", "moves", "macros"],
];

#[test]
fn a_card_moved_in_one_app_is_in_the_same_place_in_the_other() {
    let kept = empty();
    let mut desktop = Bench::beside(&kept).printing().open();
    let mut website = Bench::beside(&kept).open();

    assert_eq!(columns(&desktop), USUAL);
    assert_eq!(
        shown(&desktop),
        [
            vec!["print", "extrude-and-tune"],
            vec!["temperatures", "moves"]
        ]
    );

    let across = arranging(&desktop)
        .dropped(
            DashboardCard::Temperatures,
            DropPlace {
                column: DashboardColumn::First,
                gap: 1,
            },
        )
        .unwrap();

    desktop.press(&across).unwrap();
    desktop
        .press(&arrange(DashboardDeed::Hide(DashboardCard::Moves)))
        .unwrap();
    desktop.press(&Arranging::widen(ColumnWidth::Half)).unwrap();
    website.session.read_settings();
    website.converse();

    assert!(website.session.take_changes().is_about(Topic::Settings));
    assert_eq!(
        shown(&website),
        [vec!["print", "temperatures", "extrude-and-tune"], vec![]]
    );
    assert_eq!(arranging(&website), {
        desktop.session.take_changes();
        arranging(&desktop)
    });
    assert_eq!(
        ShownDashboard::of(&website.session).width,
        ColumnWidth::Half
    );
    assert!(!ShownDashboard::of(&website.session).is_in_two_columns());

    website.press(&Arranging::as_usual()).unwrap();
    desktop.session.read_settings();
    desktop.converse();

    assert_eq!(columns(&desktop), USUAL);
    assert_eq!(kept.borrow()[OURS], json!({}));
    assert!(!website.session.offer(&Arranging::as_usual()).is_offered());
}

#[test]
fn the_buttons_of_a_card_move_it_a_row_or_across_and_stop_at_the_ends() {
    let mut bench = Bench::beside(&empty()).open();
    let deeds = |bench: &Bench| row(bench, DashboardCard::Moves).deeds;

    let [up, down, across, hide] = deeds(&bench);

    assert_eq!(
        [&up.label, &down.label, &across.label, &hide.label],
        [
            "Move: one up",
            "Move: one down",
            "Move: into the first column",
            "Move: hide"
        ]
    );

    bench.press(&up.action).unwrap();

    assert_eq!(columns(&bench)[1], ["moves", "temperatures", "macros"]);
    assert!(deeds(&bench)[0].refused.is_some());

    bench.press(&deeds(&bench)[1].action).unwrap();
    bench.press(&deeds(&bench)[1].action).unwrap();

    assert_eq!(columns(&bench)[1], ["temperatures", "macros", "moves"]);
    assert!(deeds(&bench)[1].refused.is_some());

    bench.press(&deeds(&bench)[2].action).unwrap();

    assert_eq!(
        columns(&bench)[0],
        [
            "print",
            "camera",
            "moves",
            "extrude-and-tune",
            "outputs",
            "lights"
        ]
    );
    assert_eq!(
        row(&bench, DashboardCard::Moves).in_words,
        "Move, 3 of 6 in the first column"
    );
}

#[test]
fn a_card_dropped_beside_its_own_place_stays_and_one_dropped_back_leaves_nothing_written() {
    let kept = empty();
    let mut bench = Bench::beside(&kept).open();
    let into_gap = |bench: &Bench, gap| {
        arranging(bench).dropped(
            DashboardCard::Outputs,
            DropPlace {
                column: DashboardColumn::First,
                gap,
            },
        )
    };

    assert_eq!([3, 4].map(|gap| into_gap(&bench, gap)), [None, None]);

    bench.press(&into_gap(&bench, 0).unwrap()).unwrap();

    assert!(kept.borrow()[OURS]["dashboard"]["columns"].is_array());

    bench.press(&into_gap(&bench, 4).unwrap()).unwrap();

    assert_eq!(kept.borrow()[OURS], json!({"dashboard": {}}));
}

#[test]
fn the_print_can_be_moved_and_never_hidden_since_it_is_paused_there() {
    let kept = database(json!({OURS: {"dashboard": {"hidden": {"print": true}}}}));
    let mut bench = Bench::beside(&kept).printing().open();
    let hide = arrange(DashboardDeed::Hide(DashboardCard::Print));

    assert_eq!(shown(&bench)[0], ["print", "extrude-and-tune"]);
    assert_eq!(
        bench.session.offer(&hide).reason(),
        Some(&SettingsReason::DrivesThePrint.into())
    );
    assert!(bench.press(&hide).is_err());

    for _ in 0..2 {
        let [_, down, ..] = row(&bench, DashboardCard::Print).deeds;

        bench.press(&down.action).unwrap();
    }

    assert_eq!(shown(&bench)[0], ["extrude-and-tune", "print"]);
}

#[test]
fn what_a_newer_app_put_on_the_dashboard_is_passed_over_and_kept() {
    let kept = database(json!({OURS: {"dashboard": {
        "columns": [["cameras", "print", "extrude-and-tune", "print"], ["spools", "macros"]],
        "hidden": {"cameras": true, "lights": true},
        "width": "enormous",
        "colour": "blue"
    }}}));
    let mut bench = Bench::beside(&kept).open();

    assert_eq!(
        columns(&bench),
        [
            vec!["print", "camera", "extrude-and-tune", "outputs", "lights"],
            vec!["temperatures", "moves", "macros"]
        ]
    );
    assert_eq!(arranging(&bench).width, ColumnWidth::Usual);
    assert_eq!(row(&bench, DashboardCard::Lights).note, Some("Hidden"));

    let [_, _, across, show] = row(&bench, DashboardCard::Lights).deeds;

    bench.press(&show.action).unwrap();
    bench.press(&across.action).unwrap();

    assert_eq!(
        kept.borrow()[OURS]["dashboard"],
        json!({
            "columns": [
                ["cameras", "print", "camera", "extrude-and-tune", "spool", "outputs"],
                ["temperatures", "moves", "spools", "macros", "lights"]
            ],
            "hidden": {"cameras": true},
            "width": "enormous",
            "colour": "blue"
        })
    );
}

#[test]
fn a_layout_kept_before_there_were_spools_gets_the_card_in_its_usual_place() {
    let kept = database(json!({OURS: {"dashboard": {
        "columns": [["print", "camera", "extrude-and-tune", "outputs"], ["moves"]]
    }}}));

    let without = Bench::beside(&kept).open();
    let with = Bench::beside(&kept).with_spoolman().open();

    assert!(!columns(&without)[0].contains(&"spool"));
    assert_eq!(
        columns(&with)[0],
        [
            "print",
            "camera",
            "extrude-and-tune",
            "spool",
            "outputs",
            "lights"
        ]
    );
}

#[test]
fn a_layout_that_cannot_be_read_is_the_usual_one() {
    for nonsense in [
        json!("wide"),
        json!({"columns": "print", "hidden": 3, "width": []}),
        json!({"columns": [3, {"print": 1}, [7, null]]}),
    ] {
        let bench = Bench::beside(&database(json!({OURS: {"dashboard": nonsense}}))).open();

        assert_eq!(columns(&bench), USUAL);
        assert_eq!(arranging(&bench).width, ColumnWidth::Usual);
    }
}

#[test]
fn two_moves_one_after_the_other_add_up_before_the_settings_are_read_again() {
    let mut bench = Bench::beside(&empty()).open();

    let [_, down, ..] = row(&bench, DashboardCard::Print).deeds;
    let ticket = bench.session.press(NOW, &down.action, None).unwrap();
    let frame: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    bench
        .session
        .received(
            NOW,
            &json!({"jsonrpc": "2.0", "id": frame["id"], "result": {}}).to_string(),
        )
        .unwrap();

    assert!(matches!(ticket.outcome(), Some(Ok(_))));
    assert!(bench.session.take_changes().is_about(Topic::Settings));
    assert_eq!(
        columns(&bench)[0],
        ["camera", "print", "extrude-and-tune", "outputs", "lights"]
    );
}

#[test]
fn nothing_is_arranged_before_the_settings_are_read() {
    let mut bench = Bench::beside(&empty());

    assert!(arranging(&bench).refused.is_some());

    bench = bench.open();

    assert_eq!(arranging(&bench).refused, None);
}

#[test]
fn what_is_checked_is_chosen_in_one_app_for_the_editor_of_every_other() {
    let database = database(json!({"tiller_settings": {"checks": {
        "switched_off": {"from_a_newer_app": true},
        "own": {"colour": {"from_a_newer_app": 5}}
    }}}));
    let mut here = Bench::beside(&database).open();

    let filament = |bench: &Bench| {
        CheckRow::all(&bench.session)
            .into_iter()
            .find(|row| row.title == "Too much filament")
            .unwrap()
    };

    assert!(filament(&here).is_on);

    here.press(&filament(&here).press).unwrap();

    let there = Bench::beside(&database).open();

    assert!(!filament(&there).is_on);
    assert_eq!(
        CheckRow::all(&there.session)
            .iter()
            .filter(|row| !row.is_on)
            .count(),
        1
    );

    here.press(&filament(&here).press).unwrap();

    assert!(filament(&here).is_on);
    assert_eq!(
        database.borrow()["tiller_settings"]["checks"],
        json!({
            "switched_off": {"from_a_newer_app": true},
            "own": {"colour": {"from_a_newer_app": 5}}
        })
    );
}

#[test]
fn a_test_of_ones_own_is_kept_once_for_each_kind_and_deleted_again() {
    let database = empty();
    let mut bench = Bench::beside(&database).open();
    let mut form = OwnTestForm::default();

    let titles = |bench: &Bench| {
        OwnTestRow::all(&bench.session)
            .into_iter()
            .map(|row| row.title)
            .collect::<Vec<_>>()
    };

    form.type_text("hot".to_owned());

    assert_eq!(form.problem(&bench.session), None);
    assert_eq!(form.enter(&bench.session), None);
    assert_eq!(
        form.problem(&bench.session).as_deref(),
        Some("Not a number")
    );

    for highest in ["260", "250,5"] {
        form.type_text(highest.to_owned());

        let action = form.enter(&bench.session).unwrap();

        bench.press(&action).unwrap();
    }

    form.choose(OwnTestKind::Never);
    form.type_text(" save_config ".to_owned());

    let action = form.enter(&bench.session).unwrap();

    bench.press(&action).unwrap();

    assert_eq!(
        titles(&bench),
        ["Never SAVE_CONFIG", "Nozzle at most 250.5 °C"]
    );

    form.type_text("G28 X".to_owned());

    assert_eq!(form.enter(&bench.session), None);

    let first = OwnTestRow::all(&bench.session).remove(0);

    bench.press(&first.deletion).unwrap();

    assert_eq!(titles(&bench), ["Nozzle at most 250.5 °C"]);
    assert!(bench.press(&first.deletion).is_err());
}

const TEMPERATURES_FIRST: &str = r#"{"columns":[["temperatures","print","a-card-of-tomorrow"]]}"#;

fn first_of_the_first_column(bench: &Bench) -> DashboardCard {
    ShownDashboard::of(&bench.session).first[0]
}

fn laid_out(columns: &Value) -> Database {
    let kept = empty();

    kept.borrow_mut()[OURS] = json!({"dashboard": {"columns": columns}});
    kept
}

#[test]
fn a_dashboard_is_drawn_as_last_seen_and_nothing_is_written_from_it() {
    let kept = empty();
    let mut bench = Bench::remembering(&kept, TEMPERATURES_FIRST);

    assert_eq!(
        first_of_the_first_column(&bench),
        DashboardCard::Temperatures
    );

    bench.session.opened(NOW);

    let hide = arrange(DashboardDeed::Hide(DashboardCard::Moves));

    assert!(!bench.session.offer(&hide).is_offered());
    assert!(bench.session.press(NOW, &hide, None).is_err());
    assert_eq!(
        first_of_the_first_column(&bench),
        DashboardCard::Temperatures
    );
    assert_eq!(
        bench.session.settings().dashboard_as_seen(),
        Some(TEMPERATURES_FIRST.to_owned())
    );
}

#[test]
fn a_dashboard_changed_elsewhere_follows_once_it_is_read_and_the_usual_one_is_not_remembered() {
    let changed = laid_out(&json!([["moves", "print"]]));
    let bench = Bench::remembering(&changed, TEMPERATURES_FIRST).open();

    assert_eq!(first_of_the_first_column(&bench), DashboardCard::Moves);
    assert!(
        bench
            .session
            .settings()
            .dashboard_as_seen()
            .unwrap()
            .contains("moves")
    );

    let untouched = Bench::remembering(&empty(), TEMPERATURES_FIRST).open();

    assert_eq!(first_of_the_first_column(&untouched), DashboardCard::Print);
    assert_eq!(untouched.session.settings().dashboard_as_seen(), None);
}

#[test]
fn a_dashboard_that_cannot_be_read_from_the_server_stays_as_last_seen() {
    let mut bench = Bench::remembering(&empty(), TEMPERATURES_FIRST);

    bench.is_unreadable = true;

    let bench = bench.open();

    assert!(bench.session.settings().problem().is_some());
    assert_eq!(
        first_of_the_first_column(&bench),
        DashboardCard::Temperatures
    );
}

#[test]
fn what_cannot_be_read_from_memory_is_nothing_remembered() {
    for memory in ["", "no layout", "7", r#"{"columns": 7}"#] {
        let bench = Bench::remembering(&empty(), memory);

        assert_eq!(first_of_the_first_column(&bench), DashboardCard::Print);
        assert_eq!(bench.session.settings().dashboard_as_seen(), None);
    }
}

#[test]
fn a_theme_changed_while_a_reading_is_under_way_is_read_after_it() {
    let kept = empty();
    let mut bench = Bench::beside(&kept).open();
    let mut look = Look::default();

    bench.session.read_settings();

    let asked: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();
    let mut before_the_change = bench.answer("server.database.get_item", &asked["params"]);

    before_the_change["jsonrpc"] = json!("2.0");
    before_the_change["id"] = asked["id"].clone();
    kept.borrow_mut()[OURS] = json!({"theme": "nord", "themes": {"nord": nord()}});

    bench.session.read_settings();
    bench
        .session
        .received(NOW, &before_the_change.to_string())
        .unwrap();
    bench.converse();

    assert!(look.follow(bench.session.settings()));
    assert_eq!(look.theme(true), nord());
}

#[test]
fn a_change_that_is_told_is_read_at_once() {
    let kept = empty();
    let mut bench = Bench::beside(&kept).open();
    let mut look = Look::default();

    kept.borrow_mut()[OURS] = json!({"theme": "nord", "themes": {"nord": nord()}});
    bench.is_told(OURS);
    bench.converse();

    assert_eq!(bench.readings_of(OURS), 1);
    assert!(bench.session.take_changes().is_about(Topic::Settings));
    assert!(look.follow(bench.session.settings()));
    assert_eq!(look.theme(true), nord());
}

#[test]
fn many_changes_told_at_once_are_read_in_one_reading_and_one_after_it() {
    let kept = empty();
    let mut bench = Bench::beside(&kept).open();

    for _ in 0..5 {
        bench.is_told(OURS);
    }

    bench.converse();

    assert_eq!(bench.readings_of(OURS), 2);
    assert_eq!(bench.writes(), 0);
}

#[test]
fn an_app_that_does_not_read_the_settings_pays_a_told_change_no_heed() {
    let kept = empty();
    let mut bench = Bench::reading(&kept, false).open();

    bench.is_told(OURS);
    bench.is_told("tiller_prices");
    bench.converse();

    assert_eq!(bench.asked.len(), 0);
}

#[test]
fn a_second_press_stands_when_the_first_is_told_back_before_it_is_read_again() {
    let database = empty();
    let mut bench = Bench::beside(&database).open();
    let first = arrange(DashboardDeed::Hide(DashboardCard::Lights));

    let offer = bench.session.offer(&first);

    bench.session.press(NOW, &first, offer.question()).unwrap();

    let write: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();
    let mut written = bench.answer(POST, &write["params"]);

    written["jsonrpc"] = json!("2.0");
    written["id"] = write["id"].clone();
    bench.is_told(OURS);
    bench.session.received(NOW, &written.to_string()).unwrap();

    assert!(row(&bench, DashboardCard::Lights).is_hidden);

    bench
        .press(&arrange(DashboardDeed::Hide(DashboardCard::Macros)))
        .unwrap();

    assert_eq!(
        database.borrow()[OURS]["dashboard"]["hidden"],
        json!({"lights": true, "macros": true})
    );
    assert!(row(&bench, DashboardCard::Lights).is_hidden);
    assert!(row(&bench, DashboardCard::Macros).is_hidden);
}

#[test]
fn a_preset_kept_and_deleted_at_once_waits_for_the_first_answer_and_stays_gone() {
    let kept = database(json!({OURS: {"presets": {"pla": pla()}}}));
    let mut bench = Bench::beside(&kept).open();

    let row = PresetRow::all(&bench.session).remove(0);
    let mut form = PresetForm::of(&bench.session, &row.id, &row.preset);

    form.type_name("PETG".to_owned());

    let keep = form.enter(&bench.session).unwrap();
    let delete = row.deletion;
    let question = bench.session.offer(&delete).question().cloned().unwrap();

    let kept_ticket = bench.session.press(NOW, &keep, None).unwrap();
    let deleted_ticket = bench.session.press(NOW, &delete, Some(&question)).unwrap();

    let first: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert_eq!(first["method"], POST);
    assert_eq!(bench.session.next_frame(), None);

    let theme = SettingsDeed::KeepTheme {
        id: None,
        theme: nord(),
    }
    .action();
    let theme_ticket = bench.session.press(NOW, &theme, None).unwrap();
    let stop_ticket = bench
        .session
        .press(NOW, &Action::EmergencyStop, None)
        .unwrap();

    let urgent: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();
    let beside: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert_eq!(urgent["method"], "printer.emergency_stop");
    assert_eq!(beside["method"], POST);
    assert_eq!(beside["params"]["key"], json!(["themes", "nord"]));
    assert_eq!(bench.session.next_frame(), None);

    let mut answered = bench.answer(POST, &first["params"]);

    answered["jsonrpc"] = json!("2.0");
    answered["id"] = first["id"].clone();
    bench.session.received(NOW, &answered.to_string()).unwrap();

    let second: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert_eq!(second["method"], "server.database.delete_item");
    assert!(matches!(kept_ticket.outcome(), Some(Ok(_))));
    assert!(deleted_ticket.is_waiting());

    for frame in [urgent, beside, second] {
        let mut reply = bench.answer(frame["method"].as_str().unwrap(), &frame["params"]);

        reply["jsonrpc"] = json!("2.0");
        reply["id"] = frame["id"].clone();
        bench.session.received(NOW, &reply.to_string()).unwrap();
    }

    bench.converse();

    assert!(matches!(deleted_ticket.outcome(), Some(Ok(_))));
    assert!(matches!(theme_ticket.outcome(), Some(Ok(_))));
    assert!(stop_ticket.outcome().is_some());
    assert_eq!(bench.presets(), []);
    assert_eq!(kept.borrow()[OURS]["presets"], json!({}));
}

#[test]
fn a_refused_setting_change_is_told_and_a_deletion_behind_it_still_runs() {
    let kept = database(json!({OURS: {"presets": {"pla": pla()}}}));
    let mut bench = Bench::beside(&kept).open();

    let row = PresetRow::all(&bench.session).remove(0);
    let mut form = PresetForm::of(&bench.session, &row.id, &row.preset);

    form.type_name("PETG".to_owned());

    let keep = form.enter(&bench.session).unwrap();
    let delete = row.deletion;
    let question = bench.session.offer(&delete).question().cloned().unwrap();

    let kept_ticket = bench.session.press(NOW, &keep, None).unwrap();
    let deleted_ticket = bench.session.press(NOW, &delete, Some(&question)).unwrap();

    let first: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert_eq!(first["method"], POST);
    assert_eq!(bench.session.next_frame(), None);

    let refused = json!({
        "jsonrpc": "2.0",
        "id": first["id"],
        "error": {"code": 500, "message": "The disk is full"}
    });

    bench.session.received(NOW, &refused.to_string()).unwrap();

    let changes = bench.session.take_changes();
    let second: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert!(matches!(
        kept_ticket.outcome(),
        Some(Err(CallError::Refused(problem))) if problem.message == "The disk is full"
    ));
    assert!(
        changes
            .answers
            .iter()
            .any(|answer| answer.call == kept_ticket.id() && answer.problem.is_some())
    );
    assert_eq!(second["method"], "server.database.delete_item");

    let mut reply = bench.answer("server.database.delete_item", &second["params"]);

    reply["jsonrpc"] = json!("2.0");
    reply["id"] = second["id"].clone();
    bench.session.received(NOW, &reply.to_string()).unwrap();
    bench.converse();

    assert!(matches!(deleted_ticket.outcome(), Some(Ok(_))));
    assert_eq!(bench.presets(), []);
    assert_eq!(kept.borrow()[OURS]["presets"], json!({}));
}

#[test]
fn a_setting_press_waiting_when_the_link_drops_is_lost_and_never_sent_again() {
    let kept = database(json!({OURS: {"presets": {"pla": pla()}}}));
    let mut bench = Bench::beside(&kept).open();

    let row = PresetRow::all(&bench.session).remove(0);
    let mut form = PresetForm::of(&bench.session, &row.id, &row.preset);

    form.type_name("PETG".to_owned());

    let keep = form.enter(&bench.session).unwrap();
    let delete = row.deletion;
    let question = bench.session.offer(&delete).question().cloned().unwrap();

    let kept_ticket = bench.session.press(NOW, &keep, None).unwrap();
    let deleted_ticket = bench.session.press(NOW, &delete, Some(&question)).unwrap();

    assert!(bench.session.next_frame().is_some());
    assert_eq!(bench.session.next_frame(), None);

    bench.session.closed();

    assert!(matches!(kept_ticket.outcome(), Some(Err(CallError::Lost))));
    assert!(matches!(
        deleted_ticket.outcome(),
        Some(Err(CallError::Lost))
    ));

    bench.asked.clear();
    bench.session.opened(NOW);
    bench.converse();

    assert!(
        !bench
            .asked
            .iter()
            .any(|(method, _)| method == POST || method == "server.database.delete_item")
    );
    assert_eq!(bench.presets().len(), 1);
}

#[test]
fn a_theme_deleted_before_picking_it_for_all_refuses_the_waiting_pick() {
    let kept = database(json!({OURS: {"themes": {"nord": nord()}}}));
    let mut bench = Bench::beside(&kept).open();

    let delete = bench.theme("nord").deletion.unwrap();
    let question = bench.session.offer(&delete).question().cloned().unwrap();
    let pick = SettingsDeed::ThemeForAll {
        id: "nord".to_owned(),
        name: "Nord".to_owned(),
    }
    .action();

    let deleted = bench.session.press(NOW, &delete, Some(&question)).unwrap();
    let picked = bench.session.press(NOW, &pick, None).unwrap();

    let first: Value = serde_json::from_str(&bench.session.next_frame().unwrap()).unwrap();

    assert_eq!(first["method"], "server.database.delete_item");
    assert_eq!(bench.session.next_frame(), None);

    let mut reply = bench.answer("server.database.delete_item", &first["params"]);

    reply["jsonrpc"] = json!("2.0");
    reply["id"] = first["id"].clone();
    bench.session.received(NOW, &reply.to_string()).unwrap();
    bench.converse();

    assert!(matches!(deleted.outcome(), Some(Ok(_))));
    assert!(matches!(picked.outcome(), Some(Err(CallError::Refused(_)))));
    assert_eq!(bench.writes(), 0);
}
