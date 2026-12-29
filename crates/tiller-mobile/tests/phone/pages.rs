use std::time::Duration;

use tiller_client::BedShape;
use tiller_mobile::{
    Pressed, PrinterAction, PrinterArea, PrinterConnection, PrinterFileDeed, PrinterFileWork,
    ShownCameraFeed,
};
use tiller_protocol::objects::{BED_MESH, BedMesh, BedMeshSettings};

use crate::bench::{Bench, Kind, PATIENCE, Phone};

const PICTURE_SIZE: (f64, f64) = (300.0, 200.0);
const MOVES_IN_A_BIG_PIECE: usize = 2_000_000;
const UNTIL_THE_DECODING_HAS_BEGUN: Duration = Duration::from_millis(100);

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

    assert_eq!(one.first_row, 0);
    assert_eq!(rest.first_row, 1);
    assert_eq!(one.rows.len(), 1);
    assert_eq!(one.rows.len() + rest.rows.len(), one.total_rows as usize);
    assert!(one.flatness.is_some());
    assert_eq!(one.scale.len(), 3);
    assert_eq!(one.rows[0].shades.len(), one.rows[0].heights.len());
    assert_eq!(
        one.rows[0].spoken,
        format!("y {}: {}", one.rows[0].name, one.rows[0].heights.join(", "))
    );
    assert!(
        one.rows[0]
            .shades
            .iter()
            .all(|shade| shade.is_some_and(|shade| shade < 17))
    );
    assert_ne!(one.profiles.len(), 0);
}

