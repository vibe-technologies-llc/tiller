use std::{
    fmt::Write as _,
    fs,
    time::{Duration, Instant},
};

use tiller_mobile::{
    MobileError, Pressed, PrinterArea, PrinterPictureArea, PrinterViewerColours, PrinterViewerStep,
    ShownViewerPicture,
};

use crate::bench::{Bench, PATIENCE, Phone};

const PANEL: [u8; 3] = [0x13, 0x13, 0x13];
const SMALL: PrinterPictureArea = PrinterPictureArea {
    width_pixels: 400,
    height_pixels: 400,
    density: 2.0,
};
const LARGE: PrinterPictureArea = PrinterPictureArea {
    width_pixels: 4096,
    height_pixels: 2048,
    density: 2.0,
};
const A_WHILE: Duration = Duration::from_millis(100);

fn colours() -> PrinterViewerColours {
    PrinterViewerColours {
        panel: "#131313".to_owned(),
        border: "#2e2e2e".to_owned(),
        muted: "#a3a3a3".to_owned(),
        text: "#ededed".to_owned(),
    }
}

fn square() -> String {
    "M83\n;TYPE:Outer wall\nG1 Z0.2\nG1 X50 Y50\nG1 X150 Y50 E1\nG1 X150 Y150 E1\n\
     G1 X50 Y150 E1\nG1 X50 Y50 E1\nG1 Z0.4\nG1 X50 Y50\nG1 X150 Y150 E1\nG1 X150 Y60\nG1 X120 Y60 E1\n"
        .to_owned()
}

fn one_large_layer() -> String {
    let mut gcode = "M83\n;TYPE:Outer wall\nG1 Z0.2\n".to_owned();

    for line in 0..40_000 {
        let at = f64::from(line % 1000) / 10.0;

        writeln!(
            gcode,
            "G1 X50 Y{:.1} E1\nG1 X150 Y{:.1} E1",
            50.0 + at,
            150.0 - at
        )
        .unwrap();
    }

    gcode
}

fn many_layers_under_a_small_one() -> String {
    let mut gcode = "M83\n;TYPE:Sparse infill\n".to_owned();

    for layer in 1..=400 {
        writeln!(gcode, "G1 Z{:.1}", f64::from(layer) * 0.2).unwrap();

        for line in 0..150 {
            let across = f64::from(line) / 1.5;

            writeln!(
                gcode,
                "G1 X50 Y{across:.1} E1\nG1 X150 Y{:.1} E1",
                150.0 - across
            )
            .unwrap();
        }
    }

    gcode.push_str(";TYPE:Outer wall\nG1 Z80.2\nG1 X90 Y90\nG1 X110 Y110 E1\n");
    gcode
}

fn load(phone: &Phone, name: &str, gcode: &str) {
    let printer = &phone.printer;

    printer.view_file(Some(format!("gcodes/{name}"))).unwrap();
    phone.hears("the file to load", |printer| {
        printer
            .viewer()
            .blank
            .is_some_and(|blank| blank.load.is_some())
    });

    let load = printer.load_viewed_file().unwrap();

    load.read(gcode.as_bytes().to_vec());
    load.has_read_all();
    phone.hears("the layers", |printer| printer.viewer().open.is_some());
}

fn with_file(name: &str, gcode: &str) -> (Bench, Phone) {
    let bench = Bench::start();

    bench.write_gcode(name, gcode);

    let phone = Phone::connected(&bench);

    load(&phone, name, gcode);
    (bench, phone)
}

fn whole_picture(phone: &Phone, what: &str, differs_from: Option<&[u8]>) -> ShownViewerPicture {
    phone.hears(what, |printer| {
        printer.picture().is_some_and(|picture| {
            picture.is_whole && differs_from.is_none_or(|before| before != picture.pixels)
        })
    });

    phone.printer.picture().unwrap()
}

fn pixel(picture: &ShownViewerPicture, x: u32, y: u32) -> [u8; 4] {
    let at = (y * picture.width + x) as usize * 4;

    picture.pixels[at..at + 4].try_into().unwrap()
}

