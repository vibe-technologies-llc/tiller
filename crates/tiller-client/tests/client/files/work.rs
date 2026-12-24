use serde_json::json;
use tiller_client::{Action, CallError, Depth, FileDeed, FileWork, Offer, SessionError};

use super::{Bench, NOW, a_gcode, a_text, path};

fn delete(bench: &Bench, items: &[&str]) -> Action {
    FileWork::delete(&bench.session, items.iter().map(|item| path(item)))
}

#[test]
fn a_file_is_deleted_only_after_a_yes_to_its_name() {
    let mut bench = Bench::usual();

    bench.open("gcodes");

    let action = delete(&bench, &["gcodes/benchy.gcode"]);
    let question = bench.question(&action);

    assert_eq!(question.title, "Delete benchy.gcode?");
    assert!(matches!(
        bench.session.press(NOW, &action, None),
        Err(SessionError::NotAgreedTo(_))
    ));

    let ticket = bench.session.press(NOW, &action, Some(&question)).unwrap();

    bench.converse();

    assert!(matches!(ticket.outcome(), Some(Ok(_))));
    assert_eq!(
        bench.asked_of("server.files.delete_file"),
        [json!({"path": "gcodes/benchy.gcode"})]
    );
}

#[test]
fn a_folder_of_nothing_but_pictures_for_other_files_is_told_to_be_empty() {
    let mut bench = Bench::live(&[("gcodes/parts/.thumbs/gone-32x32.png", a_text(90))]);

    bench.open("gcodes");
    bench
        .session
        .look_into_folder(&path("gcodes/parts"), Depth::Below);
    bench.converse();

    let action = delete(&bench, &["gcodes/parts"]);

    assert_eq!(
        bench.question(&action).consequence,
        "The folder is gone for good. Nothing is in it."
    );
}

#[test]
fn deleting_a_folder_says_how_much_is_in_it() {
    let mut bench = Bench::usual();

    bench.open("gcodes");

    let unread = delete(&bench, &["gcodes/parts"]);

    assert_eq!(bench.question(&unread).title, "Delete the folder parts?");
    assert_eq!(
        bench.question(&unread).consequence,
        "The folder is gone for good, and with it everything in it."
    );

    bench
        .session
        .look_into_folder(&path("gcodes/parts"), Depth::Below);
    bench.converse();

    let read = delete(&bench, &["gcodes/parts"]);
    let several = delete(&bench, &["gcodes/parts", "gcodes/benchy.gcode"]);

    assert_eq!(
        bench.question(&read).consequence,
        "The folder is gone for good, and with it 1 folder and 2 files, 2.0 kB."
    );
    assert_eq!(
        bench.question(&several).title,
        "Delete 1 folder and 1 file?"
    );
    assert_eq!(
        bench.question(&several).consequence,
        "benchy.gcode and parts are gone for good, and with them 1 folder and 2 files, 2.0 kB."
    );

    let question = bench.question(&read);

    bench.session.press(NOW, &read, Some(&question)).unwrap();
    bench.converse();

    assert_eq!(
        bench.asked_of("server.files.delete_directory"),
        [json!({"path": "gcodes/parts", "force": true})]
    );
}

#[test]
fn the_file_being_printed_and_the_folders_above_it_stay_where_they_are() {
    let mut bench = Bench::usual();

    bench.open("gcodes/parts");
    bench.open("gcodes");
    bench.prints("parts/clip.gcode");

    let printed = "clip.gcode is being printed";

    assert_eq!(
        bench.reason(&delete(&bench, &["gcodes/parts/clip.gcode"])),
        printed
    );
    assert_eq!(bench.reason(&delete(&bench, &["gcodes/parts"])), printed);
    assert_eq!(
        bench.reason(&FileWork::rename(path("gcodes/parts"), "clips")),
        printed
    );
    assert_eq!(
        bench.reason(&FileWork::move_to(
            [path("gcodes/parts/clip.gcode")],
            path("gcodes")
        )),
        printed
    );
    assert!(
        bench
            .session
            .offer(&delete(&bench, &["gcodes/benchy.gcode"]))
            .is_offered()
    );
}

#[test]
fn a_refusal_reaches_the_person_in_the_words_of_the_server() {
    let mut bench = Bench::usual();

    bench.open("gcodes");
    bench
        .refusals
        .insert("server.files.delete_file", "File currently in use");

    let one = delete(&bench, &["gcodes/benchy.gcode"]);
    let two = delete(&bench, &["gcodes/benchy.gcode", "gcodes/notes.txt"]);
    let mut words_after = |action: &Action| {
        let question = bench.question(action);
        let ticket = bench.session.press(NOW, action, Some(&question)).unwrap();

        bench.converse();

        match ticket.outcome() {
            Some(Err(CallError::Refused(refusal))) => refusal.message.clone(),
            outcome => panic!("{outcome:?}"),
        }
    };

    assert_eq!(words_after(&one), "File currently in use");
    assert_eq!(
        words_after(&two),
        "2 of 2 were refused. benchy.gcode: File currently in use"
    );
}

