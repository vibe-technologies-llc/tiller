use std::f64::consts::PI;

use proptest::{prelude::*, sample::select, test_runner::Config};

use crate::{
    klipper::Motion,
    printer::{Call, GcodeState, Printer, Rect, Tool},
    render::{Rendered, render},
};

pub const ROUNDING: f64 = 0.002;
pub const LAST_DECIMAL: f64 = 0.001;
pub const HOP: f64 = 2.0;

#[derive(Clone, Debug)]
pub struct Settings {
    pub style: &'static str,
    pub length: f64,
    pub flow: f64,
    pub height: f64,
    pub margin: f64,
    pub bed_margin: f64,
    pub tip_distance: f64,
    pub retract: f64,
}

impl Settings {
    pub fn call(&self) -> Call {
        let Self {
            style,
            length,
            flow,
            height,
            margin,
            bed_margin,
            tip_distance,
            retract,
        } = self;

        let numbers = [
            ("LENGTH", length),
            ("FLOW", flow),
            ("HEIGHT", height),
            ("MARGIN", margin),
            ("BED_MARGIN", bed_margin),
            ("TIP_DISTANCE", tip_distance),
            ("RETRACT", retract),
        ];

        let mut call = Call::with(&[("STYLE", style)]);

        for (name, value) in numbers {
            call.params.insert(name.to_owned(), value.to_string());
        }

        call
    }

    fn least_half_width(&self, printer: &Printer, motion: &Motion) -> f64 {
        let volume = self.length * printer.tool().filament_area();

        if self.style == "blob" {
            (3.0 * volume / (2.0 * PI)).cbrt()
        } else {
            let longest_path_that_rounds_to_this: f64 = motion
                .deposits()
                .map(|stroke| stroke.travel() + LAST_DECIMAL)
                .sum();

            volume / longest_path_that_rounds_to_this / self.height / 2.0
        }
    }
}

pub fn settings() -> impl Strategy<Value = Settings> {
    (
        select(vec!["line", "blob"]),
        0.5..150.0,
        0.5..40.0,
        0.1..1.5,
        0.0..30.0,
        0.0..15.0,
        prop_oneof![Just(0.0), 0.1..120.0],
        prop_oneof![Just(0.0), 0.1..5.0],
    )
        .prop_map(
            |(style, length, flow, height, margin, bed_margin, tip_distance, retract)| Settings {
                style,
                length,
                flow,
                height,
                margin,
                bed_margin,
                tip_distance,
                retract,
            },
        )
}

fn beds() -> impl Strategy<Value = Printer> {
    let rectangular = (80.0..500.0, 80.0..500.0, -300.0..30.0, -300.0..30.0).prop_map(
        |(width, depth, left, front)| {
            let mut printer = Printer::cartesian(width, depth);

            printer.axis_minimum = [left, front, -2.0];
            printer.axis_maximum = [left + width, front + depth, 250.0];
            printer
        },
    );
    let round = (50.0..250.0, select(vec!["delta", "rotary_delta", "polar"])).prop_map(
        |(radius, kinematics)| {
            let mut printer = Printer::delta(radius);

            printer.kinematics = kinematics;

            if kinematics != "delta" {
                printer.cone_start_z = None;
            }

            printer
        },
    );

    prop_oneof![2 => rectangular, 1 => round]
}

fn tools() -> impl Strategy<Value = Tool> {
    (
        select(vec![0.25, 0.4, 0.6, 0.8, 1.2]),
        select(vec![1.75, 2.85]),
        any::<bool>(),
        select(vec![20.0, 50.0, 200.0]),
    )
        .prop_map(|(nozzle, filament, generous, longest_push)| {
            let mut tool = Tool::with_nozzle("extruder", nozzle);

            tool.filament = filament;
            tool.longest_push = longest_push;

            if generous {
                tool.max_cross_section = 5.0;
            }

            tool
        })
}

fn states() -> impl Strategy<Value = GcodeState> {
    (
        prop::array::uniform4(0.0..1.0),
        prop_oneof![Just([0.0; 3]), [-30.0..30.0, -30.0..30.0, -1.0..1.0],],
        any::<bool>(),
        any::<bool>(),
        0.5..2.0,
        0.5..1.5,
    )
        .prop_map(
            |(
                place,
                base,
                absolute_coordinates,
                absolute_extrude,
                speed_factor,
                extrude_factor,
            )| {
                GcodeState {
                    position: place,
                    base: [base[0], base[1], base[2], place[3] * -400.0],
                    absolute_coordinates,
                    absolute_extrude,
                    speed: 80.0,
                    speed_factor: speed_factor / 60.0,
                    extrude_factor,
                }
            },
        )
}