fn painter_threads() -> usize {
    fs::read_dir("/proc/self/task")
        .unwrap()
        .filter_map(|task| fs::read_to_string(task.ok()?.path().join("comm")).ok())
        .filter(|name| name.trim() == "tiller-painter")
        .count()
}

fn no_painter_is_left() {
    let end = Instant::now() + PATIENCE;

    while painter_threads() > 0 {
        assert!(Instant::now() < end, "a painter thread is still there");

        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn the_picture_of_a_layer_has_ink_where_the_lines_are() {
    let (_bench, phone) = with_file("square.gcode", &square());
    let printer = &phone.printer;

    assert_eq!(printer.picture(), None);
    assert_eq!(painter_threads(), 0);

    printer.show_picture(SMALL, colours()).unwrap();
    phone.hears_of(PrinterArea::Picture);

    let top = whole_picture(&phone, "the top layer", None);

    printer.viewer_go_to_layer(0);

    let first = whole_picture(&phone, "the first layer", Some(&top.pixels));
    let legend = printer.viewer().open.unwrap().legend;
    let ink = u32::from_str_radix(legend[0].colour.trim_start_matches('#'), 16).unwrap();
    let [_, red, green, blue] = ink.to_be_bytes();

    assert_ne!(red, blue);
    assert_eq!((first.width, first.height), (400, 400));
    assert_eq!(first.pixels.len(), 400 * 400 * 4);
    assert!(
        first
            .pixels
            .iter()
            .skip(3)
            .step_by(4)
            .all(|alpha| *alpha == 255)
    );

    assert_eq!(pixel(&first, 24, 240), [red, green, blue, 255]);
    assert_eq!(pixel(&first, 376, 240), [red, green, blue, 255]);
    assert_eq!(pixel(&first, 240, 24), [red, green, blue, 255]);
    assert_eq!(pixel(&first, 240, 240), [PANEL[0], PANEL[1], PANEL[2], 255]);
}

#[test]
fn turning_stepping_and_fingers_each_make_another_picture() {
    let (_bench, phone) = with_file("square.gcode", &square());
    let printer = &phone.printer;

    printer.show_picture(SMALL, colours()).unwrap();

    let flat = whole_picture(&phone, "the picture", None);

    printer.viewer_face(1);

    let in_space = whole_picture(&phone, "the print in space", Some(&flat.pixels));

    assert_eq!(printer.viewer().open.unwrap().face.chosen, 1);

    printer.viewer_step(PrinterViewerStep::Left);

    let turned = whole_picture(&phone, "the turned print", Some(&in_space.pixels));

    printer.viewer_take(1, 100.0, 200.0);
    printer.viewer_move(1, 260.0, 200.0);
    printer.viewer_let_go(1);

    let dragged = whole_picture(&phone, "the dragged print", Some(&turned.pixels));

    printer.viewer_step(PrinterViewerStep::Closer);

    let closer = whole_picture(&phone, "the closer print", Some(&dragged.pixels));

    printer.viewer_show_moves(true);

    assert_ne!(
        whole_picture(&phone, "the moves", Some(&closer.pixels)).pixels,
        closer.pixels
    );
}

#[test]
fn what_cannot_be_painted_is_refused() {
    let bench = Bench::start();
    let phone = bench.phone();
    let printer = &phone.printer;
    let area = |width_pixels, height_pixels, density| PrinterPictureArea {
        width_pixels,
        height_pixels,
        density,
    };

    for unfit in [area(0, 10, 1.0), area(5000, 10, 1.0), area(4096, 4096, 1.0)] {
        assert!(matches!(
            printer.show_picture(unfit, colours()),
            Err(MobileError::NotAPictureSize { .. })
        ));
    }

    for unfit in [
        area(10, 10, 0.0),
        area(10, 10, f64::NAN),
        area(10, 10, 11.0),
    ] {
        assert!(matches!(
            printer.show_picture(unfit, colours()),
            Err(MobileError::NotANumber)
        ));
    }

    let no_colour = PrinterViewerColours {
        muted: "grey".to_owned(),
        ..colours()
    };

    assert!(matches!(
        printer.show_picture(SMALL, no_colour),
        Err(MobileError::NotAColour { .. })
    ));
    assert_eq!(painter_threads(), 0);
}

#[test]
fn the_stop_goes_out_while_a_large_layer_is_painted() {
    let (bench, phone) = with_file("large.gcode", &one_large_layer());
    let printer = &phone.printer;

    printer.show_picture(LARGE, colours()).unwrap();
    std::thread::sleep(A_WHILE);

    let _a_snapshot = (printer.standing(), printer.viewer(), printer.temperatures());

    assert_eq!(printer.emergency_stop(), Pressed::Sent);

    bench.klipper_is_stopped();

    assert_eq!(printer.picture(), None);
    assert_eq!(painter_threads(), 1);
}

#[test]
fn a_newer_wish_drops_the_painting_under_way() {
    let (_bench, phone) = with_file("tall.gcode", &many_layers_under_a_small_one());
    let printer = &phone.printer;

    printer.viewer_face(1);
    printer.show_picture(LARGE, colours()).unwrap();
    phone.hears("the quick picture", |printer| {
        printer.picture().is_some_and(|picture| !picture.is_whole)
    });
    std::thread::sleep(A_WHILE);

    assert!(!printer.picture().unwrap().is_whole);

    printer.show_picture(SMALL, colours()).unwrap();
    phone.hears("the newer picture", |printer| {
        let picture = printer.picture().unwrap();

        assert!(!(picture.is_whole && picture.width == LARGE.width_pixels));
        picture.width == SMALL.width_pixels
    });

    assert_eq!(whole_picture(&phone, "the whole of it", None).width, 400);
}

#[test]
fn another_file_ends_the_painting_and_only_its_own_picture_follows() {
    let (bench, phone) = with_file("large.gcode", &one_large_layer());
    let printer = &phone.printer;

    bench.write_gcode("square.gcode", &square());
    printer.show_picture(LARGE, colours()).unwrap();
    std::thread::sleep(A_WHILE);

    assert_eq!(painter_threads(), 1);

    printer
        .view_file(Some("gcodes/square.gcode".to_owned()))
        .unwrap();

    assert_eq!(printer.picture(), None);

    no_painter_is_left();

    printer.show_picture(SMALL, colours()).unwrap();

    assert_eq!(printer.picture(), None);

    load(&phone, "square.gcode", &square());
    printer.viewer_go_to_layer(0);

    let picture = whole_picture(&phone, "the other file", None);

    assert_eq!((picture.width, picture.height), (400, 400));
    assert_eq!(
        pixel(&picture, 240, 240),
        [PANEL[0], PANEL[1], PANEL[2], 255]
    );

    printer.view_file(None).unwrap();

    assert_eq!(
        whole_picture(&phone, "the open file while none is named", None).pixels,
        picture.pixels
    );

    printer
        .view_file(Some("gcodes/square.gcode".to_owned()))
        .unwrap();

    assert_eq!(
        whole_picture(&phone, "the same file again", None).pixels,
        picture.pixels
    );

    printer.close_picture();

    assert_eq!(printer.picture(), None);

    no_painter_is_left();
}

#[test]
fn disconnecting_or_letting_go_in_the_middle_ends_the_painting() {
    let (_bench, phone) = with_file("large.gcode", &one_large_layer());

    phone.printer.show_picture(LARGE, colours()).unwrap();
    std::thread::sleep(A_WHILE);

    assert_eq!(painter_threads(), 1);

    phone.printer.disconnect();

    no_painter_is_left();

    assert_eq!(phone.printer.picture(), None);

    phone.printer.show_picture(LARGE, colours()).unwrap();
    std::thread::sleep(A_WHILE);

    assert_eq!(painter_threads(), 1);

    drop(phone);
    no_painter_is_left();
}
