use std::iter;

use serde_json::{Value, json};
use tiller_client::{
    Degrees, Look, OfferedPreset, OwnTestForm, PresetForm, PresetRow, Session, SessionOptions,
    SettingsDeed, ShownTemperature, ShownThemes, ThemeChoice, ThemeRow, UnitChoice,
};
use tiller_protocol::{Request, calls::server::ClientKind};
use tiller_theme::{Colour, Theme, Token, default_theme};

use super::{
    checks::{follow_the_checks, follow_the_tests, turn},
    desk::FormDesk,
    presets::follow_what_is_offered,
    themes::{follow_the_themes, pick, take_in},
    units::why_nothing_is_kept,
    *,
};
use crate::{
    appearance::Appearance,
    browser::since_the_epoch,
    controls::Controls,
    link::{Feed, Link},
    pages::dashboard::follow_the_presets,
};

const SCRIPT: &str = "printer.gcode.script";
const POST: &str = "server.database.post_item";

struct Printer {
    _owner: Owner,
    database: StoredValue<Value>,
    is_full: StoredValue<bool>,
}

#[derive(Clone, Copy)]
struct App {
    link: Link,
    controls: Controls,
    appearance: Appearance,
    goes_dark: WriteSignal<bool>,
    database: StoredValue<Value>,
    is_full: StoredValue<bool>,
}

impl Printer {
    fn keeping(database: Value) -> Self {
        let owner = Owner::new();

        owner.set();

        Self {
            _owner: owner,
            database: StoredValue::new(database),
            is_full: StoredValue::new(false),
        }
    }

    fn app(&self) -> App {
        let mut options = SessionOptions::new("test", "1", ClientKind::Web);

        options.reads_the_settings = true;

        let link = Link::over(Session::new(options));
        let (is_dark_around, goes_dark) = signal(true);

        let app = App {
            link,
            controls: Controls::new(link),
            appearance: Appearance::over(link, Look::default(), is_dark_around),
            goes_dark,
            database: self.database,
            is_full: self.is_full,
        };

        link.change(|session| session.opened(since_the_epoch()));
        app.answer_everything();
        app
    }
}

impl App {
    fn looks_again(self) {
        self.link.check_now();
        self.answer_everything();
    }

    fn answer_everything(self) -> Vec<(String, Value)> {
        let mut asked = Vec::new();

        while let Some(frame) = self.link.change(Session::next_frame) {
            let request: Request = serde_json::from_str(&frame).unwrap();
            let sent: Value = serde_json::from_str(&frame).unwrap();
            let params = sent["params"].clone();

            let mut answer = self.answer(&request.method, &params);

            answer["jsonrpc"] = json!("2.0");
            answer["id"] = sent["id"].clone();

            asked.push((request.method, params));
            self.hear(&answer);
        }

        asked
    }

    fn answer(self, method: &str, params: &Value) -> Value {
        let status = json!({
            "extruder": {"temperature": 25.0, "target": 0.0},
            "heater_bed": {"temperature": 24.0, "target": 0.0}
        });
        let path = || {
            let key = params["key"].as_array().cloned().unwrap_or_default();

            iter::once(params["namespace"].clone())
                .chain(key)
                .map(|part| part.as_str().unwrap().to_owned())
        };

        match method {
            "server.info" => json!({"result": {
                "klippy_connected": true, "klippy_state": "ready", "components": ["database"],
                "moonraker_version": "v0.9.3"
            }}),
            "printer.info" => json!({"result": {"state": "ready", "state_message": ""}}),

            "printer.objects.list" => {
                json!({"result": {"objects": ["extruder", "heater_bed"]}})
            }

            "printer.objects.subscribe" => {
                json!({"result": {"eventtime": 1.0, "status": status}})
            }

            "server.database.get_item" => {
                let kept = self.database.with_value(|kept| {
                    path().fold(kept.clone(), |place, part| place[part.as_str()].clone())
                });

                if kept.is_null() {
                    return json!({"error": {"code": -32601, "message": "Not found"}});
                }

                json!({"result": {
                    "namespace": params["namespace"], "key": params["key"], "value": kept
                }})
            }

            POST if self.is_full.get_value() => {
                json!({"error": {"code": 500, "message": "No space left on device"}})
            }

            POST => {
                self.database.update_value(|kept| {
                    let place = path().fold(kept, |place, part| &mut place[part.as_str()]);

                    *place = params["value"].clone();
                });
                json!({"result": {}})
            }

            "server.database.delete_item" => {
                self.database.update_value(|kept| {
                    let place = path().fold(kept, |place, part| &mut place[part.as_str()]);

                    *place = Value::Null;
                });
                json!({"result": {}})
            }

            _ => json!({"result": "ok"}),
        }
    }

