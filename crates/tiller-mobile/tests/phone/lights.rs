use std::{
    cell::RefCell,
    time::{Duration, Instant},
};

use serde_json::{Value, json};
use tiller_mobile::{
    Pressed, PrinterArea, PrinterConnection, PrinterLightsEdit, PrinterLightsKey,
    PrinterLightsSubject, PrinterTint, PrinterTypedLight, ShownButton, ShownChannel,
    ShownLightKnob, ShownLightStrip, ShownLights, ShownLightsDraft,
};
use tiller_sim::Arrival;

use crate::bench::{Bench, Phone};

const STRIP: &str = "neopixel toolhead";
const WIDTH: f64 = 296.0;
const ON_ALL_THREE: f64 = 3.0;
const A_WHILE: Duration = Duration::from_millis(1500);

fn press(printer: &PrinterConnection, button: &ShownButton) {
    assert_eq!(button.refused, None, "{}", button.label);

    let mut agreed = None;

    loop {
        match printer.press(button.action.clone(), agreed).unwrap() {
            Pressed::Asks { question } => agreed = Some(question),
            pressed => break assert_eq!(pressed, Pressed::Sent),
        }
    }
}

fn lights(printer: &PrinterConnection) -> ShownLights {
    printer.lights(WIDTH)
}

fn strip(printer: &PrinterConnection) -> Option<ShownLightStrip> {
    lights(printer)
        .strips
        .into_iter()
        .find(|strip| strip.id == STRIP)
}

fn the_strip(printer: &PrinterConnection) -> ShownLightStrip {
    strip(printer).unwrap()
}

fn draft(printer: &PrinterConnection) -> ShownLightsDraft {
    lights(printer).draft.unwrap()
}

fn open_the_strip(printer: &PrinterConnection) {
    printer.open_lights(PrinterLightsSubject::Strip {
        id: STRIP.to_owned(),
    });
}

fn edit(printer: &PrinterConnection, edit: PrinterLightsEdit) {
    printer.edit_lights(edit).unwrap();
}

fn put(printer: &PrinterConnection, key: PrinterLightsKey, value: f64) {
    edit(printer, PrinterLightsEdit::Put { key, value });
}

fn number_of(draft: &ShownLightsDraft, key: PrinterLightsKey) -> f64 {
    let settings = draft
        .first
        .iter()
        .chain(draft.groups.iter().flat_map(|group| &group.settings));

    settings
        .filter(|setting| setting.key == key)
        .find_map(|setting| match setting.knob {
            ShownLightKnob::Number { value, .. } | ShownLightKnob::Slider { value, .. } => {
                Some(value)
            }

            _ => None,
        })
        .unwrap()
}

fn shines(bench: &Bench, colour: [f64; 4]) -> bool {
    let colours: Value = bench.reported(STRIP, "color_data");

    colours == json!([colour, colour, colour])
}

fn reads_the_strip(bench: &Bench) -> Phone {
    let phone = Phone::connected(bench);

    phone.printer.read_lights();
    phone.sees_in_time(bench, "the strip", |printer| {
        strip(printer).is_some_and(|strip| strip.about.contains("3 lights"))
    });
    phone
}

fn with_the_strip_on(bench: &Bench) -> Phone {
    let phone = reads_the_strip(bench);

    press(&phone.printer, &the_strip(&phone.printer).switch);
    phone.sees_in_time(bench, "the strip turned on", |printer| {
        the_strip(printer).is_used
    });
    phone
}

fn divided(phone: &Phone, bench: &Bench) {
    let printer = &phone.printer;

    open_the_strip(printer);
    edit(printer, PrinterLightsEdit::Add);
    edit(printer, PrinterLightsEdit::Add);
    press(printer, &draft(printer).keep);
    phone.sees_in_time(bench, "the parts kept", |printer| {
        lights(printer).draft.is_none()
            && the_strip(printer)
                .picture
                .is_some_and(|picture| picture.parts.len() == 2)
    });
}

fn until_it_has_passed(bench: &Bench, wait: Duration) {
    let end = Instant::now() + wait;

    bench.until("the wait to be over", || Instant::now() >= end);
}

