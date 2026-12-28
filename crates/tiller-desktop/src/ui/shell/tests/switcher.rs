use std::time::Duration;

use gpui::{Entity, Modifiers, TestAppContext, TestBackgroundExecutorExt as _, point, px, size};
use serde_json::json;
use tiller_client::{Destination, FilePath, Page, Switcher};

use super::{
    Bench,
    assistant::{a_bench_for, on_the_printer},
    dashboard::HOME_X,
    pretend_cameras::{PretendCameras, camera},
    server::Server,
};
use crate::{
    preferences::Allowed,
    ui::{navigation::Shown, pages::Files, switcher::SwitcherDialog},
};

const CUBE: &str = "G28\nG1 X10 F3000\n";
const MANY: usize = 40;
const NOTHING_THAT_ACTS: [&str; 7] = [
    "server.",
    "tiller.",
    "machine.",
    "access.",
    "printer.objects.",
    "printer.info",
    "printer.gcode.help",
];
const READS: [&str; 6] = [
    "server.files.roots",
    "server.files.get_directory",
    "server.files.list",
    "server.files.metadata",
    "server.webcams.list",
    "tiller.cameras.list",
];

impl Bench {
    fn click_labelled(&mut self, label: &str) {
        let selector: &'static str = Box::leak(label.to_owned().into_boxed_str());

        self.click(selector);
    }

    fn switcher(&self) -> Option<Entity<SwitcherDialog>> {
        self.window.read(|cx| {
            let body = self.shell.read(cx).overlays.read(cx).dialog_body()?;

            body.downcast::<SwitcherDialog>().ok()
        })
    }

    fn found<T>(&self, look: impl FnOnce(&Switcher) -> T) -> T {
        let switcher = self.switcher().expect("the switcher is open");

        self.window.read(|cx| look(switcher.read(cx).state()))
    }

    fn titles(&self) -> Vec<String> {
        self.found(|switcher| {
            switcher
                .rows()
                .iter()
                .map(|row| row.title.clone())
                .collect()
        })
    }

    fn reached(&self) -> Option<(String, Destination)> {
        self.found(|switcher| {
            let row = &switcher.rows()[switcher.reached()?];

            Some((row.title.clone(), row.destination.clone()))
        })
    }

    fn switch(&mut self) {
        self.press("ctrl-k");
    }

    fn types(&mut self, text: &str) {
        self.window.simulate_input(text);
        self.settle();
    }

    fn until_listed(&mut self, what: &str, title: &str) {
        self.until(what, |bench| bench.titles().iter().any(|row| row == title));
    }

    fn described(&self) -> Option<String> {
        let switcher = self.switcher().unwrap();

        self.window.read(|cx| {
            let field = switcher.read(cx).field().read(cx);

            field.described().map(str::to_owned)
        })
    }

    fn page_shown(&self) -> Shown {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).shown()
        })
    }

    fn files_page(&self) -> Entity<Files> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).files().unwrap().clone()
        })
    }

    fn file_shown(&self) -> Option<FilePath> {
        let files = self.files_page();

        self.window.read(|cx| files.read(cx).shown_file(cx))
    }

    fn file_viewed(&self) -> Option<FilePath> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();
            let viewing = page.read(cx).files_desk()?.viewer().viewing();

            viewing
                .read(cx)
                .read(cx, |_, viewer| viewer.named().cloned())
        })
    }

    fn focused(&mut self) -> Option<gpui::FocusHandle> {
        self.window.update(|window, cx| window.focused(cx))
    }
}

fn server_with_files(files: &[&str]) -> Server {
    let server = Server::start("ready", "standby");

    for file in files {
        server.keep(&format!("gcodes/{file}"), CUBE);
    }

    server
}

fn path(name: &str) -> FilePath {
    FilePath::of_a_gcode(name).unwrap()
}