pub fn printers() -> impl Strategy<Value = Printer> {
    (beds(), tools(), states()).prop_map(|(mut printer, tool, mut state)| {
        let within = |axis: usize, share: f64| {
            let span = printer.axis_maximum[axis] - printer.axis_minimum[axis];
            printer.axis_minimum[axis] + span * share
        };

        if printer.is_round() {
            state.position = [0.0, 0.0, within(2, state.position[2]), state.position[3]];
        } else {
            state.position = [
                within(0, state.position[0]),
                within(1, state.position[1]),
                within(2, state.position[2]).min(200.0),
                state.position[3],
            ];
        }

        printer.tools = vec![tool];
        printer.gcode = state;
        printer
    })
}

pub fn plates() -> impl Strategy<Value = Vec<[f64; 4]>> {
    prop::collection::vec(prop::array::uniform4(0.0..1.0), 1..5)
}

pub fn reaches() -> impl Strategy<Value = [f64; 4]> {
    prop::array::uniform4(prop_oneof![Just(0.0), 0.1..60.0])
}

pub fn placed(printer: &Printer, shares: &[[f64; 4]], scale: f64) -> Vec<Rect> {
    let bed = bed_in_gcode_terms(printer);
    let span: [f64; 2] = std::array::from_fn(|axis| bed.maximum[axis] - bed.minimum[axis]);

    shares
        .iter()
        .map(|share| {
            let minimum: [f64; 2] =
                std::array::from_fn(|axis| bed.minimum[axis] + span[axis] * share[axis] * 0.95);
            let maximum = std::array::from_fn(|axis| {
                minimum[axis] + 1.0 + span[axis] * share[axis + 2] * scale
            });

            Rect::new(minimum, maximum)
        })
        .collect()
}

fn bed_in_gcode_terms(printer: &Printer) -> Rect {
    let base = printer.gcode.base;

    Rect::new(
        std::array::from_fn(|axis| printer.axis_minimum[axis] - base[axis]),
        std::array::from_fn(|axis| printer.axis_maximum[axis] - base[axis]),
    )
}

pub fn in_gcode_terms(area: Rect, printer: &Printer) -> Rect {
    let base = printer.gcode.base;

    Rect::new(
        std::array::from_fn(|axis| area.minimum[axis] - base[axis]),
        std::array::from_fn(|axis| area.maximum[axis] - base[axis]),
    )
}

pub fn assert_on_the_bed(printer: &Printer, area: &Rect, inset: f64) {
    if printer.is_round() {
        for corner in area.corners() {
            assert!(corner[0].hypot(corner[1]) <= printer.axis_maximum[0] - inset + ROUNDING);
        }
    } else {
        for axis in 0..2 {
            assert!(area.minimum[axis] >= printer.axis_minimum[axis] + inset - ROUNDING);
            assert!(area.maximum[axis] <= printer.axis_maximum[axis] - inset + ROUNDING);
        }
    }
}

pub fn assert_plain_numbers(rendered: &Rendered) {
    for line in &rendered.gcode {
        for word in line
            .strip_prefix("G1 ")
            .into_iter()
            .flat_map(|moves| moves.split(' '))
        {
            let (letter, number) = word.split_at(1);
            let digits = number.strip_prefix('-').unwrap_or(number);
            let (whole, decimals) = digits.split_once('.').unwrap_or((digits, "000"));

            assert!("XYZEF".contains(letter), "{line}");
            assert!(!whole.is_empty() && decimals.len() >= 3, "{line}");
            assert!(
                (whole.to_owned() + decimals)
                    .bytes()
                    .all(|byte| byte.is_ascii_digit())
            );
        }
    }
}

pub fn assert_restored(before: &GcodeState, after: &GcodeState) {
    let near = |left: f64, right: f64| (left - right).abs() < 0.000_001;

    assert_eq!(before.absolute_coordinates, after.absolute_coordinates);
    assert_eq!(before.absolute_extrude, after.absolute_extrude);
    assert_eq!(before.base[..3], after.base[..3]);
    assert!(near(before.speed, after.speed));
    assert!(near(before.speed_factor, after.speed_factor));
    assert!(near(before.extrude_factor, after.extrude_factor));
    assert!(near(before.gcode_position()[3], after.gcode_position()[3]));
}

fn assert_sound(printer: &Printer, settings: &Settings, call: &Call, parts: &[Rect]) -> bool {
    let rendered = render(printer, call);

    assert_eq!(rendered.refusal, None);
    assert_eq!(rendered.purged(), !rendered.says("nothing was purged"));

    if !rendered.purged() {
        return false;
    }

    assert_plain_numbers(&rendered);

    let motion = Motion::run(printer, &rendered.gcode).unwrap();
    let half_width = settings.least_half_width(printer, &motion);
    let floor = printer.gcode.base[2];

    assert_restored(&printer.gcode, &motion.state);

    assert!((motion.pushed() - settings.length - settings.tip_distance).abs() < ROUNDING);
    assert!((motion.pulled() - settings.retract).abs() < ROUNDING);

    assert_on_the_bed(
        printer,
        &motion.deposit_area(),
        settings.bed_margin + half_width,
    );

    for stroke in motion.deposits() {
        assert!(stroke.lowest() - floor >= settings.height - ROUNDING);
        assert!(stroke.lowest() - floor > 0.0);

        let flow = stroke.filament() * printer.tool().filament_area() / stroke.seconds();

        assert!(
            (flow / settings.flow - 1.0).abs() < 0.03,
            "{flow} {stroke:?}"
        );
    }

    for stroke in motion
        .strokes
        .iter()
        .filter(|stroke| stroke.moves_sideways())
    {
        let is_high = stroke.lowest() - floor >= settings.height + HOP - ROUNDING;

        for part in parts {
            let gap = in_gcode_terms(stroke.footprint(), printer).gap_to(part);

            assert!(
                is_high || gap >= settings.margin - ROUNDING,
                "{gap} {stroke:?}"
            );
        }
    }

    for part in parts {
        let gap = in_gcode_terms(motion.deposit_area(), printer).gap_to(part);

        assert!(gap >= settings.margin + half_width - ROUNDING, "{gap}");
    }

    true
}