#[test]
fn a_drawn_place_on_the_bed_mesh_reads_like_the_shape() {
    for kind in [
        Kind::default(),
        Kind {
            round_bed: Some(100.0),
            ..Kind::default()
        },
    ] {
        let bench = Bench::of(kind);
        let phone = Phone::connected(&bench);
        let printer = &phone.printer;

        printer.read_bed_mesh();
        phone.hears_of(PrinterArea::BedMesh);

        let measure = printer.bed_mesh(0, 100).measure.remove(0).button.action;

        assert_eq!(press_and_agree(printer, measure), Pressed::Sent);

        phone.sees_in_time(&bench, "a mesh", |printer| {
            printer.bed_mesh(0, 1).total_rows > 1
        });

        let status = bench.klipper.status();
        let raw_mesh: BedMesh =
            serde_json::from_value(status.raw(BED_MESH).unwrap().clone()).unwrap();
        let settings: BedMeshSettings = status.setting(BED_MESH).unwrap_or_default();

        let shape = BedShape::read(&raw_mesh, &settings).unwrap();
        let total_rows = u32::try_from(shape.rows()).unwrap();
        let total_columns = u32::try_from(shape.columns()).unwrap();
        let piece = printer.bed_mesh(2, 2);

        assert_eq!(piece.first_row, 2);

        let mut unprobed = 0;

        for row in 0..shape.rows() {
            let from_front = shape.rows() - 1 - row;

            for column in 0..shape.columns() {
                let got = printer
                    .bed_mesh_reading(u32::try_from(row).unwrap(), u32::try_from(column).unwrap());

                if let Some(expected) = shape.reading([column, from_front]) {
                    let got = got.unwrap();

                    assert_eq!(got.place, expected.place);
                    assert_eq!(got.height, expected.height);
                    assert_eq!(got.raw, expected.raw);
                    assert_eq!(got.spoken, expected.in_words());
                } else {
                    unprobed += 1;

                    assert_eq!(got, None);
                }
            }
        }

        if kind.round_bed.is_some() {
            assert!(unprobed > 0);
        } else {
            assert_eq!(unprobed, 0);
        }

        assert_eq!(printer.bed_mesh_reading(total_rows, 0), None);
        assert_eq!(printer.bed_mesh_reading(0, total_columns), None);
        assert_eq!(printer.bed_mesh_reading(u32::MAX, 0), None);
        assert_eq!(printer.bed_mesh_reading(0, u32::MAX), None);

        let clear = printer.bed_mesh(0, 1).clear.action;

        assert_eq!(press_and_agree(printer, clear), Pressed::Sent);

        phone.sees_in_time(&bench, "no mesh", |printer| {
            printer.bed_mesh(0, 1).total_rows == 0
        });

        assert_eq!(printer.bed_mesh_reading(0, 0), None);
    }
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

    let load = printer.load_viewed_file().unwrap();

    assert_eq!(load.address(), "/server/files/gcodes/part-01.gcode");

    load.read(cube().into_bytes());
    load.has_read_all();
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
fn a_fetch_that_was_refused_cut_or_called_off_is_said_and_can_be_done_again() {
    let (_bench, phone) = with_files();
    let printer = &phone.printer;
    let title = || printer.viewer().blank.unwrap().title;

    printer
        .view_file(Some("gcodes/part-01.gcode".to_owned()))
        .unwrap();
    phone.hears("the file to load", |printer| {
        printer
            .viewer()
            .blank
            .is_some_and(|blank| blank.load.is_some())
    });

    let refused = printer.load_viewed_file().unwrap();

    refused.was_refused(404, Vec::new());

    let blank = printer.viewer().blank.unwrap();

    assert_eq!(blank.words, "The file is not on the printer any more.");
    assert_eq!(blank.load.unwrap().label, "Try again");

    let cut = printer.load_viewed_file().unwrap();

    cut.read(cube().into_bytes());
    cut.was_cut();
    cut.has_read_all();

    assert_eq!(title(), "part-01.gcode was not read");
    assert!(printer.viewer().open.is_none());

    let stopped = printer.load_viewed_file().unwrap();

    assert!(printer.viewer().blank.unwrap().reading.is_some());

    stopped.call_off();

    assert_eq!(title(), "part-01.gcode");
    assert!(printer.viewer().blank.unwrap().reading.is_none());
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
fn a_camera_of_another_streamer_is_listed_with_its_paths() {
    let bench = Bench::start();

    bench.add_camera_of_another_streamer("bed");

    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.read_cameras();
    phone.sees_in_time(&bench, "the camera", |printer| {
        !printer.cameras().cameras.is_empty()
    });

    let camera = printer.cameras().cameras.remove(0);
    let ShownCameraFeed::Pictures { stream } = camera.feed else {
        panic!("{:?}", camera.feed);
    };

    assert_eq!(camera.name, "bed");
    assert_eq!(stream.address, "http://127.0.0.1/webcam/?action=stream");
    assert_eq!(
        camera.snapshot.unwrap().address,
        "http://127.0.0.1/webcam/?action=snapshot"
    );
    assert_eq!(camera.switch, None);
}

#[test]
fn a_camera_of_our_own_is_put_on_and_switched_off() {
    let bench = Bench::of(Kind {
        has_a_computer: true,
        ..Kind::default()
    });
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.read_cameras();
    phone.sees_in_time(&bench, "the test picture on offer", |printer| {
        printer
            .cameras()
            .test_picture
            .is_some_and(|offered| offered.button.refused.is_none())
    });

    let put_on = printer.cameras().test_picture.unwrap().button.action;

    assert_eq!(press_and_agree(printer, put_on), Pressed::Sent);

    phone.sees_in_time(&bench, "the camera", |printer| {
        printer
            .cameras()
            .cameras
            .first()
            .is_some_and(|camera| camera.switch.is_some() && camera.is_on)
    });

    let switch = printer.cameras().cameras.remove(0).switch.unwrap();

    assert_eq!(press_and_agree(printer, switch.action), Pressed::Sent);

    phone.sees_in_time(&bench, "the camera off", |printer| {
        printer
            .cameras()
            .cameras
            .first()
            .is_some_and(|camera| !camera.is_on)
    });
}

#[test]
fn a_time_lapse_film_is_listed() {
    let bench = Bench::start();

    bench.write_film("timelapse_benchy.mp4");

    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.read_timelapse(12);
    phone.sees_in_time(&bench, "the film", |printer| {
        !printer.timelapse().films.is_empty()
    });

    let film = printer.timelapse().films.remove(0);

    assert_eq!(film.path, "timelapse/timelapse_benchy.mp4");
    assert!(film.is_a_video);
}

#[test]
fn the_load_of_the_computer_and_what_can_be_updated_are_listed() {
    let bench = Bench::of(Kind {
        has_a_computer: true,
        ..Kind::default()
    });
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.read_machine();
    phone.sees_in_time(&bench, "the load", |printer| {
        !printer.machine().load.is_empty()
    });
    phone.sees_in_time(&bench, "what can be updated", |printer| {
        printer
            .machine()
            .updates
            .is_some_and(|updates| !updates.rows.is_empty())
    });

    let updates = printer.machine().updates.unwrap();

    assert!(updates.rows.iter().any(|row| row.name == "tiller"));
}

#[test]
fn what_is_long_is_decoded_without_holding_up_the_stop() {
    let (bench, phone) = with_files();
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

    let load = printer.load_viewed_file().unwrap();
    let piece = "G1 X10 Y10 E1\nG1 X0 Y0 E1\n".repeat(MOVES_IN_A_BIG_PIECE);

    let decoding = std::thread::spawn(move || load.read(piece.into_bytes()));

    std::thread::sleep(UNTIL_THE_DECODING_HAS_BEGUN);

    let _a_snapshot = (printer.standing(), printer.viewer(), printer.temperatures());

    assert_eq!(printer.emergency_stop(), Pressed::Sent);
    assert!(!decoding.is_finished());

    bench.klipper_is_stopped();
    decoding.join().unwrap();
}

#[test]
fn what_was_handed_over_for_another_file_is_not_shown() {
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

    let older = printer.load_viewed_file().unwrap();
    let newer = printer.load_viewed_file().unwrap();

    older.read(cube().into_bytes());
    older.has_read_all();

    assert!(printer.viewer().open.is_none());

    printer
        .view_file(Some("gcodes/part-02.gcode".to_owned()))
        .unwrap();
    newer.read(cube().into_bytes());
    newer.has_read_all();

    assert!(printer.viewer().open.is_none());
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
            "lights" => drop(printer.lights(296.0)),
            "machine" => drop(printer.machine()),
            "settings" => drop(printer.settings()),
            other => panic!("no snapshot for the page {other}"),
        }
    }
}

