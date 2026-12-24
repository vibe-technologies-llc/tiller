use tiller_mobile::{
    Pressed, PrinterAction, PrinterArea, PrinterConnection, PrinterFileDeed, PrinterFileWork,
};

use crate::bench::{Bench, Phone};

const PICTURE_SIZE: (f64, f64) = (300.0, 200.0);

fn cube() -> String {
    let layer = "G1 X10 Y0 E1 F1200\nG1 X10 Y10 E1\nG1 X0 Y10 E1\nG1 X0 Y0 E1\n";

    format!("G28\nM83\n;TYPE:External perimeter\nG1 Z0.2\n{layer}G1 Z0.4\n{layer}")
}

fn with_files() -> (Bench, Phone) {
    let bench = Bench::start();

    for number in 0..30 {
        bench.write_gcode(&format!("part-{number:02}.gcode"), &cube());
    }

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

#[test]
fn a_folder_of_many_files_comes_in_pieces() {
    let (_bench, phone) = with_files();
    let printer = &phone.printer;

    assert_eq!(printer.files(0, 10), None);

    printer.open_folder("gcodes".to_owned()).unwrap();
    phone.hears("the files", |printer| {
        printer.files(0, 1).is_some_and(|files| files.total == 30)
    });

    let first = printer.files(0, 10).unwrap();
    let last = printer.files(25, 10).unwrap();

    assert_eq!(first.rows.len(), 10);
    assert_eq!(last.rows.len(), 5);
    assert!(
        last.rows
            .iter()
            .all(|row| first.rows.iter().all(|other| other.path != row.path))
    );

    printer.search_files("part-07".to_owned());
    phone.hears("what was found", |printer| {
        printer.files(0, 10).is_some_and(|files| files.total == 1)
    });
}

#[test]
fn a_file_is_queued_and_printed_and_the_history_keeps_it() {
    let (bench, phone) = with_files();
    let printer = &phone.printer;

    printer.open_folder("gcodes".to_owned()).unwrap();
    printer.read_queue();
    printer.read_history(20);
    phone.hears("the files", |printer| {
        printer.files(0, 1).is_some_and(|files| files.total == 30)
    });

    let file = printer.files(0, 1).unwrap().rows.remove(0);
    let enqueue = file
        .deeds
        .iter()
        .find(|deed| deed.deed == PrinterFileDeed::Enqueue)
        .and_then(|deed| deed.action.clone())
        .unwrap();

    assert_eq!(
        enqueue,
        PrinterAction::Files {
            work: PrinterFileWork::Enqueue {
                files: vec![file.path.clone()]
            }
        }
    );
    assert_eq!(press_and_agree(printer, enqueue), Pressed::Sent);

    phone.hears("the queue", |printer| printer.queue(0, 10).total == 1);

    let queue = printer.queue(0, 10);
    let head = queue.head.unwrap();

    assert_eq!(queue.rows[0].name, file.name);
    assert_eq!(press_and_agree(printer, head.button.action), Pressed::Sent);

    phone.sees_in_time(&bench, "the print in the history", |printer| {
        let history = printer.history(0, 10);

        history
            .rows
            .first()
            .is_some_and(|print| !print.is_under_way)
    });

    let history = printer.history(0, 10);

    assert_eq!(history.total, 1);
    assert_eq!(history.rows[0].name, file.name);
    assert!(history.rows[0].delete.is_some());
}

#[test]
fn the_bed_is_measured_and_its_mesh_comes_row_by_row() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.read_bed_mesh();
    phone.hears_of(PrinterArea::BedMesh);

    let measure = printer.bed_mesh(0, 100).measure.remove(0).button.action;

    assert_eq!(press_and_agree(printer, measure), Pressed::Sent);

    phone.sees_in_time(&bench, "a mesh", |printer| {
        printer.bed_mesh(0, 1).total_rows > 1
    });

    let one = printer.bed_mesh(0, 1);
    let rest = printer.bed_mesh(1, 100);

    assert_eq!(one.rows.len(), 1);
    assert_eq!(one.rows.len() + rest.rows.len(), one.total_rows as usize);
    assert!(one.flatness.is_some());
    assert_ne!(one.profiles.len(), 0);
}

#[test]
fn a_file_is_shown_layer_by_layer_from_the_bytes_the_app_fetched() {
    let (_bench, phone) = with_files();
    let printer = &phone.printer;

    printer
        .view_file(Some("gcodes/part-01.gcode".to_owned()))
        .unwrap();
    phone.hears("the file to load", |printer| {
        printer
            .viewer()
            .blank
            .is_some_and(|blank| blank.load.is_some())
    });

    let fetch = printer.load_viewed_file().unwrap();

    assert_eq!(fetch, "/server/files/gcodes/part-01.gcode");

    printer.viewer_read(cube().into_bytes());
    printer.viewer_has_read_all();
    phone.hears("the layers", |printer| printer.viewer().layers == 2);

    let open = printer.viewer().open.unwrap();

    assert!(open.layer.starts_with("Layer 2 of 2"));
    assert_ne!(open.legend.len(), 0);

    printer.viewer_go_to_layer(0);
    phone.hears("the lower layer", |printer| {
        printer.viewer().layer_number == 0
    });
}

#[test]
fn cameras_the_time_lapse_the_machine_and_the_curves_are_told_by_their_areas() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.read_cameras();
    printer.read_timelapse(12);
    printer.read_machine();
    printer.read_temperature_curves();
    phone.sees_in_time(&bench, "cameras", |printer| {
        printer.cameras().blank.is_some()
    });
    phone.sees_in_time(&bench, "the time-lapse", |printer| {
        printer.timelapse().switch.is_some()
    });
    phone.sees_in_time(&bench, "the computer", |printer| {
        let machine = printer.machine();

        machine.about.is_some() && !machine.computer_buttons.is_empty()
    });
    phone.sees_in_time(&bench, "curves", |printer| {
        let curves = printer
            .temperature_curves(PICTURE_SIZE.0, PICTURE_SIZE.1, 600)
            .unwrap();

        curves.lines.iter().any(|line| !line.readings.is_empty())
    });

    assert!(printer.temperature_curves(f64::NAN, 200.0, 600).is_err());
}

#[test]
fn the_settings_of_the_printer_are_shown_and_changed() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.read_settings();
    phone.hears("the settings", |printer| {
        printer.settings().refused.is_none() && !printer.settings().themes.is_empty()
    });

    let settings = printer.settings();
    let fahrenheit = settings.units[0].choices[1].choose.action.clone();

    assert!(settings.themes.iter().all(|theme| theme.tokens.len() == 24));
    assert_eq!(press_and_agree(printer, fahrenheit), Pressed::Sent);

    phone.hears("degrees Fahrenheit", |printer| {
        printer.settings().units[0].choices[1].is_on
    });
}

#[test]
fn every_page_has_a_snapshot() {
    let phone = Bench::start().phone();
    let printer = &phone.printer;

    for page in tiller_mobile::pages() {
        match page.slug.as_str() {
            "dashboard" => drop(printer.temperatures()),
            "files" => drop(printer.files(0, 1)),
            "queue" => drop(printer.queue(0, 1)),
            "history" => drop(printer.history(0, 1)),
            "console" => drop(printer.console(1)),
            "bed-mesh" => drop(printer.bed_mesh(0, 1)),
            "viewer" => drop(printer.viewer()),
            "cameras" => drop(printer.cameras()),
            "timelapse" => drop(printer.timelapse()),
            "machine" => drop(printer.machine()),
            "settings" => drop(printer.settings()),
            other => panic!("no snapshot for the page {other}"),
        }
    }
}
