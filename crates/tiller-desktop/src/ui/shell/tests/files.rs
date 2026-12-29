use std::{
    fs::{self, File},
    io::Read as _,
    path::PathBuf,
    time::Duration,
};

use gpui::{
    Entity, ExternalPaths, FileDropEvent, Modifiers, TestAppContext,
    TestBackgroundExecutorExt as _, point, px,
};
use serde_json::json;
use tempfile::TempDir;
use zip::ZipArchive;

use super::{
    Bench, WELL_AFTER_A_RELEASE,
    server::{PackMode, Server, a_report_of},
    signing_in::Way,
};
use crate::{test_folder, ui::pages::FileList};

const THOUSANDS: usize = 4000;
const MOST_ROWS_IN_SIGHT: usize = 30;
const DELETE: &str = "server.files.delete_file";
const MOVE: &str = "server.files.move";
const DIRECTORY: &str = "server.files.get_directory";
const TOKEN: &str = "access.oneshot_token";
const PACK: &str = "tiller.files.pack";

impl Bench {
    fn with_the_files(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench.click("files");
        bench
    }

    fn files(&self) -> Entity<FileList> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();
            let files = page.read(cx).files().unwrap();

            files.read(cx).list(cx)
        })
    }

    fn chosen_files(&self) -> Vec<String> {
        let list = self.files();

        self.window.read(|cx| {
            let selection = list.read(cx).selection();
            let targets = selection.targets();

            targets
                .iter()
                .filter(|path| selection.has(path))
                .map(|path| path.name().to_owned())
                .collect()
        })
    }

    fn enter_the_files(&mut self) {
        let list = self.files();

        self.window
            .update(|window, cx| list.update(cx, |list, cx| list.take_the_focus(window, cx)));
        self.settle();
    }

    fn told_words(&self) -> Vec<String> {
        self.window.read(|cx| {
            let overlays = self.shell.read(cx).overlays.read(cx);

            overlays
                .told()
                .into_iter()
                .map(|(words, _)| words)
                .collect()
        })
    }

    fn sending_words(&self) -> Vec<String> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();
            let desk = page.read(cx).files_desk().unwrap();

            desk.sending().read(cx).words_of_each()
        })
    }

    fn drop_onto_the_page(&mut self, paths: Vec<PathBuf>) {
        let position = point(px(700.0), px(500.0));

        self.window.simulate_event(FileDropEvent::Entered {
            position,
            paths: ExternalPaths(paths.into()),
        });
        self.settle();
        self.window
            .simulate_event(FileDropEvent::Submit { position });
        self.settle();
    }
}

fn folder_with(cx: &mut TestAppContext, files: &[(&str, &str)]) -> std::rc::Rc<TempDir> {
    let folder = test_folder::that_outlives_the_app(cx);

    for (name, text) in files {
        fs::write(folder.path().join(name), text).unwrap();
    }

    folder
}

#[gpui::test]
fn of_a_folder_of_thousands_only_the_rows_in_sight_are_drawn(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    for index in 0..THOUSANDS {
        server.keep(&format!("gcodes/part {index:04}.gcode"), "G28");
    }

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| {
        bench.shows("file part 0000.gcode")
    });

    let list = bench.files();

    assert!(bench.window.read(|cx| list.read(cx).rows_drawn) < MOST_ROWS_IN_SIGHT);

    bench.enter_the_files();
    bench.press("end");

    assert!(bench.shows("file part 3999.gcode"));
    assert!(!bench.shows("file part 0000.gcode"));
    assert!(bench.window.read(|cx| list.read(cx).rows_drawn) < MOST_ROWS_IN_SIGHT);
    assert_eq!(server.heard(DIRECTORY), 1);
}

#[gpui::test]
fn the_files_take_the_clock_of_another_app(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    server.keep("gcodes/benchy.gcode", "G28");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| {
        bench.shows("file benchy.gcode")
    });
    bench.until_nothing_is_asked_any_more(&server);

    let list = bench.files();
    let before = bench.window.read(|cx| list.read(cx).times_drawn);

    bench.another_app_wants_twelve_hours(&server);

    bench.until("the list is drawn with the other clock", |bench| {
        bench.window.read(|cx| list.read(cx).times_drawn) > before
    });
}

