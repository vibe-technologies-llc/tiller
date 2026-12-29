use proptest::{prelude::*, sample::select};
use serde_json::json;

use crate::{
    bed_mesh::{MeshSection, MeshShape, Probed},
    printer::{Call, Printer, Rect},
    render::{Rendered, render_mesh},
    soundness::{ROUNDING, placed, plates, printers, reaches, thorough},
};

const SPACING_ROUNDED_DOWN: f64 = 0.01;

fn probe(printer: &Printer, call: &Call) -> (Rendered, Probed) {
    let rendered = render_mesh(printer, call);
    let outlines = printer.outlines();

    assert_eq!(rendered.refusal, None);

    let [line] = rendered.gcode.as_slice() else {
        panic!("one line was expected: {rendered:?}");
    };

    let probed = printer
        .mesh
        .as_ref()
        .unwrap()
        .calibrate(line, outlines.as_deref())
        .unwrap();

    (rendered, probed)
}

fn is_whole(rendered: &Rendered) -> bool {
    rendered.gcode == ["BED_MESH_CALIBRATE"]
}

fn assert_inside_the_configured_mesh(section: &MeshSection, probed: &Probed) {
    for point in &probed.points {
        match section.shape {
            MeshShape::Rectangular { area, .. } => assert!(area.contains(*point, ROUNDING)),

            MeshShape::Round { origin, radius, .. } => {
                let distance = (point[0] - origin[0]).hypot(point[1] - origin[1]);

                assert!(distance <= radius + ROUNDING, "{distance} {radius}");
            }
        }
    }
}

fn assert_covers(printer: &Printer, probed: &Probed, parts: &[Rect]) {
    let base = printer.gcode.base;
    let part = Rect::around(parts.iter().flat_map(Rect::corners));

    let (area, count) = match (printer.mesh.as_ref().unwrap().shape, probed.shape) {
        (MeshShape::Rectangular { area, .. }, MeshShape::Rectangular { count, .. }) => {
            (area, count[0].max(count[1]))
        }

        (MeshShape::Round { origin, radius, .. }, MeshShape::Round { count, .. }) => (
            Rect::new(
                origin.map(|middle| middle - radius),
                origin.map(|middle| middle + radius),
            ),
            count,
        ),
        shapes => panic!("the shape has changed: {shapes:?}"),
    };
    let slack = f64::from(count) * SPACING_ROUNDED_DOWN + 0.1 + ROUNDING;

    for corner in part.corners() {
        let reachable = std::array::from_fn(|axis| {
            (corner[axis] + base[axis]).clamp(area.minimum[axis], area.maximum[axis])
        });

        assert!(
            probed.covered.contains(reachable, slack),
            "{reachable:?} {probed:?}"
        );
    }
}

fn assert_sound(printer: &Printer, call: &Call, parts: &[Rect]) -> bool {
    let section = printer.mesh.as_ref().unwrap();

    let (rendered, probed) = probe(printer, call);
    let is_whole = is_whole(&rendered);

    assert_inside_the_configured_mesh(section, &probed);

    assert_eq!(probed.profile.as_deref() == Some("default"), is_whole);
    assert_eq!(rendered.says("probing the whole mesh"), is_whole);

    if !parts.is_empty() {
        assert_covers(printer, &probed, parts);
    }

    is_whole
}

fn shapes(printer: &Printer) -> BoxedStrategy<MeshShape> {
    let Printer {
        axis_minimum,
        axis_maximum,
        ..
    } = printer;
    let minimum = [axis_minimum[0], axis_minimum[1]];

    let size = [axis_maximum[0] - minimum[0], axis_maximum[1] - minimum[1]];
    let middle = [minimum[0] + size[0] / 2.0, minimum[1] + size[1] / 2.0];

    let half = size[0].min(size[1]) / 2.0;
    let radius = if printer.is_round() {
        axis_maximum[0]
    } else {
        half
    };

    let round = (0.6..1.0, select(vec![3_u32, 5, 7, 9, 15]), -0.1..0.1).prop_map(
        move |(share, count, aside)| {
            let aside = if share > 0.85 { 0.0 } else { aside * half };

            MeshShape::Round {
                origin: [middle[0] + aside, middle[1] - aside],
                radius: radius * share,
                count,
            }
        },
    );
    let rectangular = (prop::array::uniform4(0.0..0.2), [3_u32..16, 3_u32..16])
        .prop_filter("Klipper refuses it", |(_, count)| {
            count[0].max(count[1]) <= 6 || count[0].min(count[1]) >= 4
        })
        .prop_map(move |(inset, count)| MeshShape::Rectangular {
            area: Rect::new(
                std::array::from_fn(|axis| minimum[axis] + size[axis] * inset[axis]),
                std::array::from_fn(|axis| minimum[axis] + size[axis] * (1.0 - inset[axis + 2])),
            ),
            count,
        });

    prop_oneof![round, rectangular].boxed()
}

