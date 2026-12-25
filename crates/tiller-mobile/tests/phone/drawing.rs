use tiller_mobile::{
    Pressed, PrinterAction, PrinterArea, PrinterArgument, PrinterCard, PrinterConnection,
    PrinterLook, PrinterMacroField, ShownAddress, ShownInk, check_authority, name_of, read_address,
    stop_of,
};

use crate::bench::{Bench, Phone};

const FILE: &str = "bracket.gcode";
const NEVER_ON_ITS_OWN_LINE: &str = "a\nb";

fn cards(printer: &PrinterConnection) -> Vec<PrinterCard> {
    let shown = printer.dashboard();

    shown
        .first
        .into_iter()
        .chain(shown.second)
        .map(|card| card.card)
        .collect()
}

fn run(printer: &PrinterConnection, name: &str, parameter: &str, typed: &str) -> PrinterAction {
    let field = PrinterMacroField {
        parameter: parameter.to_owned(),
        typed: typed.to_owned(),
    };

    printer
        .run_of_macro(name.to_owned(), vec![field])
        .unwrap()
        .action
        .unwrap()
}

#[test]
fn the_print_is_shown_from_its_start_until_after_its_end() {
    let bench = Bench::start();

    bench.write_gcode(FILE, "G28\nM109 S200\nM83\nG1 X200 E1 F3000\n");

    let phone = Phone::connected(&bench);
    let printer = &phone.printer;
    let start = PrinterAction::Start {
        file: FILE.to_owned(),
    };
    let blank = printer.job();
    let mut agreed = None;

    assert_eq!(blank.job, None);
    assert_eq!(blank.blank.title, "Nothing is printing");

    while let Pressed::Asks { question } = printer.press(start.clone(), agreed).unwrap() {
        agreed = Some(question);
    }

    phone.sees_in_time(&bench, "a print under way", |printer| {
        printer.job().job.is_some_and(|job| {
            job.name == FILE
                && job.is_under_way
                && job.next.action == PrinterAction::Pause
                && job.cancel.is_some()
        })
    });
    phone.sees_in_time(&bench, "the end of the print", |printer| {
        printer
            .job()
            .job
            .is_some_and(|job| !job.is_under_way && job.next.label == "Print again")
    });

    let ended = printer.job().job.unwrap();

    assert_eq!(ended.next.action, start);
    assert_eq!(ended.cancel, None);
    assert_eq!(ended.facts[0].label, "Printed for");
}

#[test]
fn the_dashboard_has_the_cards_with_something_in_them_in_their_order() {
    let bench = Bench::start();
    let (tell, heard) = std::sync::mpsc::channel();

    let phone = Phone {
        printer: bench.connection(Box::new(crate::bench::Telling::new(tell))),
        heard,
    };

    assert_eq!(cards(&phone.printer)[0], PrinterCard::Print);
    assert!(!cards(&phone.printer).contains(&PrinterCard::Macros));

    phone.printer.connect().unwrap();
    phone.hears("the card of the macros", |printer| {
        cards(printer).contains(&PrinterCard::Macros)
    });

    assert_eq!(phone.printer.dashboard().first[0].title, "Print");
}

#[test]
fn a_step_goes_both_ways_and_says_so() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);

    let movement = phone.printer.movement();
    let across = &movement.axes[0].strides;
    let usual = &across.all[usize::try_from(across.usual).unwrap()];

    assert_eq!(usual.shown, "10");
    assert_eq!(usual.back.spoken, "Move X by -10 mm");
    assert_eq!(usual.forth.shown, "+10");
    assert_eq!(movement.filament.all[0].back.shown, "Retract");
    assert_eq!(movement.keep_z_offset, None);
    assert_eq!(movement.readiness_to_move, "Home the axes to move them");
}

