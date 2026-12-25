use tiller_gcode::check::{
    Check, Looked, RenderedLine, Rendering, Report, Tests, TriedOut, check_macro,
};

use super::shared::{REFERENCE, all_told, printer};

fn check_with(gcode: &str, rendering: &Rendering) -> Report {
    check_macro(gcode, rendering, &REFERENCE, &printer(), Tests::default())
}

fn plainly(gcode: &str) -> Report {
    check_with(gcode, &Rendering::NotHere)
}

#[test]
fn a_broken_template_is_found_and_a_whole_one_is_not() {
    let cases = [
        (
            "{% if params.A %}\nG28\n",
            "The template is broken",
            1,
            "“if” begins a part",
            "{% if params.A %}\nG28\n{% elif params.B %}\nM84\n{% else %}\n{% endif %}\n",
        ),
        (
            "G28\n{% endfor %}\n",
            "The template is broken",
            2,
            "“endfor” stands",
            "{% for x in [1, 2] %}\nG28\n{% endfor %}\n",
        ),
        (
            "G28\nG1 X{params.X\nM84\n",
            "The template is broken",
            2,
            "never closed",
            "G28\nG1 X{params.X}\n{% set a = {\n  'b': 1,\n} %}\nM84\n",
        ),
        (
            "{% set x %}\nG28\n",
            "The template is broken",
            1,
            "“set” begins a part",
            "{% set x = 5 %}\n{% set y %}6{% endset %}\n",
        ),
        (
            "{% if a %}{% for b in c %}{% endif %}\n",
            "The template is broken",
            1,
            "“endif” stands",
            "{%- if a -%}{%+ for b in c %}{% endfor %}{% endif %}\n",
        ),
    ];

    for (broken, title, line, words, whole) in cases {
        let report = plainly(broken);
        let [found] = report.findings.as_slice() else {
            panic!("{broken} is told {:?}", all_told(&report));
        };

        assert_eq!(found.problem.title(), title);
        assert_eq!(found.first.as_ref().unwrap().line, line);
        assert!(
            found.problem.explanation().contains(words),
            "{}",
            found.problem.explanation()
        );
        assert_eq!(all_told(&plainly(whole)), Vec::<String>::new(), "{whole}");
    }
}

#[test]
fn what_stands_plainly_in_a_macro_is_checked_and_what_depends_is_left_alone() {
    let gcode = "{% set heat = params.HEAT|default(300)|int %}\nM104 S{heat}\nM140 S150\nG1 X{x} E500 F{speed}\nG1 X10,5\nM84\nG1 Z5\nSAVE_CONFIG\nM104 S200\n";

    let report = plainly(gcode);

    assert_eq!(
        all_told(&report),
        [
            "3 ends x1 150 °C is too hot for the bed",
            "5 ends x1 X of G1 is “10,5”, not a number",
        ]
    );
    assert_eq!(report.tried_out, TriedOut::NotHere);
    assert!(report.summary().contains("only what stands in it plainly"));
    assert!(
        report
            .checks
            .contains(&(Check::HeatLeftOn, Looked::OnlyInAFile))
    );
}

#[test]
fn a_rendering_from_elsewhere_is_told_at_the_lines_it_came_from() {
    let gcode = "{% for z in [5, 300] %}\n  G1 Z{z}\n{% endfor %}\nG28 X0 Q5,5";

    let rendering = Rendering::Done(
        [("G28", 4), ("G90", 4), ("  G1 Z5", 2), ("  G1 Z300", 2)]
            .map(|(text, written_in_line)| RenderedLine {
                text: text.to_owned(),
                written_in_line,
            })
            .into(),
    );

    let sent = serde_json::to_string(&rendering).unwrap();
    let report = check_with(gcode, &serde_json::from_str(&sent).unwrap());

    let [found] = report.findings.as_slice() else {
        panic!("{:?}", all_told(&report));
    };
    let place = found.first.as_ref().unwrap();

    assert_eq!(all_told(&report), ["2 ends? x1 Z 300 mm is out of reach"]);
    assert_eq!((place.starts_at, place.range.clone()), (24, 2..9));
    assert_eq!(report.tried_out, TriedOut::WithDefaults);
}

fn tried_out_as_it_stands(gcode: &str) -> Report {
    let lines = (1..)
        .zip(gcode.lines())
        .map(|(written_in_line, text)| RenderedLine {
            text: text.to_owned(),
            written_in_line,
        })
        .collect();

    check_with(gcode, &Rendering::Done(lines))
}

#[test]
fn a_macro_that_does_not_home_and_leaves_an_axis_is_told_so_as_possible() {
    let cases = [
        ("G90\nG1 Z255\n", "2 ends? x1 Z 255 mm is out of reach"),
        (
            "G90\nG1 X-20 F3000\n",
            "2 ends? x1 X -20 mm is out of reach",
        ),
        (
            "G91\nG1 Z10\nG90\nG1 Z190\nG91\nG1 Z15\n",
            "6 ends? x1 Z 205 mm is out of reach",
        ),
        (
            "SET_GCODE_OFFSET Z=6\nG90\nG1 Z195\n",
            "3 ends? x1 Z 201 mm is out of reach",
        ),
        (
            "SAVE_GCODE_STATE NAME=x\nG90\nG1 Z5\nRESTORE_GCODE_STATE NAME=x\nG90\nG1 Z255\n",
            "6 ends? x1 Z 255 mm is out of reach",
        ),
    ];

    for (gcode, told) in cases {
        assert_eq!(all_told(&tried_out_as_it_stands(gcode)), [told], "{gcode}");
        assert_eq!(all_told(&plainly(gcode)), Vec::<String>::new(), "{gcode}");
    }
}

