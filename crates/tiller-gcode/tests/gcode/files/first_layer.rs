use std::io::Cursor;

use tiller_gcode::{Bounds, Metadata, read_metadata};

fn read(gcode: &str) -> Metadata {
    read_metadata(Cursor::new(gcode)).unwrap().metadata
}

fn square(from: f64, to: f64) -> String {
    format!("G1 X{from} Y{from}\nG1 X{to} Y{from} E1\nG1 X{to} Y{to} E1\n")
}

fn bounds(from: f64, to: f64) -> Bounds {
    Bounds {
        minimum: [from, from],
        maximum: [to, to],
    }
}

#[test]
fn a_mark_the_owner_added_beside_the_slicers_own_does_not_end_the_layer() {
    let gcode = format!(
        "M83\n;LAYER_CHANGE\n;Z:0.2\nG1 Z0.2\n;LAYER:0\n{};LAYER_CHANGE\n;LAYER:1\nG1 Z0.4\n{}",
        square(10.0, 30.0),
        square(0.0, 90.0)
    );

    assert_eq!(read(&gcode).first_layer_bounds, Some(bounds(10.0, 30.0)));
}

#[test]
fn a_lift_between_two_parts_does_not_end_an_unmarked_layer() {
    let gcode = format!(
        "M83\nG1 Z0.2\n{}G1 Z5\nG1 X50 Y50\nG1 Z0.2\n{}G1 Z0.4\n{}",
        square(10.0, 30.0),
        square(50.0, 60.0),
        square(0.0, 90.0)
    );

    assert_eq!(read(&gcode).first_layer_bounds, Some(bounds(10.0, 60.0)));
}

#[test]
fn an_unmarked_purge_above_or_below_the_first_layer_is_forgotten() {
    for purge in [0.1, 0.5] {
        let gcode = format!(
            "M83\nG1 Z{purge}\nG1 X0 Y0\nG1 X100 Y0 E9\nG1 Z0.2\n{}G1 Z0.4\n{}",
            square(10.0, 30.0),
            square(0.0, 90.0)
        );

        assert_eq!(read(&gcode).first_layer_bounds, Some(bounds(10.0, 30.0)));
    }
}

#[test]
fn parts_printed_one_after_another_have_no_bounds_to_trust() {
    let part = format!(
        ";LAYER_CHANGE\nG1 Z0.2\n{};LAYER_CHANGE\nG1 Z0.4\n{}",
        square(10.0, 30.0),
        square(10.0, 30.0)
    );

    for setting in ["complete_objects = 1", "print_sequence = by object"] {
        let gcode = format!("M83\n{part}; {setting}\n");

        assert_eq!(read(&gcode).first_layer_bounds, None, "{setting}");
    }

    assert_eq!(
        read(&format!("M83\n{part}; complete_objects = 0\n")).first_layer_bounds,
        Some(bounds(10.0, 30.0))
    );
}

#[test]
fn a_print_of_one_layer_has_bounds() {
    let gcode = format!("M83\nG1 Z0.2\n{}M84\n", square(10.0, 30.0));

    assert_eq!(read(&gcode).first_layer_bounds, Some(bounds(10.0, 30.0)));
}

#[test]
fn a_file_that_prints_nothing_has_none() {
    for gcode in ["", "\n\n", "G28\nG1 X10 Y10\nM84\n", ";LAYER_CHANGE\n"] {
        assert_eq!(read(gcode).first_layer_bounds, None, "{gcode:?}");
    }
}

fn line(from: [f64; 2], to: [f64; 2]) -> String {
    let ([left, front], [right, back]) = (from, to);

    format!("G1 X{left} Y{front}\nG1 X{right} Y{back} E1\n")
}

fn ring(feature: &str, from: f64, to: f64) -> String {
    format!(";TYPE:{feature}\n{}", square(from, to))
}

