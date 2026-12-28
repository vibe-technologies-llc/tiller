use std::time::Duration;

use serde_json::{Value, json};
use tiller_client::{Depth, DropWords, FilePath, Icon, Page};

use super::{hand::Hand, label::Said, *};
use crate::bench::Bench;

const POST_JOB: &str = "server.job_queue.post_job";

fn path(text: &str) -> FilePath {
    FilePath::parse(text).unwrap()
}

fn listing(permissions: &str) -> Bench {
    let mut bench = Bench::beside(
        json!({
            "klippy_connected": true,
            "klippy_state": "ready",
            "moonraker_version": "v0.9.3",
            "components": ["file_manager", "job_queue", "tiller"]
        }),
        json!({}),
    );

    bench.answers(
        "server.files.roots",
        json!([{"name": "gcodes", "path": "/g", "permissions": permissions}]),
    );
    bench.answers("server.files.get_directory", directory(permissions));
    bench.answers(
        "server.job_queue.status",
        json!({"queued_jobs": [], "queue_state": "paused"}),
    );
    bench.link.read_files(&FilePath::gcodes(), Depth::Here);
    bench.link.read_queue();
    bench.answer_everything();
    bench.link.read_files_again();
    bench.answer_everything();

    bench
}

fn directory(permissions: &str) -> Value {
    let file = |name: &str| json!({"filename": name, "modified": 1.0, "size": 10, "permissions": permissions});

    json!({
        "dirs": [{
            "dirname": "parts",
            "modified": 1.0,
            "size": 0,
            "permissions": permissions
        }],
        "files": [file("a.gcode"), file("notes.txt")],
        "disk_usage": {"total": 10, "used": 4, "free": 6},
        "root_info": {"name": "gcodes", "permissions": permissions}
    })
}

fn items(names: &[&str]) -> Held {
    Held::Items {
        items: names.iter().map(|name| path(name)).collect(),
        icon: Icon::Viewer,
    }
}

fn holding(held: Held) -> Hand {
    let mut hand = Hand::default();

    hand.take(held);
    hand
}

fn said_over(bench: &Bench, held: Held, target: &Target) -> Option<(String, bool)> {
    let hand = holding(held);

    bench
        .link
        .read(|session| hand.judge(session, target))
        .map(|says| (says.words, says.is_refused))
}

fn folder(text: &str) -> Target {
    Target::Folder(path(text))
}

#[test]
fn a_file_held_over_a_folder_is_told_the_words_the_desktop_app_uses() {
    let bench = listing("rw");
    let held = items(&["gcodes/a.gcode"]);

    let over_a_folder = said_over(&bench, held.clone(), &folder("gcodes/parts"));
    let over_its_own = said_over(&bench, held, &folder("gcodes"));

    assert_eq!(over_a_folder, Some(("Move to parts".to_owned(), false)));
    assert!(over_its_own.is_some_and(|(_, is_refused)| is_refused));
}

#[test]
fn a_folder_is_refused_in_what_is_inside_it_and_says_nothing_over_itself() {
    let bench = listing("rw");
    let held = items(&["gcodes/parts"]);

    let inside = said_over(&bench, held.clone(), &folder("gcodes/parts/deeper"));
    let itself = said_over(&bench, held.clone(), &folder("gcodes/parts"));

    let expected = bench.link.read(|session| {
        DropWords::moving(
            session,
            &[path("gcodes/parts")],
            &path("gcodes/parts/deeper"),
        )
    });

    assert!(expected.is_refused);
    assert_eq!(inside, Some((expected.words, true)));
    assert_eq!(itself, None);
}

#[test]
fn the_queue_link_refuses_a_file_that_is_no_gcode_and_takes_one_that_is() {
    let bench = listing("rw");
    let queue = Target::Link(Page::Queue);

    let gcode = said_over(&bench, items(&["gcodes/a.gcode"]), &queue);
    let text = said_over(&bench, items(&["gcodes/notes.txt"]), &queue);

    assert_eq!(gcode, Some(("Add to the queue".to_owned(), false)));
    assert!(text.is_some_and(|(_, is_refused)| is_refused));
}