#[test]
fn a_power_device_that_does_not_answer_can_be_switched_either_way() {
    let bench = Bench::of(Kind {
        has_a_silent_plug: true,
        ..Kind::default()
    });
    let phone = Phone::connected(&bench);
    let printer = &phone.printer;

    printer.read_machine();
    phone.sees_in_time(&bench, "the silent plug", |printer| {
        printer
            .machine()
            .power
            .is_some_and(|devices| devices[0].trouble.is_some())
    });

    let plug = printer.machine().power.unwrap().remove(0);
    let labels: Vec<_> = plug.buttons.iter().map(|button| &button.label).collect();

    assert_eq!(plug.is_on, None);
    assert_eq!(labels, ["Switch plug on", "Switch plug off"]);
    assert!(plug.buttons.iter().all(|button| button.refused.is_none()));

    let on = printer.press(plug.buttons[0].action.clone(), None).unwrap();
    let off = printer.press(plug.buttons[1].action.clone(), None).unwrap();

    assert_eq!(on, Pressed::Sent);
    assert!(matches!(off, Pressed::Asks { question } if question.title == "Switch plug off?"));
}

#[test]
fn a_running_or_past_print_names_the_file_to_view_and_the_viewer_marks_a_lost_link() {
    let mut bench = Bench::start();
    let gcode = format!(
        "G28\nM83\n;TYPE:Outer wall\nG1 Z0.2\n{}",
        "G1 X100 Y0 E1 F300\nG1 X0 Y0 E1\n".repeat(40)
    );

    bench.write_gcode("bracket.gcode", &gcode);

    let phone = Phone::connected(&bench);
    let printer = &phone.printer;
    let start = PrinterAction::Start {
        file: "bracket.gcode".to_owned(),
    };

    assert_eq!(press_and_agree(printer, start), Pressed::Sent);

    phone.sees_in_time(&bench, "the running print", |printer| {
        printer
            .job()
            .job
            .is_some_and(|job| job.is_under_way && job.viewing.is_some())
    });

    let running = printer.job().job.unwrap();

    assert_eq!(running.viewing.as_deref(), Some("gcodes/bracket.gcode"));
    assert_eq!(running.view_label, "View toolpaths");

    printer.view_file(running.viewing).unwrap();
    phone.hears("the file offered to load", |printer| {
        printer
            .viewer()
            .blank
            .is_some_and(|blank| blank.load.is_some())
    });

    let load = printer.load_viewed_file().unwrap();

    load.read(gcode.into_bytes());
    load.has_read_all();
    phone.hears("the open file", |printer| printer.viewer().open.is_some());

    assert!(!printer.viewer().is_old);

    while phone.heard.try_recv().is_ok() {}

    bench.server_leaves();

    let mut viewer_told = false;

    while !(viewer_told && printer.viewer().is_old) {
        viewer_told |= phone
            .heard
            .recv_timeout(PATIENCE)
            .unwrap()
            .contains(&PrinterArea::Viewer);
    }

    assert!(viewer_told);
    assert!(printer.viewer().is_old);
    assert_eq!(printer.job().job.unwrap().viewing, None);

    bench.server_returns();
    printer.check_now();
    phone.hears("the connection back", |printer| {
        !printer.viewer().is_old && printer.job().job.is_some_and(|job| job.viewing.is_some())
    });

    assert_eq!(
        press_and_agree(printer, PrinterAction::Cancel),
        Pressed::Sent
    );

    printer.read_history(20);
    phone.sees_in_time(&bench, "the ended print in the history", |printer| {
        printer
            .history(0, 10)
            .rows
            .first()
            .is_some_and(|print| !print.is_under_way)
    });

    let id = printer.history(0, 10).rows.remove(0).id;

    printer.open_print(id);
    phone.sees_in_time(&bench, "the past print's details", |printer| {
        printer
            .print_details()
            .and_then(|details| details.print)
            .is_some()
    });

    let past = printer.print_details().unwrap().print.unwrap();

    assert_eq!(past.viewing.as_deref(), Some("gcodes/bracket.gcode"));
    assert_eq!(past.view_label, "View toolpaths");

    printer.open_folder("gcodes".to_owned()).unwrap();
    phone.hears("the file in its folder", |printer| {
        printer.files(0, 1).is_some_and(|files| files.total == 1)
    });

    let delete = PrinterAction::Files {
        work: PrinterFileWork::Delete {
            items: vec!["gcodes/bracket.gcode".to_owned()],
        },
    };

    assert_eq!(press_and_agree(printer, delete), Pressed::Sent);

    phone.sees_in_time(&bench, "the deleted file no longer offered", |printer| {
        printer
            .print_details()
            .and_then(|details| details.print)
            .is_some_and(|about| about.viewing.is_none() && about.again.is_none())
    });

    let gone = printer.print_details().unwrap().print.unwrap();

    assert_eq!(gone.viewing, None);
    assert!(gone.not_again.is_some());
}

#[test]
fn the_machine_page_says_where_klipper_is_set_up() {
    let bench = Bench::start();
    let phone = Phone::connected(&bench);

    phone.printer.read_machine();
    phone.hears("where Klipper is set up", |printer| {
        printer
            .machine()
            .notes
            .iter()
            .any(|note| note.title == "Set up Klipper" && note.words.contains("website"))
    });
}