#[gpui::test]
fn a_temperature_does_not_draw_the_files_again(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    server.keep("gcodes/benchy.gcode", "G28");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| {
        bench.shows("file benchy.gcode")
    });
    bench.warm_the_nozzle(&server, 40.0);

    let list = bench.files();
    let before = bench.window.read(|cx| list.read(cx).times_drawn);

    bench.warm_the_nozzle(&server, 41.0);

    assert_eq!(bench.window.read(|cx| list.read(cx).times_drawn), before);
}

#[gpui::test]
fn the_file_being_printed_is_not_deleted_and_the_reason_is_told(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");

    server.keep("gcodes/benchy.gcode", "G28");
    server.keep("gcodes/cube.gcode", "G28");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| {
        bench.shows("file benchy.gcode")
    });
    bench.click("deeds of benchy.gcode");
    bench.click("Delete");

    assert_eq!(bench.question(), None);
    assert!(bench.shows("Delete"));

    bench.press("escape");
    bench.click("deeds of cube.gcode");
    bench.click("Delete");

    assert_eq!(bench.question().as_deref(), Some("Delete cube.gcode?"));

    server.refuse(DELETE, "File currently in use");
    bench.click("Delete");
    bench.until("the refusal is told", |bench| {
        bench.told_words() == ["File currently in use"]
    });

    assert_eq!(server.heard(DELETE), 1);
    assert!(bench.shows("file cube.gcode"));
}

#[gpui::test]
fn files_dropped_onto_the_page_go_one_after_another_into_the_open_folder(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let folder = folder_with(
        cx,
        &[("benchy.gcode", "G28 X"), ("new part.gcode", "G28 Y")],
    );

    server.keep("gcodes/parts/benchy.gcode", "G28");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| bench.shows("file parts"));
    bench.click("file parts");
    bench.until("the folder inside is read", |bench| {
        bench.shows("file benchy.gcode")
    });
    bench.drop_onto_the_page(vec![
        folder.path().join("benchy.gcode"),
        folder.path().join("new part.gcode"),
        folder.path().to_owned(),
    ]);
    bench.until("it is asked before a file is replaced", |bench| {
        bench.question().as_deref() == Some("Replace benchy.gcode in parts?")
    });
    bench.until("the other one is there", |_| {
        server.heard_of("upload").len() == 1
    });
    bench.click("Replace");
    bench.until("both are there", |_| server.heard_of("upload").len() == 2);
    bench.until("the list tells of it", |bench| {
        bench.sending_words()
            == [
                "Uploaded, 5 B",
                "Uploaded, 5 B",
                "A folder cannot be uploaded, only the files in it.",
            ]
    });

    let bodies = server.heard_of("upload");

    assert!(bodies[0].contains("G28 Y"));
    assert!(bodies[1].contains("G28 X"));
    assert!(bodies.iter().all(|body| body.contains("parts")));
    assert_eq!(server.heard(TOKEN), 0);
}

#[gpui::test]
fn an_answer_that_is_not_given_keeps_the_file_that_is_there(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let folder = folder_with(cx, &[("benchy.gcode", "G28 X")]);

    server.keep("gcodes/benchy.gcode", "G28");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| {
        bench.shows("file benchy.gcode")
    });
    bench.drop_onto_the_page(vec![folder.path().join("benchy.gcode")]);
    bench.until("it is asked", |bench| bench.question().is_some());
    bench.press("escape");
    bench.until("it is called off", |bench| {
        bench.sending_words() == ["Called off"]
    });

    assert_eq!(server.heard_of("upload"), [""; 0]);
    assert_eq!(bench.question(), None);
}

