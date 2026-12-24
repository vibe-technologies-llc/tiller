use std::{fs, rc::Rc};

use gpui::{Entity, TestAppContext, px, size};
use serde_json::json;
use tempfile::TempDir;

use super::{Bench, server::Server};
use crate::{films::Played, test_folder, ui::pages::Timelapse};

const POST: &str = "machine.timelapse.post_settings";
const STATUS: &str = "tiller.timelapse.status";
const DOWNLOAD: &str = "timelapse/timelapse_benchy.gcode_20261224_1031.mp4";
const FILM_OF_NINE_SECONDS: &str =
    "\0\0\0\u{24}moov\0\0\0\u{1c}mvhd\0\0\0\0\0\0\0\0\0\0\0\0\0\0\0\u{a}\0\0\0\u{5a}";
const TALL_ENOUGH_FOR_THE_WHOLE_PAGE: f32 = 2400.0;
const SWITCH: &str = "Record a time-lapse of every print";

impl Bench {
    fn with_the_timelapse(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench
            .window
            .simulate_resize(size(px(1280.0), px(TALL_ENOUGH_FOR_THE_WHOLE_PAGE)));
        bench.click("timelapse");
        bench.until("the page is read", |bench| bench.shows(SWITCH));
        bench
    }

    fn timelapse(&self) -> Entity<Timelapse> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).timelapse().unwrap().clone()
        })
    }

    fn draw_the_timelapse_once_it_is_measured(&mut self) {
        let timelapse = self.timelapse();

        self.settle();
        self.window
            .update(|_, cx| timelapse.update(cx, |_, cx| cx.notify()));
        self.settle();
    }

    fn draws_of_the_timelapse(&self) -> [usize; 3] {
        let timelapse = self.timelapse();

        self.settle();
        self.window.read(|cx| timelapse.read(cx).times_drawn(cx))
    }

    fn keep_films_in(&mut self, folder: &Rc<TempDir>) {
        let shell = self.shell.clone();
        let folder = folder.path().join("films");

        self.window.update(|_, cx| {
            let page = shell.read(cx).page.clone().unwrap();
            let sending = page.read(cx).files_desk().unwrap().sending().clone();

            sending.update(cx, |sending, _| sending.keep_films_in(folder));
        });
    }

    fn told_quietly(&self) -> Vec<String> {
        self.window
            .read(|cx| self.shell.read(cx).overlays.read(cx).told_quietly())
    }
}

#[gpui::test]
fn one_switch_turns_it_on_and_sends_only_itself(cx: &mut TestAppContext) {
    let server = Server::that_records("standby");
    let mut bench = Bench::with_the_timelapse(cx, &server);

    assert!(bench.shows("Off"));

    bench.click(SWITCH);
    bench.until("it is on", |_| {
        server.settings_of_the_timelapse()["enabled"] == json!(true)
    });

    assert_eq!(server.heard(POST), 1);
    assert!(!bench.shows("Off"));
}

#[gpui::test]
fn what_matters_is_in_sight_and_the_rest_folded_away(cx: &mut TestAppContext) {
    let server = Server::that_records("standby");
    let mut bench = Bench::with_the_timelapse(cx, &server);

    assert!(bench.shows("Take a picture By the clock"));
    assert!(bench.shows("Raise Speed"));
    assert!(!bench.shows("Raise Compression"));

    bench.click("The video");
    bench.click("Raise Compression");
    bench.until("the server has it", |_| {
        server.settings_of_the_timelapse()["constant_rate_factor"] == json!(24)
    });
    bench.click("Take a picture By the clock");
    bench.until("the clock is offered", |bench| {
        bench.shows("Raise One picture every")
    });
    bench.until("it is sent by itself", |_| server.heard(POST) == 2);
}

#[gpui::test]
fn a_setting_the_server_refuses_springs_back(cx: &mut TestAppContext) {
    let server = Server::that_records("standby");
    let mut bench = Bench::with_the_timelapse(cx, &server);

    server.refuse(POST, "no room left on the disk");
    bench.click(SWITCH);
    bench.until("it is refused", |bench| bench.shows("toast"));

    assert!(bench.shows("Off"));
}

