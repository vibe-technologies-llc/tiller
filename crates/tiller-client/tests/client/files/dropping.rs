use tiller_client::{Arrivals, DropWords};

use super::{Bench, path};

const ONE_FILE: Arrivals = Arrivals {
    files: 1,
    folders: 0,
    size: 2048,
};
const A_FOLDER: Arrivals = Arrivals {
    files: 0,
    folders: 1,
    size: 0,
};

fn moving(bench: &Bench, items: &[&str], folder: &str) -> DropWords {
    let items: Vec<_> = items.iter().map(|item| path(item)).collect();

    DropWords::moving(&bench.session, &items, &path(folder))
}

#[test]
fn a_drop_names_the_folder_it_would_move_to() {
    let mut bench = Bench::usual();

    bench.open("gcodes");

    let says = moving(&bench, &["gcodes/benchy.gcode"], "gcodes/parts");

    assert_eq!(says.words, "Move to parts");
    assert!(!says.is_refused);
}

#[test]
fn a_drop_that_would_change_nothing_or_cannot_be_is_refused_before_it_is_let_go() {
    let mut bench = Bench::usual();

    bench.open("gcodes");

    let where_it_is = moving(&bench, &["gcodes/benchy.gcode"], "gcodes");
    let into_itself = moving(&bench, &["gcodes/parts"], "gcodes/parts/deep");

    assert!(where_it_is.is_refused);
    assert!(into_itself.is_refused);

    bench.prints("benchy.gcode");

    let being_printed = moving(&bench, &["gcodes/benchy.gcode"], "gcodes/parts");

    assert!(being_printed.is_refused, "{being_printed:?}");
}

#[test]
fn a_drop_on_the_queue_says_how_many_and_refuses_what_is_no_gcode() {
    let mut bench = Bench::usual();

    bench.open("gcodes");

    let one = DropWords::queueing(&bench.session, &[path("gcodes/benchy.gcode")]);
    let two = DropWords::queueing(
        &bench.session,
        &[path("gcodes/benchy.gcode"), path("gcodes/part 2.gcode")],
    );
    let a_text = DropWords::queueing(&bench.session, &[path("gcodes/notes.txt")]);

    assert_eq!(one.words, "Add to the queue");
    assert_eq!(two.words, "Add 2 files to the queue");
    assert!(!one.is_refused && !two.is_refused);
    assert!(a_text.is_refused);
}

#[test]
fn what_comes_from_another_program_is_told_where_it_goes_and_what_stays_behind() {
    let mut bench = Bench::usual();

    bench.open("gcodes");

    let to_parts = |arrivals| DropWords::uploading(&bench.session, arrivals, &path("gcodes/parts"));
    let both = Arrivals {
        folders: 1,
        ..ONE_FILE
    };

    assert_eq!(to_parts(None).words, "Upload to parts");
    assert_eq!(to_parts(Some(ONE_FILE)).words, "Upload to parts");
    assert_eq!(
        to_parts(Some(both)).words,
        "Upload to parts, without the folder"
    );
    assert!(!to_parts(Some(both)).is_refused);
    assert!(to_parts(Some(A_FOLDER)).is_refused);
}