fn meshed_printers() -> impl Strategy<Value = Printer> {
    printers()
        .prop_flat_map(|printer| {
            let shapes = shapes(&printer);

            (
                Just(printer),
                shapes,
                prop::option::of(0.0..10.0),
                prop::collection::vec(prop::array::uniform4(0.0..1.0), 0..3),
                prop::option::of([0.0..1.0, 0.0..1.0]),
            )
        })
        .prop_map(|(mut printer, shape, margin, faulty, reference)| {
            let on_the_bed = |axis: usize, share: f64| {
                let span = printer.axis_maximum[axis] - printer.axis_minimum[axis];
                printer.axis_minimum[axis] + span * share
            };

            let mut section = MeshSection::new(shape);

            section.adaptive_margin = margin;
            section.zero_reference =
                reference.map(|share| [on_the_bed(0, share[0]), on_the_bed(1, share[1])]);
            section.faulty = faulty
                .iter()
                .map(|share| {
                    let corner = [on_the_bed(0, share[0]), on_the_bed(1, share[1])];

                    Rect::new(
                        corner,
                        [corner[0] + share[2] * 60.0, corner[1] + share[3] * 60.0],
                    )
                })
                .collect();

            printer.mesh = Some(section);
            printer
        })
        .prop_filter("the whole mesh cannot be probed", |printer| {
            let section = printer.mesh.as_ref().unwrap();

            section.calibrate("BED_MESH_CALIBRATE", None).is_ok()
        })
}

fn calls() -> impl Strategy<Value = Call> {
    prop::option::of(0.0..40.0).prop_map(|margin: Option<f64>| {
        margin.map_or_else(Call::default, |margin| {
            Call::with(&[("MARGIN", &margin.to_string())])
        })
    })
}

fn ordinary() -> Printer {
    let mut printer = Printer::cartesian(235.0, 235.0);

    printer.mesh = Some(MeshSection::rectangular([15.0; 2], [220.0; 2], [5, 5]));
    printer
}

fn assert_refused(rendered: &Rendered, words: &str) {
    let refusal = rendered.refusal.as_deref().unwrap_or_default();

    assert!(refusal.starts_with("TILLER_MESH: "), "{rendered:?}");
    assert!(refusal.contains(words), "{rendered:?}");
    assert!(!rendered.purged());
}