#[gpui::test]
fn rows_are_chosen_with_the_keyboard_and_the_pointer(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    for name in ["a", "b", "c", "d"] {
        server.keep(&format!("gcodes/{name}.gcode"), "G28");
    }

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| bench.shows("file a.gcode"));
    bench.click("sort by Name");
    bench.enter_the_files();
    bench.press("down shift-down shift-down");

    assert_eq!(bench.chosen_files(), ["a.gcode", "b.gcode", "c.gcode"]);

    bench.press("escape");

    assert_eq!(bench.chosen_files(), [""; 0]);

    bench.press("ctrl-a");

    assert_eq!(bench.chosen_files().len(), 4);

    bench.click("select b.gcode");

    assert_eq!(bench.chosen_files(), ["a.gcode", "c.gcode", "d.gcode"]);

    bench.press("delete");

    assert_eq!(bench.question().as_deref(), Some("Delete 3 files?"));

    bench.press("escape");
    bench.waits(WELL_AFTER_A_RELEASE);
    bench.press("escape");

    let row = bench.window.debug_bounds("file d.gcode").unwrap().center();

    let secondary = bench.window.update(|_, cx| Modifiers::secondary_key(cx));

    bench.window.simulate_click(row, secondary);

    assert_eq!(bench.chosen_files(), ["d.gcode"]);
}

#[gpui::test]
fn the_keyboard_goes_into_an_empty_folder_and_back_up(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    server.keep("gcodes/parts/.keep", "");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| bench.shows("file parts"));
    bench.click("file parts");
    bench.until("it was read", |bench| {
        server.heard(DIRECTORY) == 2 && !bench.shows("file parts")
    });
    bench.press("backspace");
    bench.until("the folder above is shown", |bench| {
        bench.shows("file parts")
    });
    bench.press("home enter");
    bench.until("it is opened with a key too", |bench| {
        !bench.shows("file parts")
    });
}

#[gpui::test]
fn a_file_is_renamed_from_its_own_page_which_then_shows_the_new_name(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    server.keep("gcodes/benchy.gcode", "G28");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| {
        bench.shows("file benchy.gcode")
    });
    bench.click("file benchy.gcode");
    bench.until("its page is shown", |bench| bench.shows("file-name"));
    bench.click("Rename");
    bench.press("ctrl-a");
    bench.window.simulate_input("boat.gcode");
    bench.press("enter");
    bench.until("it is moved", |_| server.heard(MOVE) == 1);
    server.tell(
        "notify_filelist_changed",
        &json!([{
            "action": "move_file",
            "item": {
                "root": "gcodes",
                "path": "boat.gcode",
                "modified": 2.0,
                "size": 3,
                "permissions": "rw"
            },
            "source_item": {"root": "gcodes", "path": "benchy.gcode"}
        }]),
    );
    bench.until("its page is back", |bench| {
        bench.question().is_none() && bench.shows("file-name")
    });
    bench.click("← G-codes");
    bench.until("the folder shows the new name", |bench| {
        bench.shows("file boat.gcode") && !bench.shows("file benchy.gcode")
    });
}

#[gpui::test]
fn behind_a_login_a_download_brings_a_token_and_lands_where_it_was_asked_to(
    cx: &mut TestAppContext,
) {
    let server = Server::that_forces_logins();
    let folder = folder_with(cx, &[]);
    let into = folder.path().join("benchy.gcode");

    server.keep("gcodes/benchy.gcode", "G28 Z");

    let mut bench = Bench::signed_in(cx, &server, Way::User);

    bench.click("files");
    bench.until("the folder is read", |bench| {
        bench.shows("file benchy.gcode")
    });
    bench.click("deeds of benchy.gcode");
    bench.click("Download");
    bench
        .window
        .platform()
        .simulate_new_path_selection(|_| Some(into.clone()));
    bench.until("it is there", |bench| {
        bench.sending_words() == ["Downloaded, 5 B"]
    });

    assert_eq!(fs::read_to_string(&into).unwrap(), "G28 Z");
    assert!(server.heard(TOKEN) >= 1);
}

#[gpui::test]
fn the_columns_chosen_are_there_again_after_a_restart(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    server.keep("gcodes/benchy.gcode", "G28");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| bench.shows("sort by Size"));
    bench.click("Columns");
    bench.click("Size");
    bench.press("escape");

    assert!(!bench.shows("sort by Size"));

    let mut bench = bench.restart();

    bench.until("the folder is read again", |bench| {
        bench.shows("sort by Modified")
    });

    assert!(!bench.shows("sort by Size"));
    assert!(bench.saved().contains("version = 12"));
}