#[gpui::test]
fn the_key_opens_it_from_a_page_and_a_field_and_escape_gives_the_focus_back(
    cx: &mut TestAppContext,
) {
    let server = server_with_files(&["cube.gcode"]);
    let mut bench = Bench::live(cx, &server);

    bench.switch();

    assert!(bench.switcher().is_some());
    assert!(bench.focus_is_in_the_dialog());

    bench.types("cons");

    assert_eq!(bench.reached().unwrap().0, "Console");

    bench.press("escape");

    assert!(bench.switcher().is_none());

    bench.click("files");
    bench.until("the folder is read", |bench| bench.shows("file cube.gcode"));
    bench.click("Search by name in this folder and below");

    let field = bench.focused();

    bench.switch();
    bench.types("abc");

    assert_eq!(bench.found(|switcher| switcher.text().to_owned()), "abc");

    bench.press("escape");

    assert_eq!(bench.focused(), field);

    bench.types("cu");

    bench.switch();
    bench.waits(WELL_AFTER_A_RELEASE);
    bench.press("ctrl-k");

    assert!(bench.switcher().is_none());
    assert_eq!(bench.focused(), field);
}

#[gpui::test]
fn a_held_key_toggles_it_once_and_the_header_button_opens_it(cx: &mut TestAppContext) {
    let server = server_with_files(&[]);
    let mut bench = Bench::live(cx, &server);

    bench.keeps_down("ctrl-k");
    bench.settle();

    assert!(bench.switcher().is_some());

    bench.key_up("ctrl-k");
    bench.waits(WELL_AFTER_A_RELEASE);
    bench.press("ctrl-k");

    assert!(bench.switcher().is_none());

    bench.window.update(gpui::Window::blur);
    bench.waits(WELL_AFTER_A_RELEASE);
    bench.switch();

    assert!(bench.switcher().is_some());

    bench.press("escape");
    bench.click("switcher");

    assert!(bench.switcher().is_some());

    bench.click("switcher");

    assert!(bench.switcher().is_none());
}

#[gpui::test]
fn it_does_not_open_over_another_dialog(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    bench.ask(&tiller_client::Action::Cancel);

    let question = bench.question();

    bench.switch();
    bench.click("switcher");

    assert!(bench.switcher().is_none());
    assert_eq!(bench.question(), question);

    bench.press("escape");
    bench.click("Printers");
    bench.click("Rename Printer 0");
    bench.switch();

    assert_eq!(bench.question().as_deref(), Some("Rename Printer 0"));
}

#[gpui::test]
fn it_does_not_open_while_an_assistant_asks(cx: &mut TestAppContext) {
    let (_server, mut bench, mut client) = a_bench_for(cx, "standby", Allowed::Asking);

    client.ask("home", &on_the_printer(&json!({})));
    bench.until_asked();
    bench.switch();

    assert!(bench.switcher().is_none());
}

#[gpui::test]
fn what_is_typed_and_entered_leads_to_a_page(cx: &mut TestAppContext) {
    let server = Server::that_lacks_the_macros();
    let mut bench = Bench::live(cx, &server);

    bench.switch();
    bench.types("mesh");
    bench.press("enter");

    assert!(bench.switcher().is_none());
    assert_eq!(bench.page_shown(), Shown::Page(Page::BedMesh));

    bench.switch();

    assert!(!bench.titles().contains(&"Bed mesh".to_owned()));

    bench.types("klipper setup");
    bench.press("enter");

    assert_eq!(bench.page_shown(), Shown::Setup);
}

#[gpui::test]
fn a_file_its_toolpaths_and_the_list_of_files_are_reached(cx: &mut TestAppContext) {
    let server = server_with_files(&["cube.gcode", "parts/lid.gcode"]);
    let mut bench = Bench::live(cx, &server);

    bench.switch();
    bench.types("lid");
    bench.until_listed("the folder below is read", "lid.gcode");
    bench.press("enter");

    bench.until("the page of the file is shown", |bench| {
        bench.shows("file-name")
    });

    assert_eq!(bench.page_shown(), Shown::Page(Page::Files));
    assert_eq!(bench.file_shown(), Some(path("parts/lid.gcode")));

    bench.switch();

    assert!(bench.titles().contains(&"Files".to_owned()));

    bench.types("files");
    bench.press("enter");

    assert_eq!(bench.file_shown(), None);
    assert!(!bench.shows("file-name"));

    bench.click("dashboard");
    bench.switch();
    bench.types("cube");
    bench.until_listed("the files are read", "cube.gcode");
    bench.press("down");

    assert_eq!(
        bench.reached().unwrap().1,
        Destination::Toolpaths(path("cube.gcode"))
    );

    bench.press("enter");

    assert_eq!(bench.page_shown(), Shown::Page(Page::Viewer));
    assert_eq!(bench.file_viewed(), Some(path("cube.gcode")));
}