#[test]
fn a_macro_is_not_told_to_leave_an_axis_where_it_moves_the_origin_or_does_not_say_how_it_counts() {
    let cases = [
        "G1 Z255\n",
        "G91\nG1 Z255\n",
        "G90\nG1 X10 Y10 Z190\n",
        "G92 Z0\nG90\nG1 Z255\n",
        "G92\nG90\nG1 X255\n",
        "SET_GCODE_OFFSET Z=-60\nG90\nG1 Z255\n",
        "RESTORE_GCODE_STATE NAME=of_somebody_else\nG90\nG1 Z255\n",
    ];

    for gcode in cases {
        let report = tried_out_as_it_stands(gcode);

        assert_eq!(all_told(&report), Vec::<String>::new(), "{gcode}");
    }
}

#[cfg(feature = "rendering")]
mod tried_out {
    use tiller_gcode::check::render_macro;

    use super::*;
    use crate::check::shared::settings;

    fn render(gcode: &str) -> Rendering {
        let mut settings = settings();

        settings["gcode_macro TRIED"] = serde_json::json!({
            "variable_height": "12.5",
            "variable_places": "[[1, 2], [3, 4]]",
            "variable_name": "'a name'",
            "gcode": gcode,
        });

        render_macro("tried", gcode, &settings)
    }

    fn text_of(gcode: &str) -> Vec<(String, u64)> {
        match render(gcode) {
            Rendering::Done(lines) => lines
                .into_iter()
                .map(|line| (line.text.trim().to_owned(), line.written_in_line))
                .collect(),
            other => panic!("{gcode} became {other:?}"),
        }
    }

    #[test]
    fn a_macro_is_rendered_as_klipper_does_it_with_its_variables_and_a_pretend_printer() {
        let cases = [
            ("G1 Z{height}", "G1 Z12.5"),
            ("G1 X{places[1][0]}", "G1 X3"),
            ("M117 {name.upper()}", "M117 A NAME"),
            (
                "G1 X{printer.toolhead.axis_maximum.x} Y{printer.toolhead.axis_maximum[1]}",
                "G1 X250.0 Y210.0",
            ),
            (
                "G1 F{printer.configfile.settings.printer.max_velocity * 60}",
                "G1 F18000.0",
            ),
            ("G1 Z{printer['gcode_macro TRIED'].height}", "G1 Z12.5"),
            ("M104 S{params.HEAT|default(210)|int}", "M104 S210"),
            (
                "M118 {'xyz' in printer.toolhead.homed_axes} {rawparams}",
                "M118 True",
            ),
            (
                "{action_respond_info('hello')}M118 {printer.idle_timeout.state}",
                "M118 Ready",
            ),
            ("G1 X{% if params.A %}1{% else %}2{% endif %}", "G1 X2"),
        ];

        for (gcode, expected) in cases {
            assert_eq!(text_of(gcode), [(expected.to_owned(), 1)], "{gcode}");
        }
    }

    #[test]
    fn every_line_knows_where_it_was_written() {
        let gcode = "{% set list = [\n  1,\n  2] %}\nG28 # home\n{% for x in list %}\nG1 X{x}\n{% endfor %}\nG1 Y1\n{%- if true %} Z2{% endif %}\nM84";

        assert_eq!(
            text_of(gcode),
            [
                ("G28".to_owned(), 4),
                ("G1 X1".to_owned(), 6),
                ("G1 X2".to_owned(), 6),
                ("G1 Y1 Z2".to_owned(), 8),
                ("M84".to_owned(), 10),
            ]
        );
    }

    #[test]
    fn what_only_shows_when_tried_out_is_found_as_possible() {
        let gcode =
            "G28\nG90\n{% set top = printer.toolhead.axis_maximum.z %}\nG1 Z{top + 5}\nM104 S300\n";

        let report = check_with(gcode, &render(gcode));

        assert_eq!(
            all_told(&report),
            [
                "4 ends? x1 Z 205 mm is out of reach",
                "5 ends x1 300 °C is too hot for the nozzle",
            ]
        );
        assert!(report.summary().contains("tried out once"));
    }

    #[test]
    fn a_macro_that_cannot_be_tried_out_says_why_and_is_checked_plainly() {
        let needs_a_parameter = "M104 S{params.HEAT|int}\nM140 S150\n";
        let refuses =
            "{% if not params.A %}{action_raise_error('A is missing')}{% endif %}\nM140 S150\n";
        let never_ends = "{% for a in range(100000) %}{% for b in range(100000) %}{% endfor %}{% endfor %}\nM140 S150\n";

        for (gcode, why) in [
            (needs_a_parameter, "could not be tried out"),
            (refuses, "says “A is missing”"),
            (never_ends, "could not be tried out"),
        ] {
            let report = check_with(gcode, &render(gcode));

            assert_eq!(
                all_told(&report),
                ["2 ends x1 150 °C is too hot for the bed"],
                "{gcode}"
            );
            assert!(report.summary().contains(why), "{}", report.summary());
            assert!(report.summary().contains("only what stands in it plainly"));
        }
    }

    #[test]
    fn a_template_nobody_can_read_is_only_possibly_broken() {
        let gcode = "G28\nG1 X{5 +* 3}\n";

        let report = check_with(gcode, &render(gcode));

        assert_eq!(all_told(&report), ["2 ends? x1 The template is broken"]);
    }

    #[test]
    fn a_template_that_multiplies_a_text_does_not_fill_the_memory() {
        let gcode = "M117 {'a' * 100000000000}";

        assert!(matches!(render(gcode), Rendering::Failed { .. }));
    }
}
