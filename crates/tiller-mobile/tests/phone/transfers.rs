use std::sync::Arc;

use tiller_mobile::{
    PrinterAction, PrinterFileDeed, PrinterFileWork, PrinterHaul, PrinterTransferId,
    PrinterTransferTrouble, PrinterTransfers, ShownTransferRow,
};

use crate::bench::{Bench, Phone};

const GCODE: &str = "G28\nG1 X10 Y10 F1200\n";

fn with_a_file() -> (Bench, Phone) {
    let bench = Bench::start();

    bench.write_gcode("cube.gcode", GCODE);

    let phone = Phone::connected(&bench);

    phone.printer.open_folder("gcodes".to_owned()).unwrap();
    phone.hears("the files", |printer| {
        printer.files(0, 10).is_some_and(|files| files.total == 1)
    });

    (bench, phone)
}

fn next_of(phone: &Phone, transfers: &Arc<PrinterTransfers>) -> PrinterHaul {
    let mut haul = None;

    phone.until_told(|| {
        haul = haul.take().or_else(|| transfers.go_on());
        haul.is_some()
    });

    haul.unwrap()
}

fn row(transfers: &PrinterTransfers, number: usize) -> ShownTransferRow {
    transfers.shown().rows[number].clone()
}

#[test]
fn an_upload_says_where_it_goes_and_offers_to_print_once_it_is_there() {
    let (bench, phone) = with_a_file();
    let transfers = phone.printer.transfers();

    transfers
        .add("gcodes".to_owned(), "boat.gcode".to_owned(), 20)
        .unwrap();

    let haul = next_of(&phone, &transfers);

    assert!(haul.address.ends_with("/server/files/upload"));
    assert_eq!(haul.name, "boat.gcode");
    assert_eq!(
        haul.fields
            .iter()
            .map(|field| (field.name.as_str(), field.value.as_str()))
            .collect::<Vec<_>>(),
        [("root", "gcodes"), ("path", "")]
    );

    bench.write_gcode("boat.gcode", GCODE);
    transfers.has_moved(haul.id, 10);
    transfers.answered(haul.id, 201, Vec::new(), false);

    phone.until_told(|| {
        transfers
            .shown()
            .rows
            .first()
            .and_then(|row| row.print.as_ref())
            .is_some_and(|button| button.refused.is_none())
    });

    assert_eq!(
        row(&transfers, 0).print.unwrap().action,
        PrinterAction::Start {
            file: "boat.gcode".to_owned()
        }
    );
    assert!(!transfers.shown().is_busy);
}

#[test]
fn a_name_that_is_taken_is_asked_about_and_keeping_it_sends_nothing() {
    let (_bench, phone) = with_a_file();
    let transfers = phone.printer.transfers();

    transfers
        .add("gcodes".to_owned(), "cube.gcode".to_owned(), 20)
        .unwrap();

    phone.until_told(|| {
        let _ = transfers.go_on();
        transfers.question().is_some()
    });

    assert_eq!(transfers.go_on(), None);

    let question = transfers.question().unwrap();

    assert_eq!(question.title, "Replace cube.gcode in G-codes?");

    transfers.answer(false);

    assert_eq!(transfers.question(), None);
    assert_eq!(transfers.go_on(), None);
    assert_eq!(row(&transfers, 0).words, "Called off");
}

#[test]
fn what_the_server_says_to_a_refusal_and_what_a_phone_could_not_do_are_shown() {
    let (_bench, phone) = with_a_file();
    let transfers = phone.printer.transfers();

    transfers.add_to_print("photo.jpg".to_owned(), 3);

    transfers
        .add("gcodes".to_owned(), "../x.gcode".to_owned(), 3)
        .unwrap();
    transfers
        .add("gcodes".to_owned(), "a.gcode".to_owned(), 3)
        .unwrap();

    let haul = next_of(&phone, &transfers);

    let refusal = br#"{"error":{"message":"Disk full"}}"#.to_vec();

    transfers.answered(haul.id, 400, refusal, false);

    assert_eq!(
        row(&transfers, 0).words,
        "photo.jpg is no file Klipper prints"
    );
    assert!(row(&transfers, 1).words.contains("../x.gcode"));
    assert_eq!(row(&transfers, 2).words, "Disk full");

    let download = transfers.download("gcodes/cube.gcode".to_owned()).unwrap();

    assert!(
        download
            .address
            .ends_with("/server/files/gcodes/cube.gcode")
    );
    assert!(matches!(download.id, PrinterTransferId::Download { .. }));

    transfers.gave_up(download.id, PrinterTransferTrouble::Unwritable, true);

    assert_eq!(
        row(&transfers, 3).words,
        "The phone could not write the file there. Part of it is left where it was to go."
    );

    transfers.put_away();

    assert_eq!(transfers.shown().rows, []);
}

