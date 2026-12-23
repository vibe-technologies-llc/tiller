use super::*;

fn names(line: &CommandLine) -> Vec<&str> {
    line.completions()
        .iter()
        .map(|completion| completion.name.as_str())
        .collect()
}

fn typing(text: &str) -> (CommandLine, Vocabulary) {
    let (mut line, vocabulary) = (CommandLine::default(), Vocabulary::example());

    line.typed(text, text.len(), &vocabulary);
    (line, vocabulary)
}

#[test]
fn a_command_is_found_by_any_part_of_its_name_best_first() {
    let (line, _) = typing("print");
    let (calibrating, _) = typing("lib");

    assert_eq!(names(&line), ["PRINT_END", "START_PRINT"]);
    assert_eq!(line.completions()[1].words, "Heat up, mesh and purge");
    assert_eq!(
        line.completions()[1].around_the_found(),
        ["START_", "PRINT", ""]
    );
    assert_eq!(names(&calibrating), ["BED_MESH_CALIBRATE"]);
}

#[test]
fn what_is_kept_for_other_macros_is_offered_only_when_asked_for() {
    assert_eq!(names(&typing("park").0), [""; 0]);
    assert_eq!(names(&typing("_pa").0), ["_PARK"]);
}

#[test]
fn a_command_taken_goes_on_with_its_parameters_until_all_are_given() {
    let (mut line, vocabulary) = typing("start");

    assert!(line.complete(&vocabulary));
    assert_eq!(line.text(), "START_PRINT ");
    assert_eq!(names(&line), ["BED", "EXTRUDER", "MATERIAL"]);
    assert_eq!(line.completions()[1].words, "215 unless given");

    line.down(&vocabulary);
    line.down(&vocabulary);

    assert_eq!(line.enter(&vocabulary), None);
    assert_eq!(line.text(), "START_PRINT EXTRUDER=");
    assert_eq!(names(&line), [""; 0]);

    line.typed("START_PRINT EXTRUDER=200 e", 26, &vocabulary);

    assert_eq!(names(&line), ["BED", "MATERIAL"]);
}

#[test]
fn enter_sends_what_was_typed_unless_somebody_went_into_the_list() {
    let (mut line, vocabulary) = typing("  g28 x ; first");

    assert_eq!(line.enter(&vocabulary).as_deref(), Some("  g28 x ; first"));

    let (mut line, vocabulary) = typing("bed_mesh_c");

    assert_eq!(line.completions().len(), 2);
    assert_eq!(line.enter(&vocabulary).as_deref(), Some("bed_mesh_c"));
    assert_eq!(typing("  ").0.enter(&vocabulary), None);
}

#[test]
fn the_word_under_the_cursor_is_replaced_and_the_rest_stays() {
    let (mut line, vocabulary) = typing("");

    line.typed("mesh_cl PROFILE=x", 7, &vocabulary);

    assert!(line.complete(&vocabulary));
    assert_eq!(line.text(), "BED_MESH_CLEAR PROFILE=x");
    assert_eq!(line.cursor(), 14);
}

#[test]
fn escape_closes_the_list_once() {
    let (mut line, vocabulary) = typing("bed");

    line.down(&vocabulary);

    assert!(line.close());
    assert!(!line.close());
    assert!(!line.complete(&vocabulary));
    assert_eq!(line.text(), "bed");
}

#[test]
fn older_lines_come_back_and_the_half_typed_one_is_kept() {
    let (mut line, vocabulary) = typing("M11");
    let mut seen = Vec::new();

    for _ in 0..3 {
        line.up(&vocabulary);
        seen.push(line.text().to_owned());
    }

    assert_eq!(seen, ["BED_MESH_CALIBRATE", "G28", "G28"]);
    assert_eq!(names(&line), [""; 0]);

    line.down(&vocabulary);
    line.down(&vocabulary);

    assert_eq!(line.text(), "M11");

    line.down(&vocabulary);

    assert_eq!(line.text(), "M11");
}

#[test]
fn the_arrows_leave_the_list_where_they_came_in() {
    let (mut line, vocabulary) = typing("bed");

    line.down(&vocabulary);
    line.up(&vocabulary);

    assert_eq!((line.reached(), line.text()), (None, "bed"));

    line.up(&vocabulary);

    assert_eq!(line.text(), "BED_MESH_CALIBRATE");
}

#[test]
fn several_lines_are_shown_in_one_and_sent_as_they_were() {
    let (mut line, vocabulary) = typing("");

    line.put("G28\r\nG1 X10\n");

    assert_eq!(line.text(), "G28↲G1 X10");

    line.typed("G28↲mesh_cl", "G28↲mesh_cl".len(), &vocabulary);
    line.complete(&vocabulary);

    assert_eq!(
        line.enter(&vocabulary).as_deref(),
        Some("G28\nBED_MESH_CLEAR")
    );
}