#[gpui::test]
fn a_camera_is_reached_by_its_name(cx: &mut TestAppContext) {
    let cameras = PretendCameras::of(vec![camera("front", "pictures")]);
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::live(cx, &server);

    bench.switch();
    bench.types("fron");
    bench.until_listed("the cameras are read", "front");
    bench.press("enter");

    assert_eq!(bench.page_shown(), Shown::Camera);
}

#[gpui::test]
fn another_printer_is_reached_by_a_click_or_enter(cx: &mut TestAppContext) {
    let (first, second) = (server_with_files(&[]), server_with_files(&[]));

    let mut bench = Bench::open(cx, &[&first, &second]);

    bench.until("the first is followed", |bench| {
        bench.title().ends_with("Printer 0")
    });
    bench.switch();

    assert!(bench.titles().contains(&"Printer 1".to_owned()));
    assert!(!bench.titles().contains(&"Printer 0".to_owned()));

    bench.types("printer 1");
    bench.press("enter");
    bench.until("the second is followed", |bench| {
        bench.title().ends_with("Printer 1")
    });

    bench.switch();
    bench.types("all printers");
    bench.click("place All printers");

    assert_eq!(bench.page_shown(), Shown::Overview);

    bench.switch();

    assert!(bench.titles().contains(&"Printer 0".to_owned()));
    assert!(bench.titles().contains(&"Printer 1".to_owned()));

    bench.types("printer 0");
    bench.click("place Printer 0");
    bench.until("the first is followed again", |bench| {
        bench.title().ends_with("Printer 0")
    });

    assert_eq!(bench.page_shown(), Shown::Page(Page::Dashboard));
}

#[gpui::test]
fn with_one_printer_all_printers_still_leads_there(cx: &mut TestAppContext) {
    let server = server_with_files(&[]);
    let mut bench = Bench::live(cx, &server);

    bench.switch();
    bench.types("all printers");
    bench.press("enter");

    assert_eq!(bench.page_shown(), Shown::Overview);
}

#[gpui::test]
fn shift_escape_and_the_stop_button_stop_the_printer_while_it_is_open(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    bench.switch();
    bench.press("shift-escape");
    bench.until("the key is heard", |_| {
        server.heard("printer.emergency_stop") == 1
    });
    bench.click("emergency-stop");
    bench.until("the press is heard", |_| {
        server.heard("printer.emergency_stop") == 2
    });

    assert!(bench.switcher().is_some());
}

#[gpui::test]
fn the_stop_button_stays_in_sight_at_the_smallest_window_with_the_switcher_open(
    cx: &mut TestAppContext,
) {
    let server = server_with_files(&[]);
    let mut bench = Bench::live(cx, &server);

    for width in [1280.0, 720.0] {
        bench.window.simulate_resize(size(px(width), px(560.0)));
        bench.switch();

        let stop = bench.window.debug_bounds("emergency-stop").unwrap();
        let button = bench.window.debug_bounds("switcher").unwrap();
        let dialog = bench.window.debug_bounds("dialog").unwrap();

        assert!(stop.right() <= px(width), "{width}");
        assert!(stop.size.width >= px(80.0), "{width}");
        assert!(button.right() <= stop.left(), "{width}");
        assert!(dialog.top() >= stop.bottom(), "{width}");

        assert_eq!(
            button.size.width < px(60.0),
            width < 1200.0,
            "{width} {button:?}"
        );

        bench.press("escape");
    }
}

#[gpui::test]
fn opening_it_and_going_places_sends_nothing_but_reads(cx: &mut TestAppContext) {
    let cameras = PretendCameras::of(vec![camera("front", "pictures")]);
    let server = Server::that_shows(&cameras);

    server.keep("gcodes/cube.gcode", CUBE);

    let mut bench = Bench::live(cx, &server);

    bench.until_nothing_is_asked_any_more(&server);

    let before = server.everything_heard().len();

    bench.switch();
    bench.types("cube");
    bench.until_listed("the files are read", "cube.gcode");

    for keys in ["down", "up", "pagedown", "pageup"] {
        bench.press(keys);
    }

    let asked: Vec<_> = server.everything_heard().split_off(before);

    assert_ne!(asked, Vec::<String>::new());
    assert!(
        asked.iter().all(|said| READS.contains(&said.as_str())),
        "{asked:?}"
    );

    for wanted in ["cube", "fron", "mesh", "lights", "machine"] {
        bench.press("escape");
        bench.switch();
        bench.types(wanted);
        bench.press("enter");
    }

    bench.until_nothing_is_asked_any_more(&server);

    let asked = server.everything_heard().split_off(before);

    assert!(
        asked.iter().all(|said| NOTHING_THAT_ACTS
            .iter()
            .any(|start| said.starts_with(start))),
        "{asked:?}"
    );
}