#[test]
fn several_are_chosen_and_a_folder_to_move_them_into_is_walked() {
    let (bench, phone) = with_a_file();
    let printer = &phone.printer;

    bench.write_gcode("boat.gcode", GCODE);
    phone.hears("the second file", |printer| {
        printer.files(0, 10).is_some_and(|files| files.total == 2)
    });
    printer
        .press(
            PrinterAction::Files {
                work: PrinterFileWork::NewFolder {
                    folder: "gcodes".to_owned(),
                    name: "parts".to_owned(),
                },
            },
            None,
        )
        .unwrap();
    phone.hears("the new folder", |printer| {
        printer.files(0, 10).is_some_and(|files| files.total == 3)
    });

    let items = vec![
        "gcodes/cube.gcode".to_owned(),
        "gcodes/boat.gcode".to_owned(),
        "gcodes/gone.gcode".to_owned(),
    ];
    let chosen = printer.chosen_files(items.clone());

    assert_eq!(chosen.items, items[..2]);
    assert_eq!(chosen.words, "2 items selected");
    assert!(
        chosen
            .deeds
            .iter()
            .any(|deed| deed.deed == PrinterFileDeed::Move)
    );

    let choice = printer
        .folder_choice("gcodes".to_owned(), chosen.items.clone())
        .unwrap();

    assert_eq!(choice.title, "Into G-codes");
    assert_eq!(choice.folders[0].path, "gcodes/parts");
    assert!(choice.go.refused.is_some());

    let into = printer
        .folder_choice("gcodes/parts".to_owned(), chosen.items)
        .unwrap();

    assert_eq!(into.above.unwrap().path, "gcodes");
}

#[test]
fn every_file_given_gets_a_row_also_one_that_cannot_be_read_or_has_no_name() {
    let (_bench, phone) = with_a_file();
    let transfers = phone.printer.transfers();

    transfers.cannot_be_read("boat.gcode".to_owned());
    transfers.cannot_be_read(String::new());
    transfers
        .add("gcodes".to_owned(), String::new(), 3)
        .unwrap();

    let said: Vec<_> = transfers
        .shown()
        .rows
        .into_iter()
        .map(|row| (row.name, row.words))
        .collect();

    assert_eq!(
        said,
        [
            ("boat.gcode", "The phone could not read the file."),
            ("", "A file that was given could not be read."),
            ("", "A file that was given has no name."),
        ]
        .map(|(name, words)| (name.to_owned(), words.to_owned()))
    );
    assert_eq!(transfers.go_on(), None);
    assert_eq!(transfers.stopping(), None);
}

#[test]
fn leaving_is_asked_about_only_while_something_moves_or_waits_and_names_it() {
    let (_bench, phone) = with_a_file();
    let transfers = phone.printer.transfers();

    assert_eq!(transfers.stopping(), None);

    transfers
        .add("gcodes".to_owned(), "boat.gcode".to_owned(), 20)
        .unwrap();

    assert_eq!(
        transfers.stopping().unwrap().title,
        "Stop moving boat.gcode?"
    );

    let haul = next_of(&phone, &transfers);

    transfers.download("gcodes/cube.gcode".to_owned()).unwrap();

    let question = transfers.stopping().unwrap();

    assert_eq!(question.title, "Stop moving 2 files?");
    assert_eq!(
        question.consequence,
        "boat.gcode and cube.gcode are called off, and are not begun again."
    );

    transfers.answered(haul.id, 201, Vec::new(), false);

    assert_eq!(
        transfers.stopping().unwrap().title,
        "Stop moving cube.gcode?"
    );
}

#[test]
fn an_empty_folder_invites_to_nothing_a_phone_cannot_do() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);

    phone.printer.open_folder("gcodes".to_owned()).unwrap();
    phone.hears("the empty folder", |printer| {
        printer
            .files(0, 10)
            .and_then(|files| files.blank)
            .is_some_and(|blank| blank.title == "No files here yet")
    });

    let blank = phone.printer.files(0, 10).unwrap().blank.unwrap();

    assert_eq!(
        blank.words,
        "Send one from the slicer or choose one to upload."
    );
}

#[test]
fn download_stays_on_one_file_and_is_not_offered_for_a_folder_or_selection() {
    let bench = Bench::start();

    bench.write_gcode("cube.gcode", GCODE);
    bench.write_gcode("boat.gcode", GCODE);

    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.open_folder("gcodes".to_owned()).unwrap();
    phone.hears("the files", |printer| {
        printer.files(0, 10).is_some_and(|files| files.total == 2)
    });
    printer
        .press(
            PrinterAction::Files {
                work: PrinterFileWork::NewFolder {
                    folder: "gcodes".to_owned(),
                    name: "parts".to_owned(),
                },
            },
            None,
        )
        .unwrap();
    phone.hears("the new folder", |printer| {
        printer.files(0, 10).is_some_and(|files| files.total == 3)
    });

    let rows = printer.files(0, 10).unwrap().rows;
    let folder = rows.iter().find(|row| row.name == "parts").unwrap();
    let file = rows.iter().find(|row| row.name == "cube.gcode").unwrap();
    let has_download = |deeds: &[tiller_mobile::ShownFileDeed]| {
        deeds
            .iter()
            .any(|deed| deed.deed == PrinterFileDeed::Download)
    };

    assert!(folder.is_folder);
    assert!(folder.fetch.is_none());
    assert!(!has_download(&folder.deeds));

    assert!(!file.is_folder);
    assert!(file.fetch.is_some());
    assert!(has_download(&file.deeds));

    let several = printer.chosen_files(vec![
        "gcodes/cube.gcode".to_owned(),
        "gcodes/boat.gcode".to_owned(),
    ]);
    let one_file = printer.chosen_files(vec!["gcodes/cube.gcode".to_owned()]);
    let one_folder = printer.chosen_files(vec!["gcodes/parts".to_owned()]);

    assert!(!has_download(&several.deeds));
    assert!(!has_download(&one_file.deeds));
    assert!(!has_download(&one_folder.deeds));
}
