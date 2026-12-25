use std::fmt::Write as _;

use tiller_mobile::{
    Pressed, PrinterAction, PrinterArea, PrinterCameraDeed, PrinterConnection, PrinterCredential,
    PrinterPresetText, PrinterSpan, PrinterThemeForm, PrinterThemeText, PrinterUserForm,
    PrinterUserText, PrinterUsersForm, ShownButton, ShownCameraKnob, ShownCameraLine,
    ShownCameraSetup,
};

use crate::bench::{Bench, Kind, Phone};

const FILE: &str = "short.gcode";
const USER: &str = "anna";
const PASSWORD: &str = "a long enough password";
const NEWER_PASSWORD: &str = "another long password";
const OTHER_USER: &str = "bert";

fn agree(printer: &PrinterConnection, action: &PrinterAction) -> Pressed {
    let mut agreed = None;

    loop {
        match printer.press(action.clone(), agreed).unwrap() {
            Pressed::Asks { question } => agreed = Some(question),
            pressed => return pressed,
        }
    }
}

fn press(printer: &PrinterConnection, button: &ShownButton) {
    assert_eq!(button.refused, None, "{}", button.label);
    assert_eq!(agree(printer, &button.action), Pressed::Sent);
}

fn setup(printer: &PrinterConnection) -> Option<ShownCameraSetup> {
    printer.camera_settings()?.setup
}

fn line(setup: &ShownCameraSetup, setting: &str) -> ShownCameraLine {
    setup
        .first
        .iter()
        .chain(setup.folds.iter().flat_map(|fold| &fold.settings))
        .find(|line| line.setting == setting)
        .unwrap()
        .clone()
}

fn turned_a_quarter(line: &ShownCameraLine) -> u32 {
    let (ShownCameraKnob::Choice { options }
    | ShownCameraKnob::Menu { options }
    | ShownCameraKnob::Rows { options }) = &line.knob
    else {
        panic!("{:?}", line.knob);
    };
    let chosen = options.iter().position(|option| option.is_chosen).unwrap();

    u32::try_from((chosen + 1) % options.len()).unwrap()
}

#[test]
fn the_settings_of_a_camera_are_changed_and_kept() {
    let bench = Bench::of(Kind {
        has_a_computer: true,
        ..Kind::default()
    });
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.read_cameras();
    phone.sees_in_time(&bench, "the test picture on offer", |printer| {
        printer.cameras().test_picture.is_some()
    });
    press(printer, &printer.cameras().test_picture.unwrap().button);
    phone.sees_in_time(&bench, "the camera", |printer| {
        !printer.cameras().cameras.is_empty()
    });

    assert_eq!(printer.camera_settings(), None);

    let camera = printer.cameras().cameras.remove(0);

    printer.open_camera_settings(camera.id);
    phone.sees_in_time(&bench, "its settings", |printer| setup(printer).is_some());

    let before = setup(printer).unwrap();
    let option = turned_a_quarter(&line(&before, "rotation"));

    assert!(!before.is_changed);

    for deed in [
        PrinterCameraDeed::Name {
            name: "Nozzle".to_owned(),
        },
        PrinterCameraDeed::Choose {
            setting: "rotation".to_owned(),
            option,
        },
    ] {
        agree(printer, &PrinterAction::Camera { deed });
    }

    let changed = setup(printer).unwrap();

    assert!(changed.is_changed);
    assert_eq!(
        line(&changed, "name").knob,
        ShownCameraKnob::Text {
            value: "Nozzle".to_owned()
        }
    );

    press(printer, &changed.keep);
    phone.sees_in_time(&bench, "the kept settings", |printer| {
        printer
            .cameras()
            .cameras
            .first()
            .is_some_and(|camera| camera.name == "Nozzle" && camera.rotation_degrees != 0)
            && setup(printer).is_some_and(|setup| !setup.is_changed)
    });

    let unknown = PrinterCameraDeed::Turn {
        setting: "no_such_setting".to_owned(),
        is_on: true,
    };

    assert!(
        printer
            .press(PrinterAction::Camera { deed: unknown }, None)
            .is_err()
    );

    printer.close_camera_settings();

    assert_eq!(printer.camera_settings(), None);
}