fn labelled(on_the_first_layer: &str, settings: &str) -> String {
    let object = |feature: &str| {
        format!(
            "EXCLUDE_OBJECT_START NAME=A\n{}EXCLUDE_OBJECT_END NAME=A\n",
            ring(feature, 50.2, 69.8)
        )
    };

    format!(
        "EXCLUDE_OBJECT_DEFINE NAME=A CENTER=60,60 POLYGON=[[50,50],[70,50],[70,70],[50,70]]\n\
         M83\n;TYPE:Custom\n{purge};LAYER_CHANGE\nG1 Z0.2\n{on_the_first_layer}{first}\
         ;LAYER_CHANGE\nG1 Z0.4\n{second};TYPE:Support\n{later};TYPE:Custom\n{end}{settings}",
        purge = line([0.0, 1.0], [90.0, 1.0]),
        first = object("Outer wall"),
        second = object("Outer wall"),
        later = square(5.0, 95.0),
        end = line([0.0, 99.0], [90.0, 99.0]),
    )
}

#[test]
fn a_brim_or_a_support_of_no_object_reaches_past_the_outlines() {
    for feature in [
        "Brim",
        "SUPPORT",
        "SUPPORT-INTERFACE",
        "Support material",
        "Support transition",
        "dense support",
        "RAFT",
    ] {
        let gcode = labelled(&ring(feature, 30.0, 90.0), "");

        assert_eq!(
            read(&gcode).first_layer_bounds,
            Some(bounds(30.0, 90.0)),
            "{feature}"
        );
    }
}

#[test]
fn a_support_labelled_as_its_objects_reaches_past_the_outline_too() {
    let support = format!(
        "EXCLUDE_OBJECT_START NAME=A\n{}EXCLUDE_OBJECT_END NAME=A\n",
        ring("Support material", 40.0, 60.0)
    );

    assert_eq!(
        read(&labelled(&support, "")).first_layer_bounds,
        Some(bounds(40.0, 70.0))
    );
}

#[test]
fn a_brim_called_a_skirt_counts_beside_labels_when_the_settings_say_so() {
    let gcode = |settings: &str| labelled(&ring("Skirt/Brim", 30.0, 90.0), settings);
    let cura = "adhesion_type = brim";

    let brims = [
        "; brim_width = 15\n".to_owned(),
        "; brim_type = outer_only\n; brim_width = 15\n".to_owned(),
        format!(";SETTING_3 {{\"global_quality\": \"{cura}\"}}\n"),
    ];
    let skirts = [
        "",
        "; brim_width = 0\n",
        "; brim_type = no_brim\n; brim_width = 15\n",
        "; brim_type = auto_brim\n; brim_width = 15\n",
        "; brim_width = 15\n; skirt_loops = 2\n",
        ";SETTING_3 {\"global_quality\": \"adhesion_type = skirt\"}\n",
    ];

    for settings in brims {
        assert_eq!(
            read(&gcode(&settings)).first_layer_bounds,
            Some(bounds(30.0, 90.0)),
            "{settings}"
        );
    }

    for settings in skirts {
        assert_eq!(
            read(&gcode(settings)).first_layer_bounds,
            Some(bounds(50.0, 70.0)),
            "{settings}"
        );
    }
}

#[test]
fn a_skirt_and_a_purge_leave_the_outlines_as_they_are() {
    for feature in ["Skirt", "SKIRT", "Custom"] {
        let metadata = read(&labelled(&ring(feature, 30.0, 90.0), ""));

        assert_eq!(
            metadata.first_layer_bounds,
            Some(bounds(50.0, 70.0)),
            "{feature}"
        );
        assert_eq!(metadata.first_layer_bounds_without_tower, None);
    }
}

const TOWER_MARKS: [&str; 6] = [
    ";TYPE:Wipe tower",
    ";TYPE:Prime tower",
    "; FEATURE: Prime tower",
    ";TYPE:PRIME-TOWER",
    "; feature prime pillar",
    ";TYPE:WIPE_TOWER",
];

