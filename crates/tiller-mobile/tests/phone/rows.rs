use std::fmt::Write as _;

use tiller_mobile::{
    Pressed, PrinterAction, PrinterConnection, PrinterReceiverText, PrinterSpoolDeed, ShownButton,
    ShownSensorRow,
};

use crate::bench::{Bench, Phone};

const FILE: &str = "long.gcode";
const KEY_IN_THE_ADDRESS: &str = "aSecretPartOfThePath";
const TOKEN: &str = "tk_AgQdq7mVBoFD37zQVN29RhuMzNIz2";

fn with_services() -> (Bench, Phone) {
    let bench = Bench::with_services();
    let phone = Phone::connected(&bench);

    (bench, phone)
}

fn press_and_agree(printer: &PrinterConnection, action: PrinterAction) -> Pressed {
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
    assert_eq!(
        press_and_agree(printer, button.action.clone()),
        Pressed::Sent
    );
}

fn chosen(printer: &PrinterConnection) -> Option<i64> {
    printer.spool_card()?.spool.map(|spool| spool.id)
}

fn button_of(printer: &PrinterConnection, spool: Option<i64>) -> ShownButton {
    printer
        .spool_choices()
        .unwrap()
        .rows
        .into_iter()
        .find(|row| row.spool.as_ref().map(|spool| spool.id) == spool)
        .unwrap()
        .button
}

#[test]
fn a_spool_is_shown_chosen_and_taken_away() {
    let (bench, phone) = with_services();
    let printer = &phone.printer;

    assert_eq!(printer.spool_card(), None);
    assert_eq!(printer.spool_choices(), None);

    printer.read_spools();
    phone.sees_in_time(&bench, "that no spool is chosen", |printer| {
        printer
            .spool_card()
            .is_some_and(|card| card.change_refused.is_none())
    });

    printer.open_the_spool_list();
    phone.sees_in_time(&bench, "the spools", |printer| {
        printer
            .spool_choices()
            .is_some_and(|choices| choices.rows.len() == 3)
    });

    let choose = button_of(printer, Some(1));

    assert_eq!(
        choose.action,
        PrinterAction::Spool {
            deed: PrinterSpoolDeed::Choose {
                id: 1,
                name: "Orange".to_owned()
            }
        }
    );

    press(printer, &choose);
    phone.sees_in_time(&bench, "the chosen spool", |printer| {
        chosen(printer) == Some(1)
    });

    let spool = printer.spool_card().unwrap().spool.unwrap();

    assert_eq!(spool.title, "Orange");
    assert_eq!(spool.left.as_deref(), Some("250.0 g left"));
    assert_eq!(spool.colours.len(), 1);

    printer.search_spools("black".to_owned());
    phone.sees_in_time(&bench, "what was found", |printer| {
        printer.spool_choices().unwrap().rows.len() == 2
    });

    press(printer, &button_of(printer, None));
    phone.sees_in_time(&bench, "no spool again", |printer| {
        chosen(printer).is_none()
    });

    printer.close_the_spool_list();

    assert_eq!(printer.spool_choices(), None);
}

#[test]
fn another_spool_during_a_print_is_asked_about_first() {
    let (bench, phone) = with_services();
    let printer = &phone.printer;
    let back_and_forth = "G1 X200 E1 F300\nG1 X0 E1\n".repeat(400);

    bench.write_gcode(FILE, &format!("G28\nM109 S200\nM83\n{back_and_forth}"));
    printer.read_spools();
    printer.open_the_spool_list();
    phone.sees_in_time(&bench, "the spools", |printer| {
        printer
            .spool_choices()
            .is_some_and(|choices| choices.rows.len() == 3)
    });

    let start = PrinterAction::Start {
        file: FILE.to_owned(),
    };

    assert_eq!(press_and_agree(printer, start), Pressed::Sent);

    phone.sees_in_time(&bench, "a print", |printer| {
        printer
            .print()
            .is_some_and(|print| print.state == "Printing")
    });

    let choose = button_of(printer, Some(2)).action;
    let pressed = printer.press(choose, None).unwrap();

    assert!(
        matches!(&pressed, Pressed::Asks { question } if question.title == "Change to Black during this print?"),
        "{pressed:?}"
    );
}

fn row(printer: &PrinterConnection, name: &str) -> Option<ShownSensorRow> {
    printer
        .temperatures()
        .others
        .into_iter()
        .find(|row| row.name == name)
}

#[test]
fn a_sensor_beside_klipper_is_read_with_its_values_and_units() {
    let (bench, phone) = with_services();
    let printer = &phone.printer;

    printer.read_temperature_curves();
    phone.sees_in_time(&bench, "the sensor", |printer| {
        row(printer, "Chamber · humidity").is_some_and(|row| row.range.is_some())
    });

    let humidity = row(printer, "Chamber · humidity").unwrap();
    let temperature = row(printer, "Chamber · temperature").unwrap();

    assert_eq!(humidity.value, "28.5 %");
    assert_eq!(humidity.colour, None);
    assert_eq!(temperature.value, "41.3 °C");
    assert!(temperature.colour.is_some());
    assert_eq!(temperature.range, None);

    bench.services.as_ref().unwrap().measures(43.0, 30.0);
    phone.sees_in_time(&bench, "the new values", |printer| {
        row(printer, "Chamber · humidity").is_some_and(|row| row.value == "30.0 %")
    });
    phone.sees_in_time(&bench, "the line of the humidity", |printer| {
        printer
            .temperature_curves(300.0, 200.0, 1200)
            .unwrap()
            .traces
            .iter()
            .any(|trace| trace.key == humidity.key && !trace.strokes.is_empty())
    });

    assert!(
        printer
            .sensor_traces()
            .iter()
            .any(|trace| trace.key == humidity.key && !trace.strokes.is_empty())
    );
}

