use serde_json::{Value, json};
use tiller_protocol::StatusTree;

use super::*;

const BENCHY: &str = "BENCHY.STL_ID_0_COPY_1";

fn tree(value: Value) -> StatusTree {
    serde_json::from_value(value).unwrap()
}

fn printer(state: &str, names: &[&str], excluded: &[&str], current: Option<&str>) -> Printer {
    let objects: Vec<_> = names.iter().map(|name| json!({ "name": name })).collect();
    let mut printer = Printer::default();

    printer.replace(tree(json!({
        "print_stats": {"filename": "plate.gcode", "state": state},
        "pause_resume": {"is_paused": state == "paused"},
        "exclude_object": {
            "objects": objects,
            "excluded_objects": excluded,
            "current_object": current
        }
    })));

    printer
}

fn list(names: &[&str], excluded: &[&str]) -> PartList {
    PartList::of(&printer("printing", names, excluded, None)).unwrap()
}

#[test]
fn there_is_no_list_without_a_print() {
    assert_eq!(
        PartList::of(&printer("standby", &["A", "B"], &[], None)),
        None
    );
}

#[test]
fn a_file_without_labels_has_no_list() {
    assert_eq!(PartList::of(&printer("printing", &[], &[], None)), None);
}

#[test]
fn the_list_goes_once_the_print_has_ended() {
    for state in ["complete", "cancelled", "error"] {
        assert_eq!(PartList::of(&printer(state, &["A", "B"], &[], None)), None);
    }
}

#[test]
fn a_paused_print_still_has_its_list() {
    assert!(PartList::of(&printer("paused", &["A"], &[], None)).is_some());
}

#[test]
fn the_part_being_printed_and_the_one_left_out_are_said_in_words_in_klippers_order() {
    let printer = printer("printing", &["A", "B", "C"], &["B"], Some("C"));
    let list = PartList::of(&printer).unwrap();
    let rows: Vec<_> = list
        .rows
        .iter()
        .map(|row| {
            (
                row.name.as_str(),
                row.is_current,
                row.is_left_out,
                row.state,
            )
        })
        .collect();

    assert_eq!(list.heading, "Parts");
    assert_eq!(
        rows,
        [
            ("A", false, false, None),
            ("B", false, true, Some("Left out")),
            ("C", true, false, Some("Printing now")),
        ]
    );
}

#[test]
fn a_part_left_out_while_it_is_printed_is_said_to_be_left_out() {
    let printer = printer("printing", &["A"], &["A"], Some("A"));
    let list = PartList::of(&printer).unwrap();

    assert_eq!(list.rows[0].state, Some("Left out"));
}

#[test]
fn the_summary_counts_the_parts_and_those_left_out() {
    assert_eq!(list(&["A"], &[]).summary, "1 part");
    assert_eq!(list(&["A"], &["A"]).summary, "1 part, left out");
    assert_eq!(list(&["A", "B", "C", "D"], &[]).summary, "4 parts");
    assert_eq!(
        list(&["A", "B", "C", "D"], &["B"]).summary,
        "4 parts, 1 left out"
    );
    assert_eq!(
        list(&["A", "B"], &["A", "B"]).summary,
        "2 parts, all left out"
    );
}

#[test]
fn leaving_out_carries_klippers_exact_name_and_is_heard_with_it() {
    let list = list(&[BENCHY], &[]);
    let row = &list.rows[0];

    assert_eq!(row.name, BENCHY);
    assert_eq!(row.spoken, format!("Leave out {BENCHY}"));
    assert_eq!(
        row.leave_out,
        Action::ExcludeObject {
            name: BENCHY.to_owned()
        }
    );
}