#[gpui::test]
fn a_video_shows_its_length_and_is_opened_with_the_player_and_fetched_once(
    cx: &mut TestAppContext,
) {
    let server = Server::that_records("standby");
    let folder = test_folder::that_outlives_the_app(cx);

    server.keep(DOWNLOAD, FILM_OF_NINE_SECONDS);

    let mut bench = Bench::with_the_timelapse(cx, &server);

    bench.keep_films_in(&folder);
    bench.until("it is measured", |bench| {
        bench.shows("film benchy.gcode 9 s")
    });

    for _ in 0..2 {
        bench.click("Play benchy.gcode");
        bench.until("the player has it", |bench| {
            bench.window.read(gpui::App::has_global::<Played>)
        });

        let played = bench.window.update(|_, cx| cx.remove_global::<Played>().0);

        assert_eq!(fs::read_to_string(played).unwrap(), FILM_OF_NINE_SECONDS);
        assert!(!bench.shows("sending"));

        server.keep(DOWNLOAD, "something else");
    }
}

#[gpui::test]
fn the_videos_take_the_clock_of_another_app(cx: &mut TestAppContext) {
    let server = Server::that_records("standby");

    server.keep(DOWNLOAD, FILM_OF_NINE_SECONDS);

    let mut bench = Bench::with_the_timelapse(cx, &server);

    bench.until("it is measured", |bench| {
        bench.shows("film benchy.gcode 9 s")
    });
    bench.until_nothing_is_asked_any_more(&server);

    let timelapse = bench.timelapse();
    let before = bench
        .window
        .read(|cx| timelapse.read(cx).films_in_words(cx));

    bench.another_app_wants_twelve_hours(&server);

    let after = bench
        .window
        .read(|cx| timelapse.read(cx).films_in_words(cx));

    assert_eq!(before.len(), 1);
    assert_ne!(after, before);
}

#[gpui::test]
fn a_video_is_deleted_with_its_preview_only_after_a_yes(cx: &mut TestAppContext) {
    let server = Server::that_records("standby");

    server.keep(DOWNLOAD, FILM_OF_NINE_SECONDS);

    let mut bench = Bench::with_the_timelapse(cx, &server);

    bench.until("it is there", |bench| bench.shows("Delete benchy.gcode"));
    bench.click("Delete benchy.gcode");

    let question = bench.question().unwrap();

    assert!(question.contains("benchy.gcode"), "{question}");
    assert_eq!(server.heard("server.files.delete_file"), 0);

    bench.click("Delete");
    bench.until("it is sent", |_| {
        server.heard("server.files.delete_file") == 1
    });
}

#[gpui::test]
fn a_reading_that_changes_nothing_shown_draws_nothing_again(cx: &mut TestAppContext) {
    let server = Server::that_records("standby");
    let mut bench = Bench::with_the_timelapse(cx, &server);

    bench.until("everything is read", |bench| {
        bench.shows("card Videos") && bench.shows("Pictures: 80")
    });
    bench.until_nothing_is_asked_any_more(&server);
    bench.draw_the_timelapse_once_it_is_measured();

    let before = bench.draws_of_the_timelapse();
    let read = server.heard(STATUS);

    bench.warm_the_nozzle(&server, 210.0);
    server.finish_a_print(&json!({
        "job_id": "1", "filename": "benchy.gcode", "exists": true, "status": "completed",
        "start_time": 1.0, "end_time": 2.0, "print_duration": 1.0, "total_duration": 1.0,
        "filament_used": 1.0, "metadata": {}, "auxiliary_data": [], "user": null
    }));
    bench.until("the state is read again", |_| server.heard(STATUS) > read);

    assert_eq!(bench.draws_of_the_timelapse(), before);

    server.tell(
        "notify_timelapse_event",
        &json!([{"action": "render", "status": "running", "progress": 40}]),
    );
    bench.until("the video is made", |bench| bench.shows("made: 40 %"));

    let [head, settings, _moved_down_by_the_progress] = bench.draws_of_the_timelapse();

    assert!(head > before[0]);
    assert_eq!(settings, before[1]);
}

#[gpui::test]
fn a_video_that_is_ready_is_told_quietly_on_any_page(cx: &mut TestAppContext) {
    let server = Server::that_records("standby");
    let mut bench = Bench::live(cx, &server);

    server.tell(
        "notify_timelapse_event",
        &json!([{
            "action": "render", "status": "success", "framecount": "80",
            "filename": "timelapse_benchy.gcode_20261224_1031.mp4",
            "printfile": "benchy.gcode", "msg": "Rendering Video successful"
        }]),
    );
    bench.until("it is told", |bench| bench.shows("toast"));

    assert_eq!(
        bench.told_quietly(),
        ["The time-lapse of benchy.gcode is ready"]
    );
}