    fn hear(self, message: &Value) {
        self.link.change(|session| {
            session
                .received(since_the_epoch(), &message.to_string())
                .unwrap();
        });
    }

    fn themes(self) -> Memo<ShownThemes> {
        follow_the_themes(self.link, self.appearance)
    }

    fn theme(self, name: &str) -> ThemeRow {
        let mut rows = self.themes().get_untracked().rows.into_iter();

        rows.find(|row| row.name == name).unwrap()
    }

    fn picks(self, name: &str) {
        pick(self.link, self.appearance, self.controls, &self.theme(name));
        self.answer_everything();
        untrack(|| self.appearance.take_the_news());
    }
}

fn nord() -> Theme {
    let mut theme = Theme {
        name: "Nord".to_owned(),
        ..default_theme()
    };

    theme.palette.paint(Token::Accent, Colour::hex(0x0088_c0d0));
    theme
}

#[test]
fn a_theme_imported_here_is_offered_in_the_next_app_and_dresses_it_once_it_is_the_printers() {
    let printer = Printer::keeping(json!({}));
    let (phone, computer) = (printer.app(), printer.app());
    let offered = computer.themes();
    let accent = |app: App| untrack(|| app.appearance.css()).contains("--accent:#88c0d0");

    take_in(phone.link, &nord().to_toml().unwrap());
    phone.answer_everything();

    assert!(
        !offered
            .get_untracked()
            .rows
            .iter()
            .any(|row| row.name == "Nord")
    );

    computer.looks_again();

    assert!(
        offered
            .get_untracked()
            .rows
            .iter()
            .any(|row| row.name == "Nord")
    );

    computer.picks("Nord");

    assert!(accent(computer));
    assert!(!accent(phone));

    phone.looks_again();
    untrack(|| phone.appearance.take_the_news());

    assert!(accent(phone));
}

#[test]
fn a_theme_picked_for_this_browser_alone_is_sent_nowhere_and_follows_the_light_if_told_to() {
    let printer = Printer::keeping(json!({}));
    let app = printer.app();
    let scheme = || {
        let css = untrack(|| app.appearance.css());

        css.contains("color-scheme:dark")
    };

    app.appearance.choose(ThemeChoice::One);
    app.picks("Fjord");

    assert_eq!(printer.database.get_value(), json!({}));
    assert!(app.theme("Fjord").is_picked);

    app.appearance.choose(ThemeChoice::System);

    assert!(scheme());

    app.goes_dark.set(false);

    assert!(!scheme());
    assert_eq!(printer.database.get_value(), json!({}));
}

#[test]
fn a_file_that_is_no_theme_is_told_and_changes_nothing() {
    let printer = Printer::keeping(json!({}));
    let app = printer.app();
    let before = app.themes().get_untracked();

    take_in(app.link, "");
    take_in(app.link, "<html>");

    assert_eq!(app.answer_everything(), []);
    assert_eq!(app.themes().get_untracked(), before);
}

#[test]
fn a_preset_made_in_one_app_is_a_button_in_the_other_and_heats_from_there() {
    let printer = Printer::keeping(json!({}));
    let (phone, computer) = (printer.app(), printer.app());
    let desk = FormDesk::<PresetForm>::new(phone.link);
    let buttons = follow_the_presets(computer.link);

    desk.open(PresetForm::new);
    desk.save(PresetForm::enter);

    assert_eq!(phone.answer_everything(), []);
    assert!(desk.form.with_untracked(Option::is_some));

    desk.change(|form| form.type_name("PLA".to_owned()));
    desk.change(|form| form.type_target(0, "210".to_owned()));
    desk.change(|form| form.type_target(1, "60".to_owned()));
    printer.is_full.set_value(true);
    desk.save(PresetForm::enter);
    phone.answer_everything();
    desk.close_once_kept();

    assert!(desk.form.with_untracked(Option::is_some));

    printer.is_full.set_value(false);
    desk.save(PresetForm::enter);
    phone.answer_everything();
    desk.close_once_kept();

    assert!(desk.form.with_untracked(Option::is_none));
    assert_eq!(buttons.get_untracked(), []);

    computer.looks_again();

    let PresetRow { name, press, .. } = buttons.get_untracked().remove(0);

    assert_eq!(name, "PLA");

    computer.link.press(&press);

    let asked = computer.answer_everything();

    assert_eq!(asked[0].0, SCRIPT);
    assert_eq!(
        asked[0].1["script"],
        "SET_HEATER_TEMPERATURE HEATER=extruder TARGET=210\n\
         SET_HEATER_TEMPERATURE HEATER=heater_bed TARGET=60"
    );
}