#[test]
fn a_strip_is_set_up_and_kept_and_drawn_for_the_width_given() {
    let bench = Bench::start();
    let phone = reads_the_strip(&bench);
    let printer = &phone.printer;

    assert!(!the_strip(printer).is_used);
    assert_eq!(the_strip(printer).switch.label, "Follow prints");
    assert_eq!(lights(printer).blank, None);

    let quick = printer.dashboard().quick_lights.unwrap();

    assert_eq!(quick.title, "Strips that follow prints");
    assert_eq!(quick.strips[0].id, STRIP);
    assert_eq!(quick.strips[0].switch.refused, None);

    let wide = the_strip(printer).picture.unwrap();
    let narrow = printer.lights(20.0).strips.remove(0).picture.unwrap();

    assert_eq!(wide.cells.len(), 3);
    assert!(wide.cells.iter().all(|cell| cell.y == 0.0));
    assert!(narrow.cells[2].y > 0.0);
    assert!(narrow.cells.iter().all(|cell| cell.x + narrow.side <= 20.0));

    press(printer, &quick.strips[0].switch);
    phone.sees_in_time(&bench, "the strip turned on", |printer| {
        the_strip(printer).is_used
    });

    open_the_strip(printer);

    let opened = draft(printer);

    assert_eq!(opened.title, "Set up toolhead");
    assert_eq!(opened.leave, "All lights");
    assert_eq!(opened.keep.refused.as_deref(), Some("Nothing has changed"));

    put(printer, PrinterLightsKey::Brightness, 40.0);
    edit(
        printer,
        PrinterLightsEdit::Turn {
            key: PrinterLightsKey::Reversed,
            is_on: true,
        },
    );

    assert_eq!(draft(printer).leave, "Discard");
    assert_eq!(draft(printer).stages.len(), 6);

    press(printer, &draft(printer).keep);
    phone.sees_in_time(&bench, "the settings kept", |printer| {
        lights(printer).draft.is_none()
    });
    open_the_strip(printer);

    assert!((number_of(&draft(printer), PrinterLightsKey::Brightness) - 40.0).abs() < 0.1);
    assert!(
        draft(printer)
            .first
            .iter()
            .any(|setting| setting.knob == ShownLightKnob::Switch { is_on: true })
    );
    assert!(matches!(
        printer.edit_lights(PrinterLightsEdit::Put {
            key: PrinterLightsKey::Brightness,
            value: f64::NAN,
        }),
        Err(tiller_mobile::MobileError::NotANumber)
    ));
}

#[test]
fn parts_are_divided_and_an_overlap_is_refused_in_words() {
    let bench = Bench::start();
    let phone = with_the_strip_on(&bench);
    let printer = &phone.printer;

    open_the_strip(printer);
    edit(printer, PrinterLightsEdit::Add);
    edit(printer, PrinterLightsEdit::Add);

    let items = draft(printer).items.unwrap();

    assert_eq!(items.rows.len(), 2);
    assert_eq!(items.picked, 1);
    assert_eq!(draft(printer).problem, None);

    put(printer, PrinterLightsKey::PartFirst, 1.0);

    let overlapped = draft(printer);
    let problem = overlapped.problem.unwrap();

    assert!(problem.contains("both have light 1"), "{problem}");
    assert_eq!(overlapped.keep.refused.as_deref(), Some(problem.as_str()));

    edit(printer, PrinterLightsEdit::Pick { at: 0 });
    edit(printer, PrinterLightsEdit::Pick { at: 1 });
    put(printer, PrinterLightsKey::PartFirst, ON_ALL_THREE);
    edit(
        printer,
        PrinterLightsEdit::Write {
            key: PrinterLightsKey::PartName,
            text: "nozzle".to_owned(),
        },
    );

    assert_eq!(draft(printer).problem, None);

    press(printer, &draft(printer).keep);
    phone.sees_in_time(&bench, "the parts kept", |printer| {
        lights(printer).draft.is_none()
            && the_strip(printer)
                .picture
                .is_some_and(|picture| picture.parts.len() == 2)
    });

    let shown = the_strip(printer);
    let parts = shown.picture.unwrap().parts;

    assert_eq!(parts[1].name, "nozzle");
    assert_eq!(parts[1].range, "light 3");
    assert_eq!(shown.targets[2].label, "nozzle");
}