#[test]
fn many_files_are_worked_on_a_few_at_a_time_and_dropped_with_the_link() {
    let names: Vec<_> = (0..50)
        .map(|number| format!("gcodes/{number}.gcode"))
        .collect();
    let files: Vec<_> = names
        .iter()
        .map(|name| (name.as_str(), a_gcode(1.0, 1.0)))
        .collect();
    let mut bench = Bench::live(&files);

    bench.open("gcodes");

    let action = FileWork::delete(&bench.session, names.iter().map(|name| path(name)));
    let question = bench.question(&action);

    let ticket = bench.session.press(NOW, &action, Some(&question)).unwrap();
    let under_way = std::iter::from_fn(|| bench.session.next_frame()).count();

    assert_eq!(question.title, "Delete 50 files?");
    assert_eq!(under_way, 8);
    assert!(ticket.is_waiting());

    bench.session.closed();

    assert!(matches!(ticket.outcome(), Some(Err(CallError::Lost))));

    bench.connect();

    assert_eq!(bench.times_asked("server.files.delete_file"), 0);
}

#[test]
fn moving_asks_only_where_it_would_replace_a_file() {
    let mut bench = Bench::usual();

    bench.open("gcodes");

    let clear = FileWork::move_to([path("gcodes/benchy.gcode")], path("gcodes/parts"));

    assert_eq!(bench.reason(&clear), "What is in parts is not known yet");

    bench
        .session
        .look_into_folder(&path("gcodes/parts"), Depth::Here);
    bench.converse();

    assert_eq!(bench.session.offer(&clear), Offer::Ready);

    bench.session.press(NOW, &clear, None).unwrap();
    bench.converse();

    assert_eq!(
        bench.asked_of("server.files.move"),
        [json!({"source": "gcodes/benchy.gcode", "dest": "gcodes/parts/benchy.gcode"})]
    );

    bench
        .tree
        .insert("gcodes/parts/benchy.gcode".to_owned(), a_gcode(1.0, 1.0));
    bench.hear("create_file", "gcodes/parts/benchy.gcode", None);

    assert_eq!(
        bench.question(&clear).title,
        "Replace benchy.gcode in parts?"
    );
}

#[test]
fn what_cannot_be_moved_or_named_so_says_why() {
    let mut bench = Bench::usual();

    bench.open("gcodes/parts");
    bench.open("gcodes/parts/deep");
    bench.open("gcodes");

    let refused = [
        (
            FileWork::move_to([path("gcodes/parts")], path("gcodes/parts/deep")),
            "parts cannot go into itself",
        ),
        (
            FileWork::move_to([path("gcodes/benchy.gcode")], path("gcodes")),
            "benchy.gcode is there already",
        ),
        (
            FileWork::move_to([path("gcodes/benchy.gcode")], path("logs")),
            "The server lets nobody change this folder",
        ),
        (
            FileWork::rename(path("gcodes/benchy.gcode"), "a/b"),
            "\"a/b\" cannot be a name",
        ),
        (
            FileWork::rename(path("gcodes/benchy.gcode"), "  "),
            "It needs a name",
        ),
        (
            FileWork::rename(path("gcodes/benchy.gcode"), "notes.txt"),
            "There is a notes.txt here already",
        ),
        (
            FileWork::new_folder(path("gcodes"), "parts"),
            "There is a parts here already",
        ),
        (
            FileWork::enqueue([path("gcodes/notes.txt")]),
            "notes.txt is no file Klipper prints",
        ),
        (FileWork::enqueue([]), "Nothing is chosen"),
        (
            FileWork::delete(&bench.session, [path("gcodes/gone.gcode")]),
            "gone.gcode is not there anymore",
        ),
    ];

    for (action, words) in refused {
        assert_eq!(bench.reason(&action), words);
    }
}

#[test]
fn files_are_added_to_the_queue_in_one_call_where_there_is_a_queue() {
    let mut bench = Bench::usual();
    let both = [path("gcodes/benchy.gcode"), path("gcodes/parts/clip.gcode")];
    let action = FileWork::enqueue(both);

    bench.open("gcodes");
    bench.session.press(NOW, &action, None).unwrap();
    bench.converse();

    assert_eq!(
        bench.asked_of("server.job_queue.post_job"),
        [json!({"filenames": ["benchy.gcode", "parts/clip.gcode"], "reset": false})]
    );

    let mut without = Bench::new(&[]);

    without.components = vec!["file_manager"];
    without.connect();

    assert_eq!(without.reason(&action), "This server keeps no queue");
}

#[test]
fn a_gcode_can_be_viewed_and_edited_and_nothing_else() {
    let mut bench = Bench::live(&[
        ("gcodes/benchy.gcode", a_gcode(3000.0, 12.0)),
        ("gcodes/packed.ufp", a_gcode(3000.0, 12.0)),
        ("gcodes/notes.txt", a_text(20)),
        ("gcodes/parts/clip.gcode", a_gcode(60.0, 0.5)),
    ]);

    bench.open("gcodes");

    let offers = |name: &str| {
        [FileDeed::View, FileDeed::Edit].map(|deed| {
            FileDeed::with_one(&bench.session, &path(name))
                .iter()
                .any(|offered| offered.deed == deed && offered.refused.is_none())
        })
    };

    assert_eq!(offers("gcodes/benchy.gcode"), [true, true]);
    assert_eq!(offers("gcodes/packed.ufp"), [false, false]);
    assert_eq!(offers("gcodes/notes.txt"), [false, false]);
    assert_eq!(offers("gcodes/parts"), [false, false]);
}