#[gpui::test]
fn the_keys_move_through_the_rows_and_keep_the_reached_one_in_sight(cx: &mut TestAppContext) {
    let files: Vec<_> = (0..MANY).map(|at| format!("part {at:02}.gcode")).collect();
    let names: Vec<_> = files.iter().map(String::as_str).collect();
    let server = server_with_files(&names);
    let mut bench = Bench::live(cx, &server);

    bench.window.simulate_resize(size(px(1280.0), px(560.0)));
    bench.switch();
    bench.types("part");
    bench.until_listed("the files are read", "part 39.gcode");

    let count = bench.titles().len();
    let scroll = |bench: &Bench| {
        let switcher = bench.switcher().unwrap();

        bench
            .window
            .read(|cx| switcher.read(cx).scroll().offset().y)
    };
    let index = |bench: &Bench| bench.found(Switcher::reached).unwrap();

    assert_eq!(index(&bench), 0);
    assert!(count > 10);

    bench.press("up");

    assert_eq!(index(&bench), count - 1);
    assert!(scroll(&bench) < px(0.0));

    bench.press("down");

    assert_eq!(index(&bench), 0);
    assert_eq!(scroll(&bench), px(0.0));

    bench.press("pagedown");

    assert_eq!(index(&bench), count - 1);
    assert!(scroll(&bench) < px(0.0));

    let list = bench.window.debug_bounds("places").unwrap();
    let title = bench.reached().unwrap().0;
    let selector: &'static str = Box::leak(format!("place {title}").into_boxed_str());
    let row = bench.window.debug_bounds(selector).unwrap();

    assert!(
        row.top() >= list.top() && row.bottom() <= list.bottom(),
        "{row:?}"
    );

    bench.press("pageup");

    assert_eq!(index(&bench), 0);

    bench.press("home");
    bench.types("x");

    assert_eq!(bench.found(|switcher| switcher.text().to_owned()), "xpart");

    bench.press("end");
    bench.types("y");

    assert_eq!(bench.found(|switcher| switcher.text().to_owned()), "xparty");
}

#[gpui::test]
fn what_arrives_while_it_is_open_reaches_the_list(cx: &mut TestAppContext) {
    let (server, other) = (server_with_files(&[]), server_with_files(&[]));

    let mut bench = Bench::open(cx, &[&server, &other]);

    bench.until("the first is followed", |bench| {
        bench.title().ends_with("Printer 0")
    });
    bench.switch();
    bench.types("late");

    assert_eq!(bench.titles(), Vec::<String>::new());

    bench.until("nothing more is being read", |bench| {
        bench.found(Switcher::nothing) == Some("Nothing found. Try another name or fewer letters.")
    });

    server.keep("gcodes/late.gcode", CUBE);
    server.tell(
        "notify_filelist_changed",
        &json!([{
            "action": "create_file",
            "item": {
                "root": "gcodes",
                "path": "late.gcode",
                "modified": 3.0,
                "size": 3,
                "permissions": "rw"
            }
        }]),
    );
    bench.until_listed("the new file is listed", "late.gcode");

    bench.window.update(|_, cx| {
        let desk = bench.shell.read(cx).desk.clone();
        let address = desk.read(cx).printers()[1].address.0.clone();

        desk.update(cx, |desk, cx| desk.rename(&address, "Latecomer", cx));
    });
    bench.until_listed("the printer's new name is listed", "Latecomer");
}

#[gpui::test]
fn a_screen_reader_is_told_the_row_reached_and_how_many_there_are(cx: &mut TestAppContext) {
    let server = server_with_files(&[]);
    let mut bench = Bench::live(cx, &server);

    bench.switch();

    assert!(bench.shows("Go to"));
    assert!(bench.shows("places"));

    bench.types("mesh");

    assert_eq!(
        bench.described().as_deref(),
        Some("Bed mesh. The shape of the bed. 1 place")
    );

    bench.types("zzzz");

    assert_eq!(
        bench.described(),
        bench.found(Switcher::nothing).map(str::to_owned)
    );
    assert!(bench.shows("nothing"));
}