fn previewing_red(phone: &Phone, bench: &Bench) {
    let printer = &phone.printer;

    open_the_strip(printer);
    edit(printer, PrinterLightsEdit::Add);
    edit(
        printer,
        PrinterLightsEdit::Choose {
            key: PrinterLightsKey::PartShows,
            at: 1,
        },
    );
    edit(
        printer,
        PrinterLightsEdit::Tinted {
            key: PrinterLightsKey::Colour,
            tint: PrinterTint::Red,
        },
    );

    press(printer, &draft(printer).preview);
    phone.sees_in_time(bench, "the preview", |printer| {
        the_strip(printer).says == "Shows your preview."
    });
    bench.until("the preview on the lights", || {
        shines(bench, [1.0, 0.0, 0.0, 0.0])
    });
}

#[test]
fn a_preview_is_shown_and_ended_by_the_app() {
    let bench = Bench::start();
    let phone = reads_the_strip(&bench);
    let printer = &phone.printer;

    previewing_red(&phone, &bench);

    let shown = draft(printer);

    assert!(shown.is_previewed);
    assert_eq!(shown.preview.label, "End the preview");
    assert!(
        shown.news.starts_with("The lights show this now."),
        "{}",
        shown.news
    );

    edit(
        printer,
        PrinterLightsEdit::Level {
            key: PrinterLightsKey::Colour,
            channel: ShownChannel::Green,
            level: 255.0,
        },
    );
    bench.until("the changed preview", || {
        shines(&bench, [1.0, 1.0, 0.0, 0.0])
    });

    press(printer, &draft(printer).preview);
    bench.until("the lights as before", || shines(&bench, [0.0; 4]));
    phone.sees_in_time(&bench, "the preview over", |printer| {
        the_strip(printer).says != "Shows your preview."
    });

    assert!(!draft(printer).is_previewed);
    assert_eq!(draft(printer).preview.label, "Preview on the lights");

    bench.until("the server seeing the dark strip", || {
        bench
            .get("/tiller/lights/status")
            .contains(r##""pixels":["#000000","#000000","#000000"]"##)
    });
    press(printer, &draft(printer).preview);
    bench.until("the preview again", || shines(&bench, [1.0, 1.0, 0.0, 0.0]));
    printer.leave_lights();
    bench.until("the lights as before once left", || {
        shines(&bench, [0.0; 4])
    });

    assert!(!draft(printer).is_previewed);
    assert!(draft(printer).is_changed);
}

#[test]
fn a_preview_ends_with_a_disconnect_and_the_draft_is_still_there() {
    let bench = Bench::start();
    let other = reads_the_strip(&bench);
    let phone = reads_the_strip(&bench);

    previewing_red(&phone, &bench);
    other.sees_in_time(&bench, "the preview of another app", |printer| {
        the_strip(printer).says.starts_with("Another app")
    });

    phone.printer.disconnect();
    other.sees_in_time(&bench, "the preview ended", |printer| {
        !the_strip(printer).says.starts_with("Another app")
    });
    bench.until("the lights as before", || shines(&bench, [0.0; 4]));

    phone.printer.connect().unwrap();
    phone.sees_in_time(&bench, "the draft again", |printer| {
        lights(printer).draft.is_some()
    });
    until_it_has_passed(&bench, A_WHILE);

    let kept = draft(&phone.printer);

    assert!(!kept.is_previewed);
    assert!(kept.is_changed);
    assert!(shines(&bench, [0.0; 4]));
}

#[test]
fn a_preview_ended_by_a_lost_link_is_not_begun_again() {
    let mut bench = Bench::start();

    let phone = reads_the_strip(&bench);

    previewing_red(&phone, &bench);
    bench.server_leaves();
    phone.hears("the preview lost with the link", |printer| {
        let draft = draft(printer);

        !draft.is_previewed && draft.news.starts_with("The connection was lost")
    });

    bench.server_returns();
    phone.printer.check_now();
    phone.sees_in_time(&bench, "the strip again", |printer| {
        printer.standing().headline == "Ready"
            && strip(printer).is_some_and(|strip| strip.about.contains("3 lights"))
    });
    until_it_has_passed(&bench, A_WHILE);

    assert!(!draft(&phone.printer).is_previewed);
    assert!(draft(&phone.printer).is_changed);
    assert_ne!(the_strip(&phone.printer).says, "Shows your preview.");
}

#[test]
fn discarding_leaves_what_another_app_kept_meanwhile() {
    let bench = Bench::start();
    let phone = reads_the_strip(&bench);
    let other = reads_the_strip(&bench);

    open_the_strip(&phone.printer);
    put(&phone.printer, PrinterLightsKey::Brightness, 30.0);

    open_the_strip(&other.printer);
    put(&other.printer, PrinterLightsKey::Brightness, 70.0);
    press(&other.printer, &draft(&other.printer).keep);
    other.sees_in_time(&bench, "it kept", |printer| lights(printer).draft.is_none());

    phone.sees_in_time(&bench, "the news", |printer| {
        draft(printer)
            .news
            .starts_with("Somebody else changed this")
    });
    phone.printer.close_lights();

    assert_eq!(lights(&phone.printer).draft, None);

    open_the_strip(&phone.printer);

    assert!((number_of(&draft(&phone.printer), PrinterLightsKey::Brightness) - 70.0).abs() < 0.1);
}

#[test]
fn a_strip_and_a_part_are_lit_in_a_colour_and_follow_the_print_again() {
    let bench = Bench::start();
    let phone = with_the_strip_on(&bench);
    let printer = &phone.printer;

    divided(&phone, &bench);

    let whole = the_strip(printer).targets.remove(0);
    let red = whole
        .tints
        .iter()
        .find(|press| press.button.label == "Red")
        .unwrap();

    press(printer, &red.button);
    bench.until("red", || shines(&bench, [1.0, 0.0, 0.0, 0.0]));
    phone.sees_in_time(&bench, "the chosen colour", |printer| {
        the_strip(printer)
            .says
            .starts_with("Shows what somebody chose (Part 1: red, Part 2: red)")
    });

    let part = the_strip(printer).targets.remove(2);
    let blue = part
        .tints
        .iter()
        .find(|press| press.button.label == "Blue")
        .unwrap();

    press(printer, &blue.button);
    bench.until("one light blue", || {
        bench.reported(STRIP, "color_data")
            == json!([
                [1.0, 0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0, 0.0],
                [0.0, 0.0, 1.0, 0.0]
            ])
    });

    let Some(PrinterTypedLight::Misfit { words }) =
        printer.light_typed(STRIP.to_owned(), 0, "zz".to_owned())
    else {
        panic!("it is no colour");
    };

    assert!(words.contains("#rrggbb"), "{words}");

    let Some(PrinterTypedLight::Fits { action }) =
        printer.light_typed(STRIP.to_owned(), 0, "00ff00".to_owned())
    else {
        panic!("it is a colour");
    };

    assert_eq!(printer.press(action, None).unwrap(), Pressed::Sent);

    bench.until("green", || shines(&bench, [0.0, 1.0, 0.0, 0.0]));

    phone.sees_in_time(&bench, "the way back", |printer| {
        the_strip(printer).follow.is_some()
    });
    press(printer, &the_strip(printer).follow.unwrap());
    phone.sees_in_time(&bench, "the print followed again", |printer| {
        let strip = the_strip(printer);

        strip.says == "Follows the print." && strip.follow.is_none()
    });
    bench.until("the green gone", || !shines(&bench, [0.0, 1.0, 0.0, 0.0]));
}

#[test]
fn a_scene_is_made_pressed_and_removed() {
    let bench = Bench::start();
    let phone = reads_the_strip(&bench);
    let printer = &phone.printer;

    assert_eq!(
        lights(printer).scenes.new_refused.as_deref(),
        Some("Turn the strip on first")
    );
    assert!(lights(printer).scenes.none_words.is_some());

    press(printer, &the_strip(printer).switch);
    phone.sees_in_time(&bench, "the strip turned on", |printer| {
        lights(printer).scenes.new_refused.is_none()
    });

    printer.open_lights(PrinterLightsSubject::Scene { name: None });
    edit(
        printer,
        PrinterLightsEdit::Write {
            key: PrinterLightsKey::SceneName,
            text: "Night".to_owned(),
        },
    );
    edit(
        printer,
        PrinterLightsEdit::Paint {
            key: PrinterLightsKey::Colour,
            red: 0,
            green: 0,
            blue: 255,
            white: 0,
        },
    );
    press(printer, &draft(printer).keep);
    phone.sees_in_time(&bench, "the scene", |printer| {
        lights(printer).scenes.rows.len() == 1
    });

    let scene = lights(printer).scenes.rows.remove(0);
    let quick = printer.dashboard().quick_lights.unwrap();

    assert_eq!(scene.name, "Night");
    assert_eq!(quick.scenes[0].show.label, "Night");
    assert_eq!(
        scene.subject,
        PrinterLightsSubject::Scene {
            name: Some("Night".to_owned())
        }
    );

    press(printer, &scene.show);
    bench.until("the scene on the lights", || {
        shines(&bench, [0.0, 0.0, 1.0, 0.0])
    });

    printer.open_lights(scene.subject.clone());

    assert_eq!(draft(printer).title, "Scene Night");

    printer.close_lights();

    let Pressed::Asks { question } = printer.press(scene.delete.action.clone(), None).unwrap()
    else {
        panic!("deleting a scene is asked about");
    };

    assert!(question.title.contains("Night"), "{}", question.title);

    press(printer, &scene.delete);
    phone.sees_in_time(&bench, "the scene gone", |printer| {
        lights(printer).scenes.rows.is_empty()
    });
}

#[test]
fn the_look_of_a_stage_is_changed() {
    let bench = Bench::start();
    let phone = reads_the_strip(&bench);
    let printer = &phone.printer;
    let before = lights(printer).stages.rows[2].shows.clone();

    printer.open_lights(PrinterLightsSubject::Stages);
    edit(printer, PrinterLightsEdit::Stage { stage: 2 });

    assert_eq!(draft(printer).stage, Some(2));
    assert!(draft(printer).progress.is_some());

    edit(printer, PrinterLightsEdit::Progress { percent: 80.0 });
    edit(
        printer,
        PrinterLightsEdit::Choose {
            key: PrinterLightsKey::Shows,
            at: 1,
        },
    );
    edit(
        printer,
        PrinterLightsEdit::Tinted {
            key: PrinterLightsKey::Colour,
            tint: PrinterTint::Purple,
        },
    );
    put(printer, PrinterLightsKey::GoesOutAfter, 5.0);
    press(printer, &draft(printer).keep);
    phone.sees_in_time(&bench, "the look kept", |printer| {
        lights(printer).draft.is_none() && lights(printer).stages.rows[2].shows != before
    });

    let stages = lights(printer).stages;

    assert_eq!(stages.rows[2].shows, "Purple");
    assert!(stages.goes_out.contains("5 minutes"), "{}", stages.goes_out);
}

#[test]
fn a_strip_that_is_gone_is_forgotten() {
    let mut bench = Bench::start();

    bench.server_leaves();
    bench.keep_lights(&json!({"strips": {"neopixel gone": {"is_used": true}}}));
    bench.server_returns();

    let phone = reads_the_strip(&bench);
    let printer = &phone.printer;
    let gone = |printer: &PrinterConnection| {
        lights(printer)
            .strips
            .into_iter()
            .find(|strip| strip.id == "neopixel gone")
    };

    phone.sees_in_time(&bench, "the way to forget it", |printer| {
        gone(printer).is_some_and(|strip| strip.forget.is_some())
    });

    let strip = gone(printer).unwrap();

    assert_ne!(strip.troubles, Vec::<String>::new());
    assert_eq!(the_strip(printer).forget, None);

    press(printer, &strip.forget.unwrap());
    phone.sees_in_time(&bench, "it forgotten", |printer| gone(printer).is_none());
}

#[test]
fn a_printer_without_a_strip_offers_no_page_until_it_has_one() {
    let mut bench = Bench::start();

    bench.server_leaves();
    bench.klipper.vanish().unwrap();
    bench.server_returns();

    let phone = bench.phone();
    let printer = &phone.printer;
    let offers_the_lights =
        |printer: &PrinterConnection| printer.pages().iter().any(|page| page.slug == "lights");

    printer.connect().unwrap();
    printer.read_lights();
    phone.hears("no strips", |printer| {
        lights(printer)
            .blank
            .is_some_and(|blank| blank.title == "No strips of lights yet")
    });

    assert!(!offers_the_lights(printer));
    assert_ne!(printer.pages().len(), 0);
    assert_eq!(printer.dashboard().quick_lights, None);

    bench.klipper.come_back(Arrival::Ready).unwrap();
    phone.hears_of(PrinterArea::Pages);
    phone.sees_in_time(&bench, "the page offered", offers_the_lights);
}

#[test]
fn a_temperature_tells_no_lights_area() {
    let bench = Bench::start();
    let phone = reads_the_strip(&bench);

    bench.post(
        "/printer/gcode/script",
        None,
        &json!({"script": "M104 S200"}),
    );
    until_it_has_passed(&bench, A_WHILE);

    while phone.heard.try_recv().is_ok() {}

    let heard = RefCell::new(Vec::new());

    bench.until("temperatures told again and again", || {
        heard.borrow_mut().extend(phone.heard.try_iter().flatten());

        heard
            .borrow()
            .iter()
            .filter(|area| **area == PrinterArea::Temperatures)
            .count()
            >= 3
    });

    let heard = heard.into_inner();

    assert!(!heard.contains(&PrinterArea::Lights), "{heard:?}");
}

#[test]
fn a_new_link_reads_the_lights_anew() {
    let mut bench = Bench::start();

    let phone = reads_the_strip(&bench);

    assert_eq!(lights(&phone.printer).scenes.rows.len(), 0);

    bench.server_leaves();
    bench.keep_lights(&json!({
        "scenes": [{"name": "Kept", "looks": []}]
    }));
    bench.server_returns();
    phone.printer.check_now();

    phone.sees_in_time(&bench, "what was kept meanwhile", |printer| {
        lights(printer)
            .scenes
            .rows
            .iter()
            .any(|scene| scene.name == "Kept")
    });
}

fn knob_of(draft: &ShownLightsDraft, key: PrinterLightsKey) -> ShownLightKnob {
    let settings = draft
        .first
        .iter()
        .chain(draft.groups.iter().flat_map(|group| &group.settings));

    settings
        .filter(|setting| setting.key == key)
        .map(|setting| setting.knob.clone())
        .next()
        .unwrap()
}

#[test]
fn every_setting_of_a_part_is_edited_by_its_key_and_a_part_is_removed() {
    let bench = Bench::start();
    let phone = with_the_strip_on(&bench);
    let printer = &phone.printer;

    open_the_strip(printer);
    edit(printer, PrinterLightsEdit::Add);
    put(printer, PrinterLightsKey::PartLast, 2.0);
    put(printer, PrinterLightsKey::PartBrightness, 25.0);
    edit(
        printer,
        PrinterLightsEdit::Turn {
            key: PrinterLightsKey::PartReversed,
            is_on: true,
        },
    );
    edit(
        printer,
        PrinterLightsEdit::Choose {
            key: PrinterLightsKey::PartShows,
            at: 2,
        },
    );
    edit(
        printer,
        PrinterLightsEdit::Tinted {
            key: PrinterLightsKey::Background,
            tint: PrinterTint::Blue,
        },
    );

    let edited = draft(printer);

    assert!((number_of(&edited, PrinterLightsKey::PartLast) - 2.0).abs() < 0.1);
    assert!((number_of(&edited, PrinterLightsKey::PartBrightness) - 25.0).abs() < 0.1);
    assert_eq!(
        knob_of(&edited, PrinterLightsKey::PartReversed),
        ShownLightKnob::Switch { is_on: true }
    );
    assert!(matches!(
        knob_of(&edited, PrinterLightsKey::PartShows),
        ShownLightKnob::Choice { chosen: 2, .. }
    ));
    assert!(matches!(
        knob_of(&edited, PrinterLightsKey::Background),
        ShownLightKnob::Colour {
            red: 0,
            green: 0,
            blue: 255,
            ..
        }
    ));
    assert_eq!(edited.pictures.len(), 1);
    assert!(edited.pictures[0].picture.is_some());

    edit(
        printer,
        PrinterLightsEdit::Paint {
            key: PrinterLightsKey::Background,
            red: 0,
            green: 0,
            blue: 0,
            white: 0,
        },
    );

    assert!(matches!(
        knob_of(&draft(printer), PrinterLightsKey::Background),
        ShownLightKnob::Colour { glow: None, words, .. } if !words.is_empty()
    ));

    let items = edited.items.unwrap();

    assert_eq!(items.rows.len(), 1);
    assert!(items.remove.is_some());

    edit(printer, PrinterLightsEdit::Remove);

    assert_eq!(draft(printer).items.unwrap().rows.len(), 0);
    assert!(!draft(printer).is_changed);
}

#[test]
fn a_scene_is_changed() {
    let mut bench = Bench::start();

    bench.server_leaves();
    bench.keep_lights(&json!({
        "strips": {STRIP: {"is_used": true}},
        "scenes": [{"name": "Kept", "looks": []}]
    }));
    bench.server_returns();

    let phone = reads_the_strip(&bench);
    let printer = &phone.printer;

    phone.sees_in_time(&bench, "the scene", |printer| {
        !lights(printer).scenes.rows.is_empty()
    });

    let scene = lights(printer).scenes.rows.remove(0);

    printer.open_lights(scene.subject);
    edit(
        printer,
        PrinterLightsEdit::Turn {
            key: PrinterLightsKey::InTheScene,
            is_on: true,
        },
    );
    edit(
        printer,
        PrinterLightsEdit::Choose {
            key: PrinterLightsKey::Shows,
            at: 1,
        },
    );
    edit(
        printer,
        PrinterLightsEdit::Tinted {
            key: PrinterLightsKey::Colour,
            tint: PrinterTint::Green,
        },
    );
    press(printer, &draft(printer).keep);
    phone.sees_in_time(&bench, "the scene kept", |printer| {
        lights(printer).draft.is_none() && lights(printer).scenes.rows[0].glow.is_some()
    });

    let quick = printer.dashboard().quick_lights.unwrap();

    press(printer, &quick.scenes[0].show);
    bench.until("the changed scene on the lights", || {
        shines(&bench, [0.0, 1.0, 0.0, 0.0])
    });
}

#[test]
fn a_strip_is_put_out_and_brought_back_from_the_dashboard() {
    let bench = Bench::start();
    let phone = with_the_strip_on(&bench);
    let printer = &phone.printer;

    assert_eq!(
        lights(printer).lasts,
        "A colour or a scene stays until you let the strip follow the print again, or the next print begins."
    );
    assert_ne!(lights(printer).now, "");

    press(printer, &the_strip(printer).targets[0].dark);
    bench.until("dark", || shines(&bench, [0.0; 4]));
    phone.sees_in_time(&bench, "the way back on the dashboard", |printer| {
        printer.dashboard().quick_lights.unwrap().strips[0]
            .follow
            .is_some()
    });

    assert!(
        the_strip(printer)
            .says
            .starts_with("Shows what somebody chose")
    );
    assert_ne!(the_strip(printer).picture.unwrap().words, "");

    let quick = printer.dashboard().quick_lights.unwrap();

    press(printer, quick.strips[0].follow.as_ref().unwrap());
    phone.sees_in_time(&bench, "the print followed", |printer| {
        the_strip(printer).says == "Follows the print."
    });
}

#[test]
fn leaving_the_draft_ends_its_preview_and_the_page_is_told() {
    let bench = Bench::start();
    let phone = reads_the_strip(&bench);
    let printer = &phone.printer;

    previewing_red(&phone, &bench);
    while phone.heard.try_recv().is_ok() {}

    printer.close_lights();
    phone.hears_of(PrinterArea::Lights);
    bench.until("the lights as before", || shines(&bench, [0.0; 4]));

    assert_eq!(lights(printer).draft, None);

    printer.read_lights_again();

    assert_eq!(lights(printer).blank, None);
    assert_eq!(the_strip(printer).id, STRIP);
}
