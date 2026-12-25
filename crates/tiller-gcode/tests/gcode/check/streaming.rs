use std::{
    fmt::Write,
    io::{self, Read},
    ops::ControlFlow,
};

use tiller_gcode::{
    GcodeError,
    check::{Printer, Progress, Report, Tests, check_file},
};

use super::shared::{READY, REFERENCE, all_told, assert_nothing_found, printer, with};

const MEBIBYTE: usize = 1024 * 1024;
const LARGE: usize = 3 * MEBIBYTE;
const LONGEST_LINE: usize = 64 * 1024;

struct Layers {
    layer: u32,
    of: u32,
    text: String,
    at: usize,
}

impl Layers {
    fn new(of: u32) -> Self {
        Self {
            layer: 0,
            of,
            text: READY.to_owned(),
            at: 0,
        }
    }

    fn write_the_next(&mut self) {
        self.at = 0;
        self.text.clear();

        if self.layer == self.of {
            self.text.push_str("TURN_OFF_HEATERS\nG1 X300\n");
        } else if self.layer < self.of {
            let z = 0.2 + f64::from(self.layer) * 0.001;

            writeln!(self.text, ";LAYER_CHANGE\nG1 Z{z:.3} F9000").unwrap();

            for step in 0..400 {
                let x = 20 + step % 100;
                let y = 20 + step % 97;

                writeln!(self.text, "G1 X{x}.{step:03} Y{y}.5 E.0{step:03}").unwrap();
            }
        }

        self.layer += 1;
    }
}

impl Read for Layers {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.at == self.text.len() {
            self.write_the_next();
        }

        let rest = &self.text.as_bytes()[self.at..];
        let length = rest.len().min(buffer.len());

        buffer[..length].copy_from_slice(&rest[..length]);
        self.at += length;

        Ok(length)
    }
}

fn check_layers(
    printer: &Printer,
    of: u32,
    on_progress: impl FnMut(Progress) -> ControlFlow<()>,
) -> Report {
    check_file(
        Layers::new(of),
        &REFERENCE,
        printer,
        Tests::default(),
        on_progress,
    )
    .unwrap()
}

#[test]
fn a_large_file_is_checked_in_one_pass_and_tells_how_far_it_is() {
    let printer = with(
        "extruder",
        serde_json::json!({"nozzle_diameter": 0.4, "max_temp": 280.0, "max_extrude_cross_section": 50.0}),
    );
    let mut last = Progress::default();

    let report = check_layers(&printer, 340, |progress| {
        assert!(progress.bytes > last.bytes);
        assert!(progress.lines >= last.lines);

        last = progress;
        ControlFlow::Continue(())
    });

    assert!(report.bytes > LARGE as u64);
    assert_eq!((report.lines, report.bytes), (last.lines, last.bytes));
    assert!(report.is_complete);
    assert_eq!(
        all_told(&report),
        ["136686 ends x1 X 300 mm is out of reach"]
    );
}

#[test]
fn a_check_stops_when_it_is_told_to() {
    let mut told = 0;

    let report = check_layers(&printer(), u32::MAX, |_| {
        told += 1;

        if told == 3 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });

    assert_eq!(told, 3);
    assert!(!report.is_complete);

    assert_nothing_found(&report);
}

#[test]
fn many_different_troubles_are_counted_and_not_all_kept() {
    let mut gcode = String::new();

    for number in 0..5000 {
        writeln!(gcode, "SOMETHING_{number} X=1").unwrap();
    }

    let report = super::shared::check(&gcode);

    assert_eq!(report.findings.len() as u64 + report.left_out, 5000);
    assert!(report.findings.len() <= 200);
    assert!(report.not_followed.len() <= 12);
}

#[test]
fn a_line_without_an_end_is_passed_over_and_counted() {
    let endless = "G1 X9999 ".repeat(LONGEST_LINE);
    let gcode = format!("G28\n{endless}\nG1 X251\n");

    let report = super::shared::check(&gcode);

    assert_eq!(report.lines_too_long, 1);
    assert_eq!(all_told(&report), ["3 ends x1 X 251 mm is out of reach"]);
    assert!(report.summary().contains("1 line was too long to be read."));
}

#[test]
fn a_file_that_cannot_be_read_says_so() {
    struct Broken;

    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::ErrorKind::PermissionDenied.into())
        }
    }

    let failed = check_file(Broken, &REFERENCE, &printer(), Tests::default(), |_| {
        ControlFlow::Continue(())
    });

    assert!(matches!(failed, Err(GcodeError::Read(_))));
}