pub fn thorough() -> Config {
    Config {
        cases: 512,
        failure_persistence: None,
        ..Config::default()
    }
}

#[test]
fn a_line_of_a_quarter_of_a_millimetre_is_sound_though_its_ends_are_rounded() {
    let mut printer = Printer::cartesian(80.0, 80.0);
    let mut tool = Tool::with_nozzle("extruder", 1.2);

    tool.longest_push = 20.0;
    printer.tools = vec![tool];

    let settings = Settings {
        style: "line",
        length: 0.5,
        flow: 0.5,
        height: 1.243_458_185_922_285,
        margin: 0.0,
        bed_margin: 0.0,
        tip_distance: 0.0,
        retract: 0.0,
    };

    assert!(assert_sound(&printer, &settings, &settings.call(), &[]));
}

proptest! {
    #![proptest_config(thorough())]

    #[test]
    fn a_purge_beside_labelled_parts_is_sound(
        printer in printers(),
        settings in settings(),
        shares in plates(),
        scale in select(vec![0.05, 0.3, 1.0]),
    ) {
        let parts = placed(&printer, &shares, scale);

        assert_sound(&printer.with_parts(&parts), &settings, &settings.call(), &parts);
    }

    #[test]
    fn a_purge_beside_measured_bounds_is_sound(
        printer in printers(),
        settings in settings(),
        shares in plates(),
    ) {
        let part = placed(&printer, &shares[..1], 0.4)[0];
        let from_the_macro = settings.call().measured("plates/benchy.gcode", part);
        let labelled = printer.clone().with_parts(&[part]);

        assert_eq!(
            render(&printer, &from_the_macro),
            render(&labelled, &settings.call())
        );
    }

    #[test]
    fn a_purge_beside_a_brim_no_label_knows_of_is_sound(
        printer in printers(),
        settings in settings(),
        shares in plates(),
        reaches in reaches(),
        scale in select(vec![0.05, 0.3]),
    ) {
        let parts = placed(&printer, &shares, scale);
        let brim = Rect::around(parts.iter().flat_map(Rect::corners)).grown(reaches);
        let call = settings.call().measured("plates/benchy.gcode", brim);

        assert_sound(&printer.with_parts(&parts), &settings, &call, &[brim]);
    }

    #[test]
    fn labels_and_the_same_bounds_measured_purge_where_labels_alone_do(
        printer in printers(),
        settings in settings(),
        shares in plates(),
        scale in select(vec![0.05, 0.3, 1.0]),
    ) {
        let parts = placed(&printer, &shares, scale);
        let outline = Rect::around(parts.iter().flat_map(Rect::corners));
        let printer = printer.with_parts(&parts);
        let measured = settings.call().measured("plates/benchy.gcode", outline);

        assert_eq!(render(&printer, &measured), render(&printer, &settings.call()));
    }

    #[test]
    fn a_purge_without_a_known_part_is_sound(printer in printers(), settings in settings()) {
        assert_sound(&printer, &settings, &settings.call(), &[]);
    }

    #[test]
    fn a_part_with_room_around_it_is_always_purged(
        width in 200.0..400.0,
        depth in 200.0..400.0,
        origin in [-200.0..0.0, -200.0..0.0],
        size in [5.0..60.0, 5.0..60.0],
        style in select(vec!["line", "blob"]),
        length in 5.0..40.0,
    ) {
        let mut printer = Printer::cartesian(width, depth);

        printer.axis_minimum = [origin[0], origin[1], 0.0];
        printer.axis_maximum = [origin[0] + width, origin[1] + depth, 200.0];
        printer.gcode.position = [origin[0] + 1.0, origin[1] + 1.0, 5.0, 0.0];

        let minimum = [origin[0] + 50.0, origin[1] + 50.0];
        let part = Rect::new(minimum, [minimum[0] + size[0], minimum[1] + size[1]]);
        let settings = Settings {
            style,
            length,
            flow: 12.0,
            height: 0.8,
            margin: 10.0,
            bed_margin: 5.0,
            tip_distance: 0.0,
            retract: 0.5,
        };

        assert!(assert_sound(&printer.with_parts(&[part]), &settings, &settings.call(), &[part]));
    }
}