fn sets_up(printer: &PrinterConnection) {
    let card = printer.receivers().unwrap();

    assert_eq!(card.set_up.label, "Set up notices on a phone");

    press(printer, &card.set_up);
}

fn everything_shown(printer: &PrinterConnection) -> String {
    let mut shown = String::new();

    write!(
        shown,
        "{:?}{:?}{:?}{:?}{:?}{:?}",
        printer.receivers(),
        printer.receiver_code(),
        printer.notices(),
        printer.temperatures(),
        printer.standing(),
        printer.console(100),
    )
    .unwrap();
    shown
}

#[test]
fn a_phone_is_set_up_for_notices_and_the_code_is_let_go() {
    let (bench, phone) = with_services();
    let printer = &phone.printer;

    printer.read_receivers();
    phone.sees_in_time(&bench, "that nobody is told", |printer| {
        printer
            .receivers()
            .is_some_and(|card| card.nothing.is_some())
    });
    sets_up(printer);
    phone.sees_in_time(&bench, "the code", |printer| {
        printer.receiver_code().is_some()
    });

    let code = printer.receiver_code().unwrap();
    let topic = code.address.strip_prefix("https://ntfy.sh/").unwrap();
    let picture = code.android.picture.clone().unwrap();

    assert!(code.android.opens.starts_with("ntfy://ntfy.sh/"));
    assert_eq!(code.iphone.opens, code.address);
    assert_eq!(picture.dark.len(), (picture.side * picture.side) as usize);
    assert!(picture.dark.contains(&true));
    assert!(code.test.is_some());
    assert!(!format!("{code:?}").contains(topic));
    assert!(!everything_shown(printer).contains(topic));

    printer.forget_the_code();

    assert_eq!(printer.receiver_code(), None);

    sets_up(printer);
    phone.sees_in_time(&bench, "another code", |printer| {
        printer.receiver_code().is_some()
    });
    printer.disconnect();

    assert_eq!(printer.receiver_code(), None);

    printer.connect().unwrap();
    phone.sees_in_time(&bench, "the receivers again", |printer| {
        printer.receivers().is_some_and(|card| card.rows.len() == 2)
    });

    assert_eq!(printer.receiver_code(), None);
}

#[test]
fn another_service_is_set_up_changed_tested_and_removed() {
    let (bench, phone) = with_services();
    let printer = &phone.printer;
    let services = bench.services.as_ref().unwrap();
    let address = format!("http://{}/hook/{KEY_IN_THE_ADDRESS}", services.address);

    printer.read_receivers();
    phone.sees_in_time(&bench, "the receivers", |printer| {
        printer.receivers().is_some()
    });

    let form = printer.new_receiver();
    let names = form.shown().services.unwrap();
    let webhook = names.iter().position(|name| name == "Webhook").unwrap();

    form.choose_service(u32::try_from(webhook).unwrap());

    assert_eq!(form.save(), None);
    assert!(
        form.shown()
            .fields
            .iter()
            .any(|field| field.problem.as_deref() == Some("It needs an address"))
    );

    form.type_text(PrinterReceiverText::Name, "Shed".to_owned());
    form.type_text(PrinterReceiverText::Address, address.clone());
    form.type_text(PrinterReceiverText::Token, TOKEN.to_owned());

    assert_eq!(form.text(PrinterReceiverText::Token), TOKEN);
    assert_eq!(form.save(), Some(Pressed::Sent));

    phone.sees_in_time(&bench, "the receiver", |printer| {
        form.shown().is_kept && printer.receivers().is_some_and(|card| card.rows.len() == 1)
    });

    for secret in [KEY_IN_THE_ADDRESS, TOKEN] {
        assert!(!format!("{:?}", form.shown()).contains(secret));
        assert!(!everything_shown(printer).contains(secret));
    }

    let receiver = printer.receivers().unwrap().rows.remove(0);
    let change = printer.change_receiver(receiver.id.clone()).unwrap();

    assert_eq!(change.text(PrinterReceiverText::Address), "");
    assert_eq!(change.shown().services, None);

    change.type_text(PrinterReceiverText::Name, "Den".to_owned());

    assert_eq!(change.save(), Some(Pressed::Sent));

    phone.sees_in_time(&bench, "the new name", |printer| {
        printer.receivers().unwrap().rows[0].name == "Den"
    });

    press(printer, &printer.receivers().unwrap().rows[0].test);
    phone.sees_in_time(&bench, "the test", |printer| {
        printer.receivers().unwrap().rows[0]
            .tested
            .as_ref()
            .is_some_and(|test| !test.is_under_way)
    });

    let tested = printer.receivers().unwrap().rows.remove(0);

    assert!(!tested.tested.unwrap().is_trouble);
    assert_eq!(services.letters().len(), 1);

    let asked = printer.press(tested.remove.action.clone(), None).unwrap();

    assert!(
        matches!(&asked, Pressed::Asks { question } if question.title == "Remove Den?"),
        "{asked:?}"
    );

    press(printer, &tested.remove);
    phone.sees_in_time(&bench, "nobody to tell", |printer| {
        printer.receivers().unwrap().rows.is_empty()
    });
}