#[test]
fn a_preset_is_made_changed_and_removed() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;
    let kept = |printer: &PrinterConnection, name: &str| {
        printer
            .settings()
            .presets
            .into_iter()
            .find(|preset| preset.name == name)
    };

    phone.sees_in_time(&bench, "that a preset can be made", |printer| {
        printer.settings().new_preset.refused.is_none()
    });

    let form = printer.new_preset();
    let heater = PrinterPresetText::Heater { heater: 0 };

    form.type_text(PrinterPresetText::Name, "Test PLA".to_owned());
    form.type_text(heater, "warm".to_owned());

    assert_eq!(form.save(), None);
    assert!(form.shown().heaters[0].problem.is_some());
    assert_eq!(form.text(heater), "warm");

    form.type_text(heater, "210".to_owned());

    assert_eq!(form.save(), Some(Pressed::Sent));

    phone.sees_in_time(&bench, "the preset", |printer| {
        form.shown().is_kept && kept(printer, "Test PLA").is_some()
    });

    let made = kept(printer, "Test PLA").unwrap();
    let change = printer.change_preset(made.id).unwrap();

    assert_eq!(change.text(PrinterPresetText::Name), "Test PLA");
    assert_eq!(change.text(heater), "210");

    change.type_text(PrinterPresetText::Name, "Test PETG".to_owned());

    assert_eq!(change.save(), Some(Pressed::Sent));

    phone.sees_in_time(&bench, "the new name", |printer| {
        kept(printer, "Test PETG").is_some() && kept(printer, "Test PLA").is_none()
    });

    press(printer, &kept(printer, "Test PETG").unwrap().delete);
    phone.sees_in_time(&bench, "the preset gone", |printer| {
        kept(printer, "Test PETG").is_none()
    });
}

#[test]
fn a_preset_kept_and_deleted_at_once_stays_gone() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;
    let kept = |printer: &PrinterConnection, name: &str| {
        printer
            .settings()
            .presets
            .into_iter()
            .find(|preset| preset.name == name)
    };

    phone.sees_in_time(&bench, "that a preset can be made", |printer| {
        printer.settings().new_preset.refused.is_none()
    });

    let heater = PrinterPresetText::Heater { heater: 0 };

    for name in ["Test ABS", "Test PLA"] {
        let form = printer.new_preset();

        form.type_text(PrinterPresetText::Name, name.to_owned());
        form.type_text(heater, "210".to_owned());

        assert_eq!(form.save(), Some(Pressed::Sent));

        phone.sees_in_time(&bench, "the preset", |printer| {
            form.shown().is_kept && kept(printer, name).is_some()
        });
    }

    let made = kept(printer, "Test PLA").unwrap();
    let change = printer.change_preset(made.id).unwrap();

    change.type_text(PrinterPresetText::Name, "Test PETG".to_owned());

    assert_eq!(change.save(), Some(Pressed::Sent));
    assert_eq!(agree(printer, &made.delete.action), Pressed::Sent);

    phone.sees_in_time(&bench, "the preset gone", |printer| {
        kept(printer, "Test PLA").is_none() && kept(printer, "Test PETG").is_none()
    });

    let stored = bench.get("/server/database/item?namespace=tiller_settings");

    assert!(stored.contains("Test ABS"), "{stored}");
    assert!(!stored.contains("Test PETG"), "{stored}");
    assert!(!stored.contains("Test PLA"), "{stored}");
    assert_eq!(printer.notices(), Vec::new());
}

fn colour_of(form: &PrinterThemeForm, group: usize, colour: usize) -> PrinterThemeText {
    form.shown().groups[group].colours[colour].slot
}

#[test]
fn a_theme_is_copied_changed_kept_and_refused_where_the_stop_would_hide() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;
    let kept = |printer: &PrinterConnection, name: &str| {
        printer
            .settings()
            .themes
            .into_iter()
            .find(|theme| theme.name == name)
    };

    phone.sees_in_time(&bench, "the settings", |printer| {
        printer.settings().refused.is_none()
    });

    let built_in = printer.settings().themes.remove(0);

    assert_eq!(built_in.change_label, None);
    assert!(printer.change_theme(built_in.id.clone()).is_none());

    let copy = printer.copy_theme(built_in.id).unwrap();

    copy.type_text(PrinterThemeText::Name, "Workshop".to_owned());

    assert_eq!(copy.save(), Some(Pressed::Sent));

    phone.sees_in_time(&bench, "the theme", |printer| {
        copy.shown().is_kept && kept(printer, "Workshop").is_some()
    });

    let made = kept(printer, "Workshop").unwrap();
    let change = printer.change_theme(made.id).unwrap();
    let danger = colour_of(&change, 2, 2);

    let was = change.text(danger);

    for surface in 0..change.shown().groups[0].colours.len() {
        change.type_text(colour_of(&change, 0, surface), "#101010".to_owned());
    }

    change.type_text(danger, "#101010".to_owned());

    assert_eq!(change.save(), None);
    assert_eq!(
        change.shown().refused.as_deref(),
        Some("The emergency stop could hardly be seen in it")
    );
    assert_eq!(change.text(danger), "#101010");

    change.type_text(danger, "red".to_owned());

    assert_eq!(change.save(), None);
    assert!(change.shown().groups[2].colours[2].problem.is_some());

    change.type_text(danger, was);
    change.choose_scheme(0);

    assert_eq!(change.save(), Some(Pressed::Sent));

    phone.sees_in_time(&bench, "the changed theme", |printer| {
        change.shown().is_kept
            && kept(printer, "Workshop")
                .is_some_and(|theme| theme.tokens.iter().any(|token| token.colour == "#101010"))
    });
}