#[test]
fn files_from_outside_are_told_where_they_go_without_a_count() {
    let bench = listing("rw");

    let on_the_page = said_over(&bench, Held::Arrivals, &Target::Page(path("gcodes/parts")));
    let on_the_link = said_over(&bench, Held::Arrivals, &Target::Link(Page::Files));

    assert_eq!(on_the_page, Some(("Upload to parts".to_owned(), false)));
    assert_eq!(on_the_link, Some(("Upload to G-codes".to_owned(), false)));
}

#[test]
fn files_from_outside_are_refused_where_nothing_may_be_uploaded() {
    let bench = listing("r");
    let page = Target::Page(FilePath::gcodes());

    let says = said_over(&bench, Held::Arrivals, &page);
    let mut hand = holding(Held::Arrivals);

    let deed = bench.link.read(|session| hand.let_fall(session, &page));

    assert!(says.is_some_and(|(_, is_refused)| is_refused));
    assert_eq!(deed, None);
}

#[test]
fn what_would_take_it_is_marked_from_the_start_and_the_one_under_it_as_aimed_at() {
    let bench = listing("rw");
    let queue = Target::Link(Page::Queue);
    let mut hand = holding(items(&["gcodes/a.gcode"]));

    bench.link.read(|session| {
        assert_eq!(hand.mark(session, &queue), Some(Mark::Open));
        assert_eq!(hand.mark(session, &folder("gcodes")), None);

        hand.aim(session, &folder("gcodes/parts"), Duration::ZERO);

        assert_eq!(
            hand.mark(session, &folder("gcodes/parts")),
            Some(Mark::Takes)
        );

        hand.aim(session, &folder("gcodes"), Duration::ZERO);

        assert_eq!(hand.mark(session, &folder("gcodes")), Some(Mark::Refuses));
    });
}

#[test]
fn holding_over_a_folder_opens_it_once_after_800_ms() {
    let bench = listing("rw");
    let target = folder("gcodes/parts");
    let mut hand = holding(items(&["gcodes/a.gcode"]));
    let start = Duration::from_secs(5);

    bench.link.read(|session| {
        hand.aim(session, &target, start);
        hand.aim(session, &target, start + Duration::from_millis(700));
    });

    assert!(hand.is_about_to_open());

    let too_soon = hand.open_what_was_held_over(start + Duration::from_millis(799));
    let due = hand.open_what_was_held_over(start + Duration::from_millis(800));
    let again = hand.open_what_was_held_over(start + Duration::from_secs(9));

    assert_eq!(too_soon, None);
    assert_eq!(due, Some(target));
    assert_eq!(again, None);
}

#[test]
fn what_refuses_or_was_left_in_time_is_not_opened() {
    let bench = listing("rw");
    let late = Duration::from_secs(60);
    let mut refused = holding(items(&["gcodes/a.gcode"]));
    let mut left = holding(items(&["gcodes/a.gcode"]));

    bench.link.read(|session| {
        refused.aim(session, &folder("gcodes"), Duration::ZERO);
        left.aim(session, &folder("gcodes/parts"), Duration::ZERO);
    });
    left.aim_at_nothing();

    assert!(!refused.is_about_to_open());
    assert_eq!(refused.open_what_was_held_over(late), None);
    assert_eq!(left.open_what_was_held_over(late), None);
}

#[test]
fn the_files_link_opens_for_files_from_outside_and_the_queue_link_for_nothing() {
    let bench = listing("rw");
    let mut arriving = holding(Held::Arrivals);
    let mut queued = holding(items(&["gcodes/a.gcode"]));

    bench.link.read(|session| {
        arriving.aim(session, &Target::Link(Page::Files), Duration::ZERO);
        queued.aim(session, &Target::Link(Page::Queue), Duration::ZERO);
    });

    assert!(arriving.is_about_to_open());
    assert!(!queued.is_about_to_open());
}