#[test]
fn a_prime_tower_counts_in_a_labelled_file_and_is_told_apart_from_the_parts() {
    for mark in TOWER_MARKS {
        let tower = format!("{mark}\n{}", square(80.0, 90.0));
        let brim = ring("Brim", 45.0, 75.0);

        let before = read(&labelled(&tower, ""));
        let with_a_brim = read(&labelled(&(brim + &tower), ""));

        assert_eq!(
            before.first_layer_bounds,
            Some(bounds(50.0, 90.0)),
            "{mark}"
        );
        assert_eq!(
            before.first_layer_bounds_without_tower,
            Some(bounds(50.0, 70.0)),
            "{mark}"
        );
        assert_eq!(with_a_brim.first_layer_bounds, Some(bounds(45.0, 90.0)));
        assert_eq!(
            with_a_brim.first_layer_bounds_without_tower,
            Some(bounds(45.0, 75.0))
        );
    }
}

#[test]
fn a_prime_tower_between_two_labelled_objects_belongs_to_neither() {
    let object = |name: &str, from: f64, to: f64| {
        format!(
            "EXCLUDE_OBJECT_START NAME={name}\n{}EXCLUDE_OBJECT_END NAME={name}\n",
            ring("Outer wall", from, to)
        )
    };
    let gcode = format!(
        "EXCLUDE_OBJECT_DEFINE NAME=A POLYGON=[[20,20],[30,30]]\n\
         EXCLUDE_OBJECT_DEFINE NAME=B POLYGON=[[40,40],[60,60]]\n\
         M83\n;LAYER_CHANGE\nG1 Z0.2\n{}{}{};LAYER_CHANGE\nG1 Z0.4\n{}",
        object("A", 20.0, 30.0),
        ring("Prime tower", 80.0, 95.0),
        object("B", 40.0, 60.0),
        ring("Prime tower", 5.0, 99.0),
    );

    let metadata = read(&gcode);

    assert_eq!(metadata.first_layer_bounds, Some(bounds(20.0, 95.0)));
    assert_eq!(
        metadata.first_layer_bounds_without_tower,
        Some(bounds(20.0, 60.0))
    );
}

#[test]
fn a_prime_tower_is_told_apart_in_an_unlabelled_file_too() {
    for mark in TOWER_MARKS {
        let gcode = format!(
            "M83\n;LAYER_CHANGE\nG1 Z0.2\n{}{mark}\n{};LAYER_CHANGE\nG1 Z0.4\n{}",
            ring("Outer wall", 10.0, 30.0),
            square(80.0, 90.0),
            square(0.0, 95.0)
        );

        let metadata = read(&gcode);

        assert_eq!(metadata.first_layer_bounds, Some(bounds(10.0, 90.0)));
        assert_eq!(
            metadata.first_layer_bounds_without_tower,
            Some(bounds(10.0, 30.0)),
            "{mark}"
        );
    }
}

#[test]
fn a_first_layer_of_nothing_but_a_prime_tower_has_no_parts_to_tell_of() {
    let gcode = format!(
        "M83\n;LAYER_CHANGE\nG1 Z0.2\n{};LAYER_CHANGE\nG1 Z0.4\n{}",
        ring("Wipe tower", 80.0, 90.0),
        ring("Outer wall", 10.0, 30.0)
    );

    let metadata = read(&gcode);

    assert_eq!(metadata.first_layer_bounds, Some(bounds(80.0, 90.0)));
    assert_eq!(metadata.first_layer_bounds_without_tower, None);
}

#[test]
fn an_object_drawn_a_little_past_its_own_outline_changes_nothing() {
    let object = format!(
        "exclude_object_start NAME=A\n{}exclude_object_end\n",
        ring("Outer wall", 49.8, 70.2)
    );

    assert_eq!(
        read(&labelled(&object, "")).first_layer_bounds,
        Some(bounds(50.0, 70.0))
    );
}

#[test]
fn what_no_object_and_no_name_accounts_for_counts() {
    let unnamed = "EXCLUDE_OBJECT_DEFINE NAME=A POLYGON=[[50,50],[70,70]]\nM83\n\
                   ;; --- layer 0 (0.250 @ 0.000) ---\nG1 Z0.25\n"
        .to_owned()
        + &square(30.0, 90.0)
        + "EXCLUDE_OBJECT_START NAME=A\n"
        + &square(50.0, 70.0)
        + "EXCLUDE_OBJECT_END NAME=A\n;; --- layer 1 (0.200 @ 0.250) ---\nG1 Z0.45\n"
        + &square(10.0, 95.0);

    assert_eq!(read(&unnamed).first_layer_bounds, Some(bounds(30.0, 90.0)));
}