#[test]
fn the_statistics_and_one_print_are_read() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    bench.write_gcode(FILE, "G28\nM109 S200\nM83\nG1 X10 E50 F6000\nG1 X0 E50\n");

    printer.read_history(10);
    phone.sees_in_time(&bench, "the file", |printer| {
        agree(
            printer,
            &PrinterAction::Start {
                file: FILE.to_owned(),
            },
        ) == Pressed::Sent
    });
    phone.sees_in_time(&bench, "the print done", |printer| {
        printer
            .history(0, 10)
            .rows
            .first()
            .is_some_and(|row| !row.is_under_way)
    });

    assert!(
        printer
            .statistics(PrinterSpan::All, f64::NAN, 100.0)
            .is_err()
    );

    printer.read_statistics(PrinterSpan::All);
    phone.sees_in_time(&bench, "the statistics", |printer| {
        let shown = printer.statistics(PrinterSpan::All, 300.0, 100.0).unwrap();

        shown.blank.is_none() && shown.is_whole && shown.none_ended.is_none()
    });

    let statistics = printer.statistics(PrinterSpan::All, 300.0, 100.0).unwrap();

    assert_eq!(statistics.spans.len(), 4);
    assert!(
        statistics
            .figures
            .iter()
            .all(|figure| !figure.value.is_empty())
    );
    assert!(statistics.filament.bars.iter().any(|bar| bar.height > 0.0));
    assert!(
        statistics
            .rankings
            .iter()
            .any(|ranking| ranking.rows.iter().any(|row| row.name == FILE))
    );

    assert_eq!(printer.print_details(), None);

    let id = printer.history(0, 10).rows[0].id.clone();

    printer.open_print(id.clone());
    phone.sees_in_time(&bench, "the print", |printer| {
        printer
            .print_details()
            .is_some_and(|details| details.print.is_some())
    });

    let about = printer.print_details().unwrap().print.unwrap();

    assert_eq!(about.id, id);
    assert_eq!(about.name, FILE);
    assert!(
        about
            .sections
            .iter()
            .any(|section| !section.facts.is_empty())
    );
    assert!(about.again.is_some());
    assert!(about.delete.is_some());

    printer.close_print();

    assert_eq!(printer.print_details(), None);
}

fn signed_in() -> (Bench, Phone) {
    let bench = Bench::of(Kind {
        forces_logins: true,
        ..Kind::default()
    });

    bench.add_user(USER, PASSWORD);

    let phone = bench.phone();

    phone.printer.connect().unwrap();
    phone.hears("the wall", |printer| printer.signing_in().is_asked);
    phone
        .printer
        .sign_in(USER.to_owned(), PASSWORD.to_owned(), None)
        .unwrap();
    phone.hears("a printer that is ready", |printer| {
        printer.standing().headline == "Ready"
    });
    phone.printer.read_users();
    phone.sees_in_time(&bench, "the users", |printer| printer.users().is_some());
    (bench, phone)
}

fn names(printer: &PrinterConnection) -> Vec<String> {
    printer
        .users()
        .into_iter()
        .flat_map(|users| users.rows)
        .map(|row| row.name)
        .collect()
}

fn fill(form: &PrinterUsersForm, first: &str, new: &str) {
    form.type_text(PrinterUserText::First, first.to_owned());
    form.type_text(PrinterUserText::New, new.to_owned());
    form.type_text(PrinterUserText::Again, new.to_owned());
}

fn shown_of_the_users(printer: &PrinterConnection) -> String {
    let mut shown = String::new();

    write!(
        shown,
        "{:?}{:?}{:?}{:?}{:?}{:?}",
        printer.users(),
        printer.api_key().shown(),
        printer.notices(),
        printer.standing(),
        printer.signing_in(),
        printer.console(100),
    )
    .unwrap();
    shown
}