struct Carried {
    bench: Bench,
    in_hand: InHand,
    view: FilesView,
    controls: Controls,
}

impl Carried {
    fn with(held: Held) -> Self {
        let bench = listing("rw");
        let in_hand = InHand::new(bench.link);
        let view = FilesView::new(Callback::new(|_| {}), Callback::new(|_| {}));
        let controls = Controls::new(bench.link);

        in_hand.take(held);

        Self {
            bench,
            in_hand,
            view,
            controls,
        }
    }

    fn drop_on(&self, target: &Target) -> Vec<String> {
        if let Some(deed) = self.in_hand.let_fall(target) {
            self.in_hand
                .carry_out(deed, |_| {}, self.view, self.controls);
        }

        self.bench
            .answer_everything()
            .into_iter()
            .map(|(method, _)| method)
            .collect()
    }
}

#[test]
fn a_drop_on_the_queue_link_sends_the_one_call_that_queues_and_only_once() {
    let carried = Carried::with(items(&["gcodes/a.gcode"]));
    let queue = Target::Link(Page::Queue);

    let first = carried.drop_on(&queue);
    let second = carried.drop_on(&queue);

    assert_eq!(first.iter().filter(|method| *method == POST_JOB).count(), 1);
    assert!(second.is_empty(), "{second:?}");
}

#[test]
fn a_refused_drop_sends_nothing_and_moves_nothing() {
    let on_the_queue = Carried::with(items(&["gcodes/notes.txt"]));
    let where_it_is = Carried::with(items(&["gcodes/a.gcode"]));

    let queued = on_the_queue.drop_on(&Target::Link(Page::Queue));
    let moved = where_it_is.drop_on(&folder("gcodes"));

    assert!(queued.is_empty(), "{queued:?}");
    assert!(moved.is_empty(), "{moved:?}");
    assert!(!where_it_is.view.is_moving());
    assert_eq!(where_it_is.in_hand.hand.get_untracked(), Hand::default());
}

#[test]
fn a_drop_on_a_folder_is_handed_to_the_files_to_move() {
    let carried = Carried::with(items(&["gcodes/a.gcode"]));

    carried.drop_on(&folder("gcodes/parts"));

    assert!(carried.view.is_moving());
}

#[test]
fn the_label_names_what_is_held_and_how_many() {
    let one = Said::of(&holding(items(&["gcodes/a.gcode"]))).unwrap();
    let two = Said::of(&holding(items(&["gcodes/a.gcode", "gcodes/parts"]))).unwrap();
    let arriving = Said::of(&holding(Held::Arrivals));

    assert_eq!((one.name.as_str(), one.count), ("a.gcode", 1));
    assert_eq!(one.hint, Some(DropWords::ITEMS_HINT));
    assert_eq!((two.name.as_str(), two.count), ("2 items", 2));
    assert_eq!(arriving, None);
}

#[test]
fn a_row_of_the_queue_in_hand_says_its_place_and_nothing_once_put_down() {
    let bench = listing("rw");
    let in_hand = InHand::new(bench.link);

    in_hand.carry_a_row("b.gcode", DropWords::place_in_the_queue(1, 5));

    let said = Said::of(&in_hand.hand.get_untracked()).unwrap();

    assert_eq!(said.name, "b.gcode");
    assert_eq!(said.says.unwrap().words, "Place 2 of 5");

    in_hand.put_the_row_down();

    assert_eq!(in_hand.hand.get_untracked(), Hand::default());
}

#[test]
fn putting_a_row_down_leaves_dragged_files_in_hand() {
    let bench = listing("rw");
    let in_hand = InHand::new(bench.link);

    in_hand.take(items(&["gcodes/a.gcode"]));
    in_hand.put_the_row_down();

    assert!(in_hand.holds_item(&path("gcodes/a.gcode")));
}