#[test]
fn a_brim_never_makes_bounds_of_unlabelled_parts_printed_one_after_another() {
    let gcode = format!(
        "M83\n;LAYER_CHANGE\nG1 Z0.2\n{};LAYER_CHANGE\nG1 Z0.4\n; print_sequence = by object\n",
        ring("Brim", 30.0, 90.0)
    );

    assert_eq!(read(&gcode).first_layer_bounds, None);
}

#[test]
fn cura_without_an_adhesion_setting_counts_a_touching_or_uncertain_skirt_as_part() {
    let cura = |skirt: &str, part: &str, settings: &str| {
        format!(
            ";FLAVOR:Marlin\n;Generated with Cura_SteamEngine 5.14.1\n\
             M83\n;LAYER:0\nG1 Z0.2\n;TYPE:SKIRT\n{skirt}{part};LAYER:1\nG1 Z0.4\n{settings}"
        )
    };
    let part = format!(";TYPE:WALL-OUTER\n{}", square(50.0, 70.0));
    let touching = format!("{}{}", square(49.6, 70.4), square(46.0, 74.0));
    let clear = square(46.0, 74.0);

    let untouched_brim = read(&cura(&touching, &part, ""));
    let untouched_skirt = read(&cura(&clear, &part, ""));
    let chosen_close_skirt = read(&cura(
        &touching,
        &part,
        ";SETTING_3 {\"global_quality\": \"adhesion_type = skirt\"}\n",
    ));
    let skirt_without_part = read(&cura(&clear, "", ""));

    assert_eq!(untouched_brim.first_layer_bounds, Some(bounds(46.0, 74.0)));
    assert_eq!(untouched_skirt.first_layer_bounds, Some(bounds(50.0, 70.0)));
    assert_eq!(
        chosen_close_skirt.first_layer_bounds,
        Some(bounds(50.0, 70.0))
    );
    assert_eq!(
        skirt_without_part.first_layer_bounds,
        Some(bounds(46.0, 74.0))
    );
}

#[test]
fn commented_waits_in_start_gcode_give_temperatures_when_no_real_wait_appears() {
    let commented = format!(
        ";FLAVOR:Marlin\n;Generated with Cura_SteamEngine 5.14.1\n\
         ; M190 S60\n; M109 S215\nPRINT_START BED=60 EXTRUDER=215\n\
         M83\n;LAYER:0\nG1 Z0.2\n{};LAYER:1\nG1 Z0.4\n; M109 S50\n",
        square(50.0, 70.0)
    );
    let real_wins = format!(
        ";FLAVOR:Marlin\n;Generated with Cura_SteamEngine 5.14.1\n\
         ; M190 S55\n; M109 S200\nM190 S65\nM109 S220\n\
         M83\n;LAYER:0\nG1 Z0.2\n{};LAYER:1\nG1 Z0.4\n",
        square(50.0, 70.0)
    );
    let end_only = format!(
        ";FLAVOR:Marlin\n;Generated with Cura_SteamEngine 5.14.1\n\
         M83\n;LAYER:0\nG1 Z0.2\n{};LAYER:1\nG1 Z0.4\n; M109 S60\n",
        square(50.0, 70.0)
    );

    let from_comments = read(&commented);
    let from_commands = read(&real_wins);
    let from_end = read(&end_only);

    assert_eq!(from_comments.first_layer_bed_temp, Some(60.0));
    assert_eq!(from_comments.first_layer_extr_temp, Some(215.0));
    assert_eq!(from_commands.first_layer_bed_temp, Some(65.0));
    assert_eq!(from_commands.first_layer_extr_temp, Some(220.0));
    assert_eq!(from_end.first_layer_extr_temp, None);
}