proptest! {
    #![proptest_config(thorough())]

    #[test]
    fn a_mesh_around_labelled_parts_is_sound(
        printer in meshed_printers(),
        call in calls(),
        shares in plates(),
        scale in select(vec![0.0, 0.05, 0.3, 1.0]),
    ) {
        let parts = placed(&printer, &shares, scale);

        assert_sound(&printer.with_parts(&parts), &call, &parts);
    }

    #[test]
    fn a_mesh_around_measured_bounds_is_sound(
        printer in meshed_printers(),
        call in calls(),
        shares in plates(),
        scale in select(vec![0.0, 0.05, 0.4]),
    ) {
        let part = placed(&printer, &shares[..1], scale)[0];

        assert_sound(&printer, &call.measured("plates/benchy.gcode", part), &[part]);
    }

    #[test]
    fn a_mesh_around_a_brim_no_label_knows_of_is_sound(
        printer in meshed_printers(),
        call in calls(),
        shares in plates(),
        reaches in reaches(),
        scale in select(vec![0.0, 0.05, 0.3]),
    ) {
        let parts = placed(&printer, &shares, scale);
        let brim = Rect::around(parts.iter().flat_map(Rect::corners)).grown(reaches);
        let call = call.measured("plates/benchy.gcode", brim);

        assert_sound(&printer.with_parts(&parts), &call, &[brim]);
    }

    #[test]
    fn a_mesh_beside_a_prime_tower_is_the_one_without_it(
        printer in meshed_printers(),
        call in calls(),
        shares in plates(),
        reaches in reaches(),
        scale in select(vec![0.0, 0.05, 0.3]),
        is_labelled in any::<bool>(),
    ) {
        let parts = placed(&printer, &shares, scale);
        let outline = Rect::around(parts.iter().flat_map(Rect::corners));
        let alone = call.clone().measured("plates/benchy.gcode", outline);
        let with_a_tower = call
            .measured("plates/benchy.gcode", outline.grown(reaches))
            .without_tower(outline);
        let printer = if is_labelled { printer.with_parts(&parts) } else { printer };

        assert_sound(&printer, &with_a_tower, &parts);
        assert_eq!(render_mesh(&printer, &with_a_tower), render_mesh(&printer, &alone));
    }

    #[test]
    fn labels_and_the_same_bounds_measured_probe_what_labels_alone_do(
        printer in meshed_printers(),
        call in calls(),
        shares in plates(),
        scale in select(vec![0.0, 0.05, 0.3, 1.0]),
    ) {
        let parts = placed(&printer, &shares, scale);
        let outline = Rect::around(parts.iter().flat_map(Rect::corners));
        let printer = printer.with_parts(&parts);

        assert_eq!(
            render_mesh(&printer, &call.clone().measured("plates/benchy.gcode", outline)),
            render_mesh(&printer, &call)
        );
    }

    #[test]
    fn a_mesh_without_a_known_part_is_the_whole_one(
        printer in meshed_printers(),
        call in calls(),
    ) {
        assert!(assert_sound(&printer, &call, &[]));
    }

    #[test]
    fn a_part_in_the_middle_is_never_answered_with_the_whole_mesh(
        size in [1.0..60.0, 1.0..60.0],
        moved in [-20.0..20.0, -20.0..20.0],
        count in 3_u32..10,
        is_round in any::<bool>(),
        is_labelled in any::<bool>(),
    ) {
        let part = Rect::new([90.0; 2], [90.0 + size[0], 90.0 + size[1]]);
        let mut printer = Printer::cartesian(235.0, 235.0);
        let mut call = Call::default();

        printer.gcode.base[..2].copy_from_slice(&moved);
        printer.mesh = Some(MeshSection::new(if is_round {
            MeshShape::Round {
                origin: [117.5; 2],
                radius: 110.0,
                count: count + 1 - count % 2,
            }
        } else {
            MeshShape::Rectangular {
                area: Rect::new([10.0; 2], [225.0; 2]),
                count: [count; 2],
            }
        }));

        if is_labelled {
            printer = printer.with_parts(&[part]);
        } else {
            call = call.measured("plates/benchy.gcode", part);
        }

        assert!(!assert_sound(&printer, &call, &[part]));
    }

    #[test]
    fn a_circle_never_loses_a_row_to_rounding(
        size in [20.0..180.0, 20.0..180.0],
        middle in [-10.0..10.0, -10.0..10.0],
        half_count in 3_u32..16,
    ) {
        let part = Rect::new(
            std::array::from_fn(|axis| middle[axis] - size[axis] / 2.0),
            std::array::from_fn(|axis| middle[axis] + size[axis] / 2.0),
        );
        let mut printer = Printer::delta(170.0).with_parts(&[part]);

        printer.mesh = Some(MeshSection::round(160.0, 2 * half_count + 1));

        assert!(!assert_sound(&printer, &Call::default(), &[part]));
    }
}

#[test]
fn labelled_parts_on_a_rectangular_mesh_are_left_to_klippers_own_adaptation() {
    let part = Rect::new([80.0, 90.0], [120.0, 150.0]);
    let printer = ordinary().with_parts(&[part]);

    let (rendered, probed) = probe(&printer, &Call::with(&[("MARGIN", "5")]));

    assert_eq!(
        rendered.gcode,
        ["BED_MESH_CALIBRATE ADAPTIVE=1 ADAPTIVE_MARGIN=5.000"]
    );
    assert_eq!(probed.bounds, Rect::new([75.0, 85.0], [125.0, 155.0]));
    assert_eq!(probed.points.len(), 9);
}

#[test]
fn measured_bounds_are_passed_as_the_area_and_leave_the_default_profile_alone() {
    let part = Rect::new([80.0, 90.0], [120.0, 200.0]);
    let call = Call::with(&[("MARGIN", "5")]).measured("plates/benchy.gcode", part);

    let rendered = render_mesh(&ordinary(), &call);

    assert_eq!(
        rendered.gcode,
        [
            "BED_MESH_CALIBRATE PROFILE=tiller_part MESH_MIN=75.000,85.000 \
             MESH_MAX=125.000,205.000 PROBE_COUNT=3,3"
        ]
    );
}

#[test]
fn a_brim_past_the_outlines_is_probed_as_an_area_that_klippers_own_adaptation_would_miss() {
    let part = Rect::new([80.0, 90.0], [120.0, 150.0]);
    let printer = ordinary().with_parts(&[part]);
    let call = Call::with(&[("MARGIN", "5")])
        .measured("plates/benchy.gcode", part.grown([15.0, 0.0, 15.0, 20.0]));

    let (rendered, probed) = probe(&printer, &call);

    assert_eq!(probed.bounds, Rect::new([60.0, 85.0], [140.0, 175.0]));
    assert_eq!(probed.profile.as_deref(), Some("tiller_part"));
    assert!(!rendered.gcode[0].contains("ADAPTIVE"));
}

