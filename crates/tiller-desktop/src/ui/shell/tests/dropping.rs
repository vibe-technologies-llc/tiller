use std::{fs, path::PathBuf, rc::Rc, time::Duration};

use gpui::{
    ExternalPaths, FileDropEvent, Modifiers, MouseButton, Pixels, Point, TestAppContext,
    TestBackgroundExecutorExt as _, point, px,
};
use tempfile::TempDir;
use tiller_client::{Page, Uploads};

use super::{Bench, server::Server};
use crate::{
    test_folder,
    ui::{
        in_hand::{self, Target},
        navigation::Shown,
    },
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

    fn is_about_to_open(&self) -> bool {
        self.window.read(in_hand::is_about_to_open)
    }

    fn shown_view(&self) -> Shown {
        self.window
            .read(|cx| self.shell.read(cx).page.as_ref().unwrap().read(cx).shown())
    }

    fn upload_words(&self) -> Vec<String> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.as_ref().unwrap();
            let desk = page.read(cx).files_desk().unwrap();

            desk.sending().read(cx).words_of_each()
        })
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
fn external_files_dropped_on_files_in_the_navigation_upload_to_gcodes(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let (folder, mut files) = a_new_part(cx);
    let mut bench = Bench::live(cx, &server);

    files.push(folder.path().to_owned());

    let onto = bench.middle_of("files");

    bench.hold_files_at(onto, files);
    bench.until("the folder is counted", |bench| {
        bench.told_while_held() == Some(takes("Upload to G-codes, without the folder"))
    });

    bench.drop_files_at(onto);
    bench.until("it is uploaded", |_| server.heard_of("upload").len() == 1);
    bench.until("the link says that it arrived", |bench| {
        bench.has_landed_on(&Target::Link(Page::Files))
    });
    bench.until("the folder refusal is told", |bench| {
        bench.upload_words() == ["Uploaded, 5 B", Uploads::NO_FOLDERS]
    });

    let bodies = server.heard_of("upload");

    assert!(bodies[0].contains("new part.gcode"));
    assert!(bodies[0].contains("G28 Y"));
    assert!(bodies[0].contains("name=\"root\"\r\n\r\ngcodes"));
    assert!(bodies[0].contains("name=\"path\"\r\n\r\n\r\n"));
    assert_eq!(bench.shown_view(), Shown::Page(Page::Dashboard));
}

#[gpui::test]
fn only_a_folder_dropped_on_files_in_the_navigation_is_refused_and_nothing_is_sent(
    cx: &mut TestAppContext,
) {
    let server = Server::start("ready", "standby");
    let folder = test_folder::that_outlives_the_app(cx);
    let mut bench = Bench::live(cx, &server);

    let onto = bench.middle_of("files");

    bench.hold_files_at(onto, vec![folder.path().to_owned()]);
    bench.until("the refusal is told while held", |bench| {
        bench.told_while_held() == Some((Uploads::NO_FOLDERS.to_owned(), true))
    });

    bench.drop_files_at(onto);
    bench.until("the refusal is shown", |bench| {
        bench.upload_words() == [Uploads::NO_FOLDERS]
    });
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(server.heard_of("upload").len(), 0);
    assert!(!bench.has_landed_on(&Target::Link(Page::Files)));
}

#[gpui::test]
fn an_existing_file_dropped_on_files_in_the_navigation_asks_before_replacing(
    cx: &mut TestAppContext,
) {
    let server = Server::start("ready", "standby");
    let folder = test_folder::that_outlives_the_app(cx);
    let file = folder.path().join("benchy.gcode");

    fs::write(&file, "G28 X").unwrap();
    server.keep("gcodes/benchy.gcode", "G28");

    let mut bench = Bench::live(cx, &server);

    let onto = bench.middle_of("files");

    bench.hold_files_at(onto, vec![file]);
    bench.drop_files_at(onto);
    bench.until("it is asked before replacing", |bench| {
        bench.question().as_deref() == Some("Replace benchy.gcode in G-codes?")
    });

    assert_eq!(server.heard_of("upload").len(), 0);

    bench.click("Replace");
    bench.until("it is uploaded", |_| server.heard_of("upload").len() == 1);

    assert!(server.heard_of("upload")[0].contains("G28 X"));
}

#[gpui::test]
fn nothing_is_held_or_aimed_at_after_dropping_on_files_so_it_does_not_open_late(
    cx: &mut TestAppContext,
) {
    let server = Server::start("ready", "standby");
    let (_folder, files) = a_new_part(cx);
    let mut bench = Bench::live(cx, &server);

    let onto = bench.middle_of("files");

    bench.hold_files_at(onto, files);

    assert!(bench.holds_something());
    assert_eq!(bench.told_while_held(), Some(takes("Upload to G-codes")));
    assert!(bench.is_about_to_open());

    bench.drop_files_at(onto);

    assert!(!bench.holds_something());
    assert_eq!(bench.told_while_held(), None);
    assert!(!bench.is_about_to_open());

    bench
        .window
        .executor()
        .advance_clock(Duration::from_secs(1));
    bench.settle();

    assert_eq!(bench.shown_view(), Shown::Page(Page::Dashboard));
}

#[gpui::test]
fn holding_files_over_files_in_the_navigation_still_opens_the_page(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let (_folder, files) = a_new_part(cx);
    let mut bench = Bench::live(cx, &server);

    let onto = bench.middle_of("files");

    bench.hold_files_at(onto, files);
    bench
        .window
        .executor()
        .advance_clock(Duration::from_secs(1));
    bench.settle();

    assert_eq!(bench.shown_view(), Shown::Page(Page::Files));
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