#[gpui::test]
fn a_click_outside_the_rows_of_the_dialog_takes_nothing(cx: &mut TestAppContext) {
    let server = server_with_files(&[]);
    let mut bench = Bench::live(cx, &server);

    bench.switch();

    let dialog = bench.window.debug_bounds("dialog").unwrap();

    bench.window.simulate_click(
        point(dialog.center().x, dialog.top() + px(30.0)),
        Modifiers::default(),
    );
    bench.settle();

    assert!(bench.switcher().is_some());
    assert_eq!(bench.page_shown(), Shown::Page(Page::Dashboard));
}

fn editing_the_cube(cx: &mut TestAppContext, server: &Server) -> Bench {
    let mut bench = Bench::with_the_cube(cx, server, CUBE);

    bench.press("ctrl-end");
    bench.type_text("G1 X20\n");
    bench
}

#[gpui::test]
fn unsaved_text_is_asked_about_before_the_switcher_leaves_it(cx: &mut TestAppContext) {
    let server = server_with_files(&["other.gcode"]);
    let mut bench = editing_the_cube(cx, &server);

    for wanted in ["mesh", "other"] {
        bench.switch();

        assert!(bench.switcher().is_some(), "{wanted}");

        bench.types(wanted);
        bench.until_as_time_goes_by("it is listed", |bench| !bench.titles().is_empty());
        bench.press("enter");

        assert!(bench.question().is_some(), "{wanted}");

        bench.press("escape");

        assert_eq!(bench.page_shown(), Shown::Editor, "{wanted}");
    }

    bench.switch();
    bench.types("other");
    bench.press("enter");

    let yes = bench
        .edited(tiller_client::Editor::leaving)
        .flatten()
        .unwrap()
        .yes;

    bench.click_labelled(&yes);
    bench.until("the page of the other file is shown", |bench| {
        bench.page_shown() == Shown::Page(Page::Files) && bench.shows("file-name")
    });

    assert_eq!(bench.file_shown(), Some(path("other.gcode")));
    assert_eq!(server.kept("gcodes/cube.gcode").as_deref(), Some(CUBE));
}

const HOMES_X: &str = "G28 X";

impl Bench {
    fn about_to_choose_the_dashboard_from_the_home_button(
        cx: &mut TestAppContext,
        server: &Server,
    ) -> Self {
        let mut bench = Self::whole_page(cx, server);

        bench.tabs_to(HOME_X);
        bench.until_nothing_is_asked_any_more(server);
        bench.switch();
        bench.types("dashboard");
        bench
    }

    fn keeps_down(&mut self, key: &'static str) {
        for is_held in [false, false, true, false, true, false] {
            self.key_down(key, is_held);
            self.settle();
        }
    }

    fn until_x_is_homed(&mut self, server: &Server) {
        self.until("the printer is told to home X", |_| {
            server.heard(HOMES_X) == 1
        });
    }
}

#[gpui::test]
fn an_enter_kept_down_after_choosing_a_row_presses_nothing(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::about_to_choose_the_dashboard_from_the_home_button(cx, &server);

    let before = server.everything_heard().len();

    bench.key_down("enter", false);
    bench.settle();

    assert!(bench.switcher().is_none());

    bench.keeps_down("enter");
    bench.key_up("enter");
    bench.until_nothing_is_asked_any_more(&server);

    let asked = server.everything_heard().split_off(before);

    assert!(
        asked.iter().all(|said| NOTHING_THAT_ACTS
            .iter()
            .any(|start| said.starts_with(start))),
        "{asked:?}"
    );

    bench.waits(WELL_AFTER_A_RELEASE);
    bench.press("enter");
    bench.until_x_is_homed(&server);
}

const WELL_AFTER_A_RELEASE: Duration = Duration::from_millis(100);
const AFTER_ANY_REPEAT: Duration = Duration::from_secs(6);

impl Bench {
    fn waits(&mut self, time: Duration) {
        self.window.executor().advance_clock(time);
        self.settle();
    }

    fn chooses_with_an_enter_never_released(&mut self) {
        self.key_down("enter", false);
        self.settle();

        assert!(self.switcher().is_none());
    }
}

