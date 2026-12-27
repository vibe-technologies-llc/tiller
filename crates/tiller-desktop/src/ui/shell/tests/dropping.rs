use std::{fs, path::PathBuf, rc::Rc};

use gpui::{
    ExternalPaths, FileDropEvent, Modifiers, MouseButton, Pixels, Point, TestAppContext, point, px,
};
use tempfile::TempDir;
use tiller_client::Page;

use super::{Bench, server::Server};
use crate::{
    test_folder,
    ui::in_hand::{self, Target},
};

const MOVE: &str = "server.files.move";
const ENQUEUE: &str = "server.job_queue.post_job";
const ON_THE_PAGE: (f32, f32) = (700.0, 500.0);

impl Bench {
    fn with_a_folder_to_drop_on(cx: &mut TestAppContext, server: &Server) -> Self {
        server.keep("gcodes/benchy.gcode", "G28");
        server.keep("gcodes/parts/clip.gcode", "G28");

        let mut bench = Self::live(cx, server);

        bench.click("files");
        bench.until("the folder is read", |bench| {
            bench.shows("file benchy.gcode") && bench.shows("file parts")
        });
        bench
    }

    fn middle_of(&mut self, selector: &'static str) -> Point<Pixels> {
        self.window.debug_bounds(selector).unwrap().center()
    }

    fn hold_over(&mut self, from: &'static str, onto: &'static str) {
        let start = self.middle_of(from);
        let end = self.middle_of(onto);

        self.window
            .simulate_mouse_down(start, MouseButton::Left, Modifiers::default());

        for place in [start + point(px(0.0), px(8.0)), end, end] {
            self.window
                .simulate_mouse_move(place, MouseButton::Left, Modifiers::default());
        }

        self.settle();
    }

    fn let_go_over(&mut self, onto: &'static str) {
        let place = self.middle_of(onto);

        self.window
            .simulate_mouse_up(place, MouseButton::Left, Modifiers::default());
        self.settle();
    }

    fn hold_files_at(&mut self, position: Point<Pixels>, paths: Vec<PathBuf>) {
        self.window.simulate_event(FileDropEvent::Entered {
            position,
            paths: ExternalPaths(paths.into()),
        });
        self.window
            .simulate_event(FileDropEvent::Pending { position });
        self.settle();
    }

    fn drop_files_at(&mut self, position: Point<Pixels>) {
        self.window
            .simulate_event(FileDropEvent::Submit { position });
        self.settle();
    }

    fn told_while_held(&self) -> Option<(String, bool)> {
        self.window
            .read(|cx| in_hand::says(cx).map(|says| (says.words, says.is_refused)))
    }

    fn holds_something(&self) -> bool {
        self.window.read(gpui::App::has_active_drag)
    }

    fn has_landed_on(&self, target: &Target) -> bool {
        self.window.read(|cx| in_hand::has_landed_on(target, cx))
    }
}

fn takes(words: &str) -> (String, bool) {
    (words.to_owned(), false)
}

fn a_new_part(cx: &mut TestAppContext) -> (Rc<TempDir>, Vec<PathBuf>) {
    let folder = test_folder::that_outlives_the_app(cx);
    let file = folder.path().join("new part.gcode");

    fs::write(&file, "G28 Y").unwrap();

    (folder, vec![file])
}

#[gpui::test]
fn a_file_held_over_a_folder_says_where_it_goes_and_moves_there(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::with_a_folder_to_drop_on(cx, &server);

    bench.hold_over("file benchy.gcode", "file parts");

    assert_eq!(bench.told_while_held(), Some(takes("Move to parts")));
    assert_eq!(server.heard(MOVE), 0);

    bench.let_go_over("file parts");
    bench.until("it is moved", |_| server.heard(MOVE) == 1);

    assert!(!bench.holds_something());
}

#[gpui::test]
fn a_file_that_cannot_go_there_says_so_while_it_is_held_and_stays(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::with_a_folder_to_drop_on(cx, &server);

    bench.hold_over("file benchy.gcode", "file parts");

    assert!(bench.told_while_held().unwrap().1);

    bench.let_go_over("file parts");
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(server.heard(MOVE), 0);
}

#[gpui::test]
fn a_file_dropped_on_the_queue_beside_the_page_is_lined_up_and_the_link_says_so(
    cx: &mut TestAppContext,
) {
    let server = Server::that_lined_up(&[]);
    let mut bench = Bench::with_a_folder_to_drop_on(cx, &server);

    bench.hold_over("file benchy.gcode", "queue");

    assert_eq!(bench.told_while_held(), Some(takes("Add to the queue")));

    bench.let_go_over("queue");
    bench.until("it is lined up", |_| server.heard(ENQUEUE) == 1);
    bench.until("the link says that it arrived", |bench| {
        bench.has_landed_on(&Target::Link(Page::Queue))
    });

    assert!(bench.shows("file parts"));
}

#[gpui::test]
fn escape_lets_go_of_what_is_held_and_nothing_moves(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::with_a_folder_to_drop_on(cx, &server);

    bench.hold_over("file benchy.gcode", "file parts");

    assert!(bench.holds_something());

    bench.press("escape");

    assert!(!bench.holds_something());
    assert_eq!(bench.told_while_held(), None);

    bench.let_go_over("file parts");
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(server.heard(MOVE), 0);
}

#[gpui::test]
fn a_file_from_another_program_goes_into_the_folder_it_is_dropped_on(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let (_folder, files) = a_new_part(cx);
    let mut bench = Bench::with_a_folder_to_drop_on(cx, &server);

    let onto = bench.middle_of("file parts");

    bench.hold_files_at(onto, files);

    assert_eq!(bench.told_while_held(), Some(takes("Upload to parts")));

    bench.drop_files_at(onto);
    bench.until("it is there", |_| server.heard_of("upload").len() == 1);

    assert!(server.heard_of("upload")[0].contains("parts"));
}

#[gpui::test]
fn a_file_from_another_program_is_taken_on_the_dashboard_too(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let (_folder, files) = a_new_part(cx);
    let mut bench = Bench::live(cx, &server);
    let (x, y) = ON_THE_PAGE;

    let on_the_page = point(px(x), px(y));

    bench.hold_files_at(on_the_page, files);

    assert!(bench.shows("drop-place"));

    bench.drop_files_at(on_the_page);
    bench.until("it is there", |_| server.heard_of("upload").len() == 1);

    assert!(!bench.shows("drop-place"));
}

#[gpui::test]
fn the_print_stays_in_sight_below_every_page_but_the_dashboard(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    assert!(!bench.shows("now-printing"));

    bench.click("files");

    assert!(bench.shows("now-printing"));

    bench.click("now-printing");

    assert!(!bench.shows("now-printing"));
}