#[gpui::test]
fn the_page_of_a_file_fills_in_all_that_the_check_found(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    server.keep("gcodes/benchy.gcode", "G28");
    server.says_of_a_check("running", &serde_json::Value::Null);

    let mut bench = Bench::with_the_files(cx, &server);

    bench
        .window
        .simulate_resize(gpui::size(px(1280.0), px(3600.0)));
    bench.until("the folder is read", |bench| {
        bench.shows("file benchy.gcode")
    });
    bench.click("file benchy.gcode");
    bench.until("the file is being checked", |bench| {
        bench.shows("The file is being checked right now. What is in it is not known yet.")
    });

    server.says_of_a_check("checked", &a_report_of(36));
    server.tells_that_a_file_was_checked("benchy.gcode");
    bench.until("the findings are there", |bench| {
        bench.shows("Ends the print: 12")
    });

    assert!(bench.shows("Can do harm: 12") && bench.shows("Worth a look: 12"));
    assert!(bench.shows("Finding 3, Line 30"));
    assert!(!bench.shows("Finding 36, Line 360"));
    assert!(!bench.shows("Moving before homing: Switched off"));

    bench.click("Show all 12: Ends the print");
    bench.click("What was looked at");

    assert!(bench.shows("Finding 36, Line 360"));
    assert!(bench.shows("Show fewer: Ends the print"));
    assert!(bench.shows("Moving before homing: Switched off"));
}

#[gpui::test]
fn a_selection_downloads_as_a_whole_zip_and_stays_selected(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let folder = folder_with(cx, &[]);
    let into = folder.path().join("packed.zip");

    server.with_packing(PackMode::Whole);
    server.keep("gcodes/benchy.gcode", "G28\nG1 X10");
    server.keep("gcodes/parts/clip.gcode", "G28 Z");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| {
        bench.shows("file benchy.gcode") && bench.shows("file parts")
    });
    bench.enter_the_files();
    bench.press("ctrl-a");
    bench.click("Download");
    bench.until("it asks where to save", |bench| {
        bench.window.platform().did_prompt_for_new_path()
    });

    assert_eq!(server.heard(PACK), 0);

    bench
        .window
        .platform()
        .simulate_new_path_selection(|_| Some(into.clone()));
    bench.until("the archive is saved", |bench| {
        bench
            .sending_words()
            .iter()
            .any(|words| words.starts_with("Downloaded, "))
    });

    assert_eq!(server.heard(PACK), 1);

    let mut archive = ZipArchive::new(File::open(&into).unwrap()).unwrap();
    let mut benchy = String::new();
    let mut clip = String::new();

    archive
        .by_name("gcodes/benchy.gcode")
        .unwrap()
        .read_to_string(&mut benchy)
        .unwrap();
    archive
        .by_name("gcodes/parts/clip.gcode")
        .unwrap()
        .read_to_string(&mut clip)
        .unwrap();

    assert_eq!(archive.len(), 2);
    assert_eq!(benchy, "G28\nG1 X10");
    assert_eq!(clip, "G28 Z");
    assert_eq!(bench.chosen_files(), ["benchy.gcode", "parts"]);
    assert_eq!(server.heard(TOKEN), 0);
}

#[gpui::test]
fn a_broken_off_archive_leaves_nothing_and_says_so(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let folder = folder_with(cx, &[]);
    let into = folder.path().join("broken.zip");

    server.with_packing(PackMode::BreaksOff);
    server.keep("gcodes/a.gcode", "G28\nG1 X10");
    server.keep("gcodes/b.gcode", "G28 Z");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| {
        bench.shows("file a.gcode") && bench.shows("file b.gcode")
    });
    bench.enter_the_files();
    bench.press("ctrl-a");
    bench.click("Download");
    bench.until("it asks where to save", |bench| {
        bench.window.platform().did_prompt_for_new_path()
    });
    bench
        .window
        .platform()
        .simulate_new_path_selection(|_| Some(into.clone()));
    bench.until("the break is told", |bench| {
        bench.sending_words() == ["The archive broke off before it was finished."]
    });

    let entries: Vec<_> = fs::read_dir(folder.path()).unwrap().collect();

    assert!(entries.is_empty());
}