#[gpui::test]
fn a_release_followed_at_once_by_a_repeat_is_the_same_enter(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::about_to_choose_the_dashboard_from_the_home_button(cx, &server);

    bench.chooses_with_an_enter_never_released();
    bench.key_up("enter");
    bench.keeps_down("enter");
    bench.key_up("enter");
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(server.heard(HOMES_X), 0);

    bench.waits(WELL_AFTER_A_RELEASE);
    bench.press("enter");
    bench.until_x_is_homed(&server);
}

#[gpui::test]
fn a_release_that_never_came_is_forgotten_with_the_windows_focus(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::about_to_choose_the_dashboard_from_the_home_button(cx, &server);

    bench.window.update(|window, _| window.activate_window());
    bench.settle();
    bench.chooses_with_an_enter_never_released();
    bench.window.deactivate_window();
    bench.settle();

    assert!(bench.window.update(|window, _| !window.is_window_active()));

    bench.window.update(|window, _| window.activate_window());
    bench.settle();
    bench.press("enter");
    bench.until_x_is_homed(&server);
}

#[gpui::test]
fn a_release_that_never_came_is_forgotten_after_a_while(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::about_to_choose_the_dashboard_from_the_home_button(cx, &server);

    bench.chooses_with_an_enter_never_released();
    bench.waits(AFTER_ANY_REPEAT);
    bench.press("enter");
    bench.until_x_is_homed(&server);
}

#[gpui::test]
fn a_release_that_never_came_is_forgotten_at_another_key(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::about_to_choose_the_dashboard_from_the_home_button(cx, &server);

    bench.chooses_with_an_enter_never_released();
    bench.press("a");
    bench.press("enter");
    bench.until_x_is_homed(&server);
}

#[gpui::test]
fn the_stop_key_gets_through_while_a_chosen_enter_is_down(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    bench.switch();
    bench.types("dashboard");
    bench.chooses_with_an_enter_never_released();
    bench.press("shift-escape");
    bench.until("the stop is heard", |_| {
        server.heard("printer.emergency_stop") == 1
    });
}

#[gpui::test]
fn an_escape_kept_down_closes_the_switcher_and_nothing_under_it(cx: &mut TestAppContext) {
    let server = server_with_files(&["cube.gcode"]);
    let mut bench = editing_the_cube(cx, &server);

    bench.press("ctrl-f");

    assert!(bench.shows("Next"));

    bench.switch();
    bench.key_down("escape", false);
    bench.settle();

    assert!(bench.switcher().is_none());

    bench.keeps_down("escape");
    bench.key_up("escape");

    assert!(bench.shows("Next"));

    bench.waits(WELL_AFTER_A_RELEASE);
    bench.press("escape");

    assert!(!bench.shows("Next"));
}

#[gpui::test]
fn the_bubble_of_the_narrow_button_is_clear_of_the_stop_and_gone_once_pressed(
    cx: &mut TestAppContext,
) {
    let server = server_with_files(&[]);
    let mut bench = Bench::live(cx, &server);

    for (width, height) in [(720.0, 560.0), (900.0, 700.0), (1199.0, 800.0)] {
        bench.window.simulate_resize(size(px(width), px(height)));
        bench.settle();

        let stop = bench.window.debug_bounds("emergency-stop").unwrap();
        let button = bench.window.debug_bounds("switcher").unwrap();

        bench
            .window
            .simulate_mouse_move(button.center(), None, Modifiers::default());
        bench.settle();

        let bubble = bench.window.debug_bounds("told-below").unwrap();

        assert!(!bubble.intersects(&stop), "{width} {bubble:?} {stop:?}");
        assert!(bubble.top() >= stop.bottom(), "{width}");
        assert!(bubble.right() <= button.right(), "{width}");
        assert!(bubble.left() >= px(0.0), "{width}");

        bench.click("switcher");

        assert!(bench.switcher().is_some(), "{width}");
        assert!(!bench.shows("told-below"));

        bench.press("escape");
        bench.waits(WELL_AFTER_A_RELEASE);

        assert!(bench.switcher().is_none(), "{width}");
        assert!(!bench.shows("told-below"));

        bench
            .window
            .simulate_mouse_move(point(px(1.0), px(300.0)), None, Modifiers::default());
        bench.settle();
    }

    let button = bench.window.debug_bounds("switcher").unwrap();

    bench
        .window
        .simulate_mouse_move(button.center(), None, Modifiers::default());

    assert!(bench.shows("told-below"));

    bench.switch();

    assert!(!bench.shows("told-below"));
}