#[test]
fn a_moved_origin_moves_the_mesh_with_the_part() {
    let part = Rect::new([80.0, 90.0], [120.0, 150.0]);
    let mut printer = ordinary().with_parts(&[part]);

    printer.gcode.base = [30.0, -20.0, 0.0, 0.0];

    let (_, probed) = probe(&printer, &Call::default());

    assert_eq!(probed.bounds, Rect::new([110.0, 70.0], [150.0, 130.0]));
}

#[test]
fn the_margin_configured_for_klipper_is_the_usual_one() {
    let part = Rect::new([80.0; 2], [120.0; 2]);
    let mut printer = ordinary().with_parts(&[part]);

    let mut without = printer.clone();

    printer.mesh.as_mut().unwrap().adaptive_margin = Some(7.0);
    without.mesh.as_mut().unwrap().adaptive_margin = None;

    let (_, probed) = probe(&printer, &Call::default());
    let (_, bare) = probe(&without, &Call::default());

    assert_eq!(probed.bounds, Rect::new([73.0; 2], [127.0; 2]));
    assert_eq!(bare.bounds, part);
}

#[test]
fn a_tiny_part_is_given_room_enough_to_probe() {
    let part = Rect::new([100.0; 2], [101.0; 2]);
    let printer = ordinary().with_parts(&[part]);

    let (_, probed) = probe(&printer, &Call::default());

    assert_eq!(probed.bounds, Rect::new([95.5; 2], [105.5; 2]));
}

#[test]
fn a_part_beside_the_mesh_is_answered_with_the_whole_one() {
    let part = Rect::new([1.0, 80.0], [14.0, 120.0]);
    let printer = ordinary().with_parts(&[part]);

    let (rendered, _) = probe(&printer, &Call::default());

    assert!(is_whole(&rendered));
    assert!(rendered.says("too near its edge"));
}

#[test]
fn a_delta_probes_a_circle_around_the_part() {
    let part = Rect::new([-30.0, -40.0], [10.0, -10.0]);
    let mut printer = Printer::delta(110.0);

    printer.mesh = Some(MeshSection::round(100.0, 9));

    let labelled = printer.clone().with_parts(&[part]);
    let measured = Call::default().measured("plates/benchy.gcode", part);

    let (by_labels, probed) = probe(&labelled, &Call::default());
    let (by_bounds, _) = probe(&printer, &measured);

    assert_eq!(by_labels, by_bounds);
    assert_eq!(probed.points.len(), 5);
    assert_eq!(
        by_labels.gcode,
        ["BED_MESH_CALIBRATE PROFILE=tiller_part MESH_RADIUS=25.0 \
             MESH_ORIGIN=-10.000,-25.000 ROUND_PROBE_COUNT=3"]
    );
}

#[test]
fn a_faulty_region_that_swallows_the_part_is_answered_with_the_whole_mesh() {
    let part = Rect::new([80.0; 2], [100.0; 2]);
    let mut printer = ordinary().with_parts(&[part]);

    printer.mesh.as_mut().unwrap().faulty = vec![Rect::new([70.0; 2], [110.0; 2])];

    let (rendered, _) = probe(&printer, &Call::default());

    assert!(is_whole(&rendered));
    assert!(rendered.says("a faulty region is in the way"));
}

#[test]
fn an_outline_klipper_would_fall_over_is_answered_with_the_whole_mesh() {
    let good = json!([[80.0, 80.0], [120.0, 80.0], [100.0, 120.0]]);

    for wrong in [
        json!({"name": "GHOST"}),
        json!({"name": "EMPTY", "polygon": []}),
        json!({"name": "TEXT", "polygon": [["80", 80.0], [90.0, "nan"]]}),
        json!({"name": "FAR", "polygon": [[80.0, 80.0], [1e300, 90.0]]}),
    ] {
        let mut printer = ordinary();

        printer.objects = Some(json!([{"name": "GOOD", "polygon": good}, wrong]));

        let rendered = render_mesh(&printer, &Call::default());

        assert!(is_whole(&rendered), "{rendered:?}");
        assert!(rendered.says("nothing says where the part is"));
    }
}

#[test]
fn bounds_measured_from_another_file_are_not_probed() {
    let part = Rect::new([80.0; 2], [120.0; 2]);
    let call = Call::default().measured("benchy.gcode", part);

    assert!(is_whole(&render_mesh(&ordinary(), &call)));
}