#[gpui::test]
fn stopping_an_archive_download_leaves_nothing(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let folder = folder_with(cx, &[]);
    let into = folder.path().join("stopped.zip");

    server.with_packing(PackMode::Stalls);
    server.keep("gcodes/a.gcode", "G28\nG1 X10");
    server.keep("gcodes/b.gcode", "G28 Z");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| {
        bench.shows("file a.gcode") && bench.shows("file b.gcode")
    });
    bench.enter_the_files();
    bench.press("ctrl-a");
    bench.click("Download");
    bench.until("it asks where to save", |bench| {
        bench.window.platform().did_prompt_for_new_path()
    });
    bench
        .window
        .platform()
        .simulate_new_path_selection(|_| Some(into.clone()));
    bench.until("some bytes have arrived", |bench| {
        bench
            .window
            .background_executor()
            .advance_clock(Duration::from_millis(300));
        bench
            .sending_words()
            .iter()
            .any(|words| words.ends_with(" downloaded") && !words.starts_with("0 B"))
    });
    bench.click("Call off stopped.zip");
    bench.until("the partial file is gone", |_| {
        fs::read_dir(folder.path()).unwrap().next().is_none()
    });
}

#[gpui::test]
fn a_busy_server_refusing_an_archive_is_told_in_words(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let folder = folder_with(cx, &[]);
    let into = folder.path().join("busy.zip");

    server.with_packing(PackMode::Busy);
    server.keep("gcodes/a.gcode", "G28");
    server.keep("gcodes/b.gcode", "G28 Z");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| {
        bench.shows("file a.gcode") && bench.shows("file b.gcode")
    });
    bench.enter_the_files();
    bench.press("ctrl-a");
    bench.click("Download");
    bench.until("it asks where to save", |bench| {
        bench.window.platform().did_prompt_for_new_path()
    });
    bench
        .window
        .platform()
        .simulate_new_path_selection(|_| Some(into.clone()));
    bench.until("503 is told in words", |bench| {
        bench
            .sending_words()
            .iter()
            .any(|words| words.contains("Too many archives"))
    });

    assert!(!into.exists());
}

#[gpui::test]
fn a_cancelled_archive_dialog_asks_the_server_nothing(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    server.with_packing(PackMode::Whole);
    server.keep("gcodes/a.gcode", "G28");
    server.keep("gcodes/b.gcode", "G28 Z");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| {
        bench.shows("file a.gcode") && bench.shows("file b.gcode")
    });
    bench.enter_the_files();
    bench.press("ctrl-a");
    bench.click("Download");
    bench.until("it asks where to save", |bench| {
        bench.window.platform().did_prompt_for_new_path()
    });
    bench
        .window
        .platform()
        .simulate_new_path_selection(|_| None);
    bench.window.run_until_parked_with_frame();

    assert_eq!(server.heard(PACK), 0);
}

#[gpui::test]
fn an_archive_refused_after_choosing_a_place_is_told_and_leaves_nothing(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let folder = folder_with(cx, &[]);
    let into = folder.path().join("refused.zip");

    server.with_packing(PackMode::NotFound);
    server.keep("gcodes/a.gcode", "G28");
    server.keep("gcodes/b.gcode", "G28 Z");

    let mut bench = Bench::with_the_files(cx, &server);

    bench.until("the folder is read", |bench| {
        bench.shows("file a.gcode") && bench.shows("file b.gcode")
    });
    bench.enter_the_files();
    bench.press("ctrl-a");
    bench.click("Download");
    bench.until("it asks where to save", |bench| {
        bench.window.platform().did_prompt_for_new_path()
    });
    bench
        .window
        .platform()
        .simulate_new_path_selection(|_| Some(into.clone()));

    let shell = bench.shell.clone();

    bench.until("the refusal is told", |bench| {
        bench.window.read(|cx| {
            shell.read(cx).overlays.read(cx).told()
                == [(
                    "This tillerd cannot pack files yet. Update it first.".to_owned(),
                    1,
                )]
        })
    });

    assert!(fs::read_dir(folder.path()).unwrap().next().is_none());
}