#[test]
fn the_presets_of_mainsail_are_offered_and_only_read() {
    let theirs = json!({"presets": {"presets": {"1": {
        "name": "PETG", "gcode": "",
        "values": {"extruder": {"bool": true, "type": "heater", "value": 240}}
    }}}});
    let printer = Printer::keeping(json!({"mainsail": theirs}));
    let app = printer.app();
    let offered = follow_what_is_offered(app.link);

    assert_eq!(offered.get_untracked(), []);

    app.link.look_for_presets_elsewhere();
    app.answer_everything();

    let all = OfferedPreset::take_all(&offered.get_untracked());
    let one = offered.get_untracked().remove(0);

    assert_eq!((one.name.as_str(), all), ("PETG", None));

    app.link.press(&one.press);
    app.answer_everything();

    assert_eq!(offered.get_untracked(), []);
    assert_eq!(follow_the_presets(app.link).get_untracked()[0].name, "PETG");
    assert_eq!(printer.database.get_value()["mainsail"], theirs);
}

#[test]
fn a_unit_changed_elsewhere_is_shown_at_once_and_a_reading_that_changes_nothing_draws_nothing() {
    let printer = Printer::keeping(json!({}));
    let (phone, computer) = (printer.app(), printer.app());
    let nozzle = computer
        .link
        .follow(Feed::Object("extruder".to_owned()), |session| {
            ShownTemperature::of(session, "extruder").temperature
        });
    let drawn = StoredValue::new(0);
    let watched = Memo::new(move |_| {
        drawn.update_value(|drawn| *drawn += 1);
        (
            computer.themes().get(),
            follow_the_presets(computer.link).get(),
            computer.link.units().get(),
            why_nothing_is_kept(computer.link).get(),
        )
    });

    assert_eq!(nozzle.get_untracked(), "25.0 °C");

    let before = watched.get_untracked();

    computer.looks_again();
    computer.hear(&json!({
        "jsonrpc": "2.0",
        "method": "notify_status_update",
        "params": [{"extruder": {"temperature": 26.0}}, 2.0]
    }));

    assert_eq!(watched.get_untracked(), before);
    assert_eq!(drawn.get_value(), 1);

    let fahrenheit = SettingsDeed::Measure(UnitChoice::Degrees(Degrees::Fahrenheit));

    phone.link.press(&fahrenheit.action());
    phone.answer_everything();
    computer.looks_again();

    assert_eq!(nozzle.get_untracked(), "78.8 °F");
    assert_eq!(watched.get_untracked().2.degrees, Degrees::Fahrenheit);

    computer.link.change(Session::closed);

    assert!(watched.get_untracked().3.is_some());
}

#[test]
fn a_check_is_switched_off_and_a_test_of_ones_own_kept_and_deleted() {
    let printer = Printer::keeping(json!({}));
    let app = printer.app();
    let check = follow_the_checks(app.link).get_untracked()[0].check;

    let is_on = move || {
        follow_the_checks(app.link)
            .get_untracked()
            .into_iter()
            .find(|row| row.check == check)
            .unwrap()
            .is_on
    };
    let desk = FormDesk::<OwnTestForm>::new(app.link);
    let titles = move || -> Vec<_> {
        follow_the_tests(app.link)
            .get_untracked()
            .into_iter()
            .map(|row| row.title)
            .collect()
    };

    assert!(is_on());
    assert!(turn(app.link, check, true).is_none());

    turn(app.link, check, false);
    app.answer_everything();

    assert!(!is_on());

    desk.open(|_| OwnTestForm::default());
    desk.save(OwnTestForm::enter);

    assert!(desk.problem(OwnTestForm::problem).get_untracked().is_some());

    desk.change(|form| form.type_text("250".to_owned()));
    desk.save(OwnTestForm::enter);
    app.answer_everything();

    let kept = titles();

    assert_eq!(kept.len(), 1);
    assert!(kept[0].contains("250"), "{kept:?}");

    let deletion = follow_the_tests(app.link).get_untracked()[0]
        .deletion
        .clone();

    app.controls.press(&deletion, RwSignal::new(None));
    app.controls.answer_yes();
    app.answer_everything();

    assert_eq!(titles(), Vec::<String>::new());
}