#[test]
fn a_macro_is_run_with_what_was_typed_and_only_when_it_fits() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    let known = printer
        .macros()
        .into_iter()
        .find(|known| !known.parameters.is_empty())
        .unwrap();
    let parameter = &known.parameters[0].name;

    let unfit = printer
        .run_of_macro(
            known.name.clone(),
            vec![PrinterMacroField {
                parameter: parameter.clone(),
                typed: NEVER_ON_ITS_OWN_LINE.to_owned(),
            }],
        )
        .unwrap();

    assert_eq!(
        run(printer, &known.name, parameter, "60"),
        PrinterAction::RunMacro {
            name: known.name.clone(),
            arguments: vec![PrinterArgument {
                name: parameter.clone(),
                value: "60".to_owned(),
            }],
        }
    );
    assert_eq!(run(printer, &known.name, parameter, " "), known.run.action);
    assert_eq!(unfit.action, None);
    assert!(unfit.problems[0].is_some());
    assert_eq!(printer.run_of_macro("GONE".to_owned(), Vec::new()), None);
}

#[test]
fn a_line_of_the_console_has_its_time_and_its_ink() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    assert_eq!(
        printer.console(10).blank.unwrap().title,
        "Nothing was said yet"
    );
    assert_eq!(printer.send_typed("G28".to_owned()), Pressed::Sent);

    phone.hears("the line that was typed", |printer| {
        !printer.console(10).lines.is_empty()
    });

    let shown = printer.console(10);

    assert_eq!(shown.blank, None);
    assert_eq!(shown.lines[0].ink, ShownInk::Sent);
    assert_eq!(shown.lines[0].time.matches(':').count(), 2);
}

#[test]
fn a_camera_has_a_picture_to_ask_for_again_and_again() {
    let bench = Bench::start();

    bench.add_camera_of_another_streamer("Shelf");

    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.read_cameras();
    phone.hears_of(PrinterArea::Cameras);
    phone.hears("a camera", |printer| !printer.cameras().cameras.is_empty());

    let still = printer.cameras().cameras.remove(0).still.unwrap();

    assert_eq!(still.every_milliseconds, 1000);
    assert!(
        printer
            .url_of(still.address)
            .ends_with("/webcam/?action=snapshot")
    );
}

#[test]
fn an_address_is_read_and_a_path_is_put_behind_it() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let at_the_printer = ShownAddress {
        address: "/server/files/a.png".to_owned(),
        is_at_the_printer: true,
    };
    let elsewhere = ShownAddress {
        address: "http://10.0.0.9/a.jpg".to_owned(),
        is_at_the_printer: false,
    };

    assert_eq!(
        read_address(" voron.local ".to_owned()).unwrap(),
        "voron.local:7125"
    );
    assert!(read_address("voron local".to_owned()).is_err());
    assert_eq!(
        name_of(" ".to_owned(), "voron.local:7125".to_owned()).unwrap(),
        "voron.local"
    );
    assert!(check_authority("no certificate".to_owned()).is_err());
    assert_eq!(stop_of("Shed".to_owned()), "Stop Shed");
    assert_eq!(
        phone.printer.url_of(at_the_printer),
        format!("http://{}/server/files/a.png", bench.address())
    );
    assert_eq!(phone.printer.url_of(elsewhere), "http://10.0.0.9/a.jpg");
}

#[test]
fn a_look_follows_the_printer_once_its_settings_are_read() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;
    let look = PrinterLook::from_what_was_kept(String::new());

    printer.read_settings();
    phone.hears("the themes to choose from", |printer| {
        printer.settings().refused.is_none()
    });

    let another = printer
        .settings()
        .themes
        .into_iter()
        .find(|theme| !theme.is_picked)
        .unwrap();

    assert_eq!(
        printer.press(another.pick.action, None).unwrap(),
        Pressed::Sent
    );

    phone.hears("the theme that was picked", |printer| {
        let _changed = look.follow(phone.printer.clone());

        printer.standing().headline == "Ready" && look.palette(true).name == another.name
    });
}

#[test]
fn a_question_that_waits_for_the_check_of_the_file_is_settled_by_itself() {
    let bench = Bench::start();

    bench.write_gcode("bracket.gcode", "G28\nG1 X10 Y10 F600\n");

    let phone = Phone::connected(&bench);

    let start = PrinterAction::Start {
        file: "gcodes/bracket.gcode".to_owned(),
    };
    let asked = || {
        phone
            .printer
            .offer(start.clone())
            .unwrap()
            .question
            .unwrap()
    };

    let pressed = phone.printer.press(start.clone(), None).unwrap();

    assert!(matches!(pressed, Pressed::Asks { .. }));

    phone.hears_of(PrinterArea::Questions);
    phone.hears("the check of the file", |_| !asked().is_provisional);
}