#[test]
fn a_printer_without_a_bed_mesh_is_refused_in_words() {
    let printer = Printer::cartesian(235.0, 235.0);

    assert_refused(
        &render_mesh(&printer, &Call::default()),
        "there is no [bed_mesh]",
    );
}

#[test]
fn an_unhomed_printer_is_refused_in_words() {
    for homed in ["", "xy", "xz", "yz"] {
        let mut printer = ordinary();

        printer.homed_axes = homed;

        assert_refused(&render_mesh(&printer, &Call::default()), "home all axes");
    }
}

#[test]
fn a_paused_print_is_not_probed_around() {
    for paused in ordinary().paused_in_every_way() {
        assert_refused(&render_mesh(&paused, &Call::default()), "a print is paused");
    }

    let [by_macro, _] = ordinary().paused_in_every_way();

    assert_refused(&render_mesh(&by_macro, &Call::default()), "CLEAR_PAUSE");
}

#[test]
fn a_margin_that_is_no_sensible_number_is_refused() {
    for value in ["nan", "inf", "-1", "", "wide", "1e9"] {
        let rendered = render_mesh(&ordinary(), &Call::with(&[("MARGIN", value)]));

        assert_refused(&rendered, "MARGIN must be a number");
    }
}

#[test]
fn cartographer_and_scanner_receive_only_parameters_their_plugin_takes() {
    const CARTOGRAPHER_PARAMS: [&str; 14] = [
        "METHOD",
        "MESH_MIN",
        "MESH_MAX",
        "PROBE_COUNT",
        "ADAPTIVE",
        "ADAPTIVE_MARGIN",
        "PROFILE",
        "SAVE",
        "DIRECTION",
        "PATH",
        "SPEED",
        "HEIGHT",
        "RUNS",
        "MAX_CORNER_RADIUS",
    ];
    const SCANNER_PARAMS: [&str; 13] = [
        "METHOD",
        "MESH_MIN",
        "MESH_MAX",
        "PROBE_COUNT",
        "PROFILE",
        "RELATIVE_REFERENCE_INDEX",
        "ADAPTIVE",
        "ADAPTIVE_MARGIN",
        "PROBE_SPEED",
        "SPEED",
        "RUNS",
        "CLUSTER_SIZE",
        "FILENAME",
    ];

    let param_names = |line: &str| -> Vec<String> {
        line.split_whitespace()
            .skip(1)
            .map(|word| word.split_once('=').unwrap().0.to_owned())
            .collect()
    };

    let part = Rect::new([80.0, 80.0], [140.0, 140.0]);

    for (section, allowed) in [
        ("cartographer", CARTOGRAPHER_PARAMS.as_slice()),
        ("scanner", SCANNER_PARAMS.as_slice()),
    ] {
        let mut printer = ordinary();

        printer.extra_settings.insert(section.to_owned(), json!({}));

        let labelled = render_mesh(&printer.clone().with_parts(&[part]), &Call::default());
        let measured = render_mesh(
            &printer,
            &Call::default().measured("plates/benchy.gcode", part),
        );

        for rendered in [&labelled, &measured] {
            let [line] = rendered.gcode.as_slice() else {
                panic!("one line was expected: {rendered:?}");
            };

            assert!(line.starts_with("BED_MESH_CALIBRATE"), "{line}");

            for name in param_names(line) {
                assert!(
                    allowed.contains(&name.as_str()),
                    "{section} {name} in {line}"
                );
            }
        }
    }

    let round_part = Rect::new([-20.0, -20.0], [20.0, 20.0]);

    let mut round_cartographer = Printer::delta(110.0);

    round_cartographer.mesh = Some(MeshSection::round(100.0, 5));
    round_cartographer
        .extra_settings
        .insert("cartographer".to_owned(), json!({}));

    let carto_round = render_mesh(
        &round_cartographer.with_parts(&[round_part]),
        &Call::default(),
    );

    assert!(is_whole(&carto_round));
    assert!(carto_round.says("probing the whole mesh"));
    assert!(carto_round.says("[cartographer] takes no round area"));

    let mut round_scanner = Printer::delta(110.0);

    round_scanner.mesh = Some(MeshSection::round(100.0, 5));
    round_scanner
        .extra_settings
        .insert("scanner".to_owned(), json!({}));

    let scanner_round = render_mesh(&round_scanner.with_parts(&[round_part]), &Call::default());

    assert!(!is_whole(&scanner_round));
    assert!(scanner_round.gcode[0].contains("MESH_RADIUS="));
}