#[test]
fn a_user_is_added_and_removed_and_a_password_changed() {
    let (bench, phone) = signed_in();
    let printer = &phone.printer;
    let add = printer.new_user_form(PrinterUserForm::Add);

    assert_eq!(add.save(), None);
    assert!(add.shown().problem.is_some());

    fill(&add, OTHER_USER, PASSWORD);

    assert_eq!(add.shown().problem, None);
    assert_eq!(add.save(), Some(Pressed::Sent));

    phone.sees_in_time(&bench, "the new user", |printer| {
        add.shown().is_kept && names(printer).iter().any(|name| name == OTHER_USER)
    });

    assert!(!format!("{:?}", add.shown()).contains(PASSWORD));

    let row = printer
        .users()
        .unwrap()
        .rows
        .into_iter()
        .find(|row| row.name == OTHER_USER)
        .unwrap();
    let asked = printer.press(row.remove.action.clone(), None).unwrap();

    assert!(matches!(asked, Pressed::Asks { .. }), "{asked:?}");

    press(printer, &row.remove);
    phone.sees_in_time(&bench, "the user gone", |printer| names(printer) == [USER]);

    let change = printer.new_user_form(PrinterUserForm::Password);

    fill(&change, "not the old password", NEWER_PASSWORD);

    phone.sees_in_time(&bench, "the removal answered", |_| {
        change.save() == Some(Pressed::Sent)
    });

    phone.sees_in_time(&bench, "a refusal", |_| change.shown().problem.is_some());

    assert!(!change.shown().is_kept);
    assert_eq!(change.text(PrinterUserText::New), NEWER_PASSWORD);
    assert!(!format!("{:?}", change.shown()).contains(NEWER_PASSWORD));

    change.type_text(PrinterUserText::First, PASSWORD.to_owned());

    assert_eq!(change.save(), Some(Pressed::Sent));

    phone.sees_in_time(&bench, "the changed password", |_| change.shown().is_kept);
    phone.sees_in_time(&bench, "the notice of it", |printer| {
        format!("{:?}", printer.notices()).contains("Password changed")
    });

    let shown = shown_of_the_users(printer);

    for secret in [PASSWORD, NEWER_PASSWORD] {
        assert!(!shown.contains(secret));
    }
}

#[test]
fn the_api_key_is_shown_hidden_and_renewed() {
    let (bench, phone) = signed_in();
    let printer = &phone.printer;
    let holder = printer.api_key();

    assert_eq!(holder.revealed(), None);
    assert_eq!(holder.show(), Pressed::Sent);

    phone.sees_in_time(&bench, "the key", |_| holder.revealed().is_some());

    let key = holder.revealed().unwrap();

    assert!(holder.shown().is_visible);
    assert!(!format!("{:?}", holder.shown()).contains(&key));
    assert!(!shown_of_the_users(printer).contains(&key));

    holder.hide();

    assert_eq!(holder.revealed(), None);
    assert!(!holder.shown().is_visible);

    holder.show();
    phone.sees_in_time(&bench, "the key again", |_| holder.revealed().is_some());
    printer.disconnect();

    assert_eq!(holder.revealed(), None);

    let by_key = bench.phone_with(PrinterCredential::api_key(key.clone()).unwrap());

    by_key.printer.connect().unwrap();
    by_key.hears("a printer that is ready", |printer| {
        printer.standing().headline == "Ready"
    });
    by_key.printer.read_users();
    by_key.sees_in_time(&bench, "the users", |printer| printer.users().is_some());

    let before = by_key.printer.credential_to_be_kept();
    let renewed = by_key.printer.api_key();

    press(&by_key.printer, &renewed.shown().renew);
    by_key.hears_of(PrinterArea::Credential);

    assert_ne!(by_key.printer.credential_to_be_kept(), before);

    by_key.sees_in_time(&bench, "the notice of it", |printer| {
        format!("{:?}", printer.notices()).contains("API key renewed")
    });
    by_key.sees_in_time(&bench, "the users again", |printer| {
        printer.users().is_some()
    });

    assert_eq!(renewed.show(), Pressed::Sent);

    by_key.sees_in_time(&bench, "the new key", |_| renewed.revealed().is_some());

    let new_key = renewed.revealed().unwrap();

    assert_ne!(new_key, key);
    assert!(!shown_of_the_users(&by_key.printer).contains(&new_key));
}
