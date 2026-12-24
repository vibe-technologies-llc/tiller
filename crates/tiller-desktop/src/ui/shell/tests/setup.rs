use gpui::{Entity, TestAppContext, px, size};
use serde_json::json;
use tiller_client::{Page, SetupWork};

use super::{Bench, server::Server};
use crate::ui::pages::Setup;

const LOOK: &str = "tiller.macros.look";
const SET_UP: &str = "tiller.macros.set_up";
const RESTART: &str = "printer.restart";

const PUT_IN_PLACE: &str = "Write tiller-purge.cfg and include it in printer.cfg.";
const TIMELAPSE: &str = "Write tiller-timelapse.cfg and include it in printer.cfg. Needed only to \
                         park the nozzle for each picture of a time-lapse.";
const PAUSING: &str = "Add [pause_resume] to printer.cfg.";
const LACKING: &str = "Klipper's configuration lacks something";
const CHANGED: &str = "Klipper's configuration is changed";
const UNCALLED: &str = "The macros are there, but no print calls them yet";
const FIRST_NEW_LINE: &str = "Added, line 7: [include tiller-purge.cfg]";

impl Bench {
    fn setting_up(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench.until("the hint is told", |bench| bench.shows("Look at it"));
        bench.click("Look at it");
        bench.window.simulate_resize(size(px(1280.0), px(2600.0)));
        bench.until("the setup is shown", |bench| bench.shows(LACKING));
        bench
    }

    fn setup(&self) -> Entity<Setup> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).setup().unwrap().clone()
        })
    }

    fn times_the_setup_was_drawn(&self) -> usize {
        let setup = self.setup();

        self.window.read(|cx| setup.read(cx).times_drawn)
    }

    fn shown_page(&self) -> Page {
        self.window
            .read(|cx| self.shell.read(cx).desk.read(cx).page())
    }
}

#[gpui::test]
fn a_bare_configuration_is_set_up_with_two_presses_and_a_restart(cx: &mut TestAppContext) {
    let server = Server::that_lacks_the_macros();
    let mut bench = Bench::setting_up(cx, &server);

    assert_eq!(bench.shown_page(), Page::Machine);
    assert!(bench.shows(FIRST_NEW_LINE));

    bench.click(SetupWork::LABEL);
    bench.until("it is done", |bench| bench.shows(CHANGED));

    assert_eq!(bench.question(), None);
    assert_eq!(server.heard(SET_UP), 1);
    assert!(!bench.shows(FIRST_NEW_LINE));

    bench.click("Restart Klipper");

    assert_eq!(server.heard(RESTART), 0);

    bench.click("Restart");
    bench.until("klipper is told", |_| server.heard(RESTART) == 1);
    server.klipper_starts_again();
    bench.until("klipper has it", |bench| bench.shows(UNCALLED));

    assert!(!bench.shows("Restart Klipper"));
}

#[gpui::test]
fn a_tick_shows_what_it_changes_before_anything_can_be_pressed(cx: &mut TestAppContext) {
    let server = Server::that_lacks_the_macros();
    let mut bench = Bench::setting_up(cx, &server);

    for step in [
        PUT_IN_PLACE,
        "Add [virtual_sdcard] to printer.cfg.",
        PAUSING,
        "Add [display_status] to printer.cfg.",
        "Add [exclude_object] to printer.cfg.",
    ] {
        bench.click(step);
    }

    bench.until("nothing changes any more", |bench| {
        !bench.shows(FIRST_NEW_LINE)
    });
    bench.click(SetupWork::LABEL);

    assert_eq!(server.heard(SET_UP), 0);

    bench.click(TIMELAPSE);
    bench.until("the lines are back", |bench| bench.shows(FIRST_NEW_LINE));
    bench.click(SetupWork::LABEL);
    bench.until("it is sent", |_| server.heard(SET_UP) == 1);
}

#[gpui::test]
fn an_edited_copy_is_replaced_only_after_a_yes(cx: &mut TestAppContext) {
    let server = Server::that_lacks_the_macros();

    server.change_the_setup(|setup| {
        setup.asks_before_the_first_step();
        setup.refuses_the_second_step("printer.cfg cannot be written");
    });

    let mut bench = Bench::setting_up(cx, &server);

    bench.click(SetupWork::LABEL);

    assert_eq!(
        bench.question().as_deref(),
        Some("Replace tiller-purge.cfg?")
    );
    assert_eq!(server.heard(SET_UP), 0);

    bench.click("Replace");
    bench.until("it is sent", |_| server.heard(SET_UP) == 1);
}

#[gpui::test]
fn neither_a_temperature_nor_a_file_that_changes_nothing_draws_the_setup_again(
    cx: &mut TestAppContext,
) {
    let server = Server::that_lacks_the_macros();
    let mut bench = Bench::setting_up(cx, &server);

    let (drawn, looks) = (bench.times_the_setup_was_drawn(), server.heard(LOOK));

    server.say_that_the_configuration_changed();
    bench.until("the setup is read again", |_| server.heard(LOOK) > looks);
    bench.warm_the_nozzle(&server, 210.0);

    assert_eq!(bench.times_the_setup_was_drawn(), drawn);
}

#[gpui::test]
fn the_hint_is_put_aside_at_the_printer_and_the_way_there_stays(cx: &mut TestAppContext) {
    let server = Server::that_lacks_the_macros();
    let mut bench = Bench::live(cx, &server);

    bench.until("the hint is told", |bench| bench.shows("Do not show again"));
    bench.click("Do not show again");
    bench.until("the hint is gone", |bench| !bench.shows("Look at it"));

    assert_eq!(server.kept_in("tiller_setup"), json!({"put_aside": true}));

    bench.click("machine");
    bench.until("the way there is offered", |bench| bench.shows("Open"));
    bench.click("Open");
    bench.until("the setup is shown", |bench| bench.shows(LACKING));
    bench.click("← Machine");

    assert!(bench.shows("Open"));
}

#[gpui::test]
fn the_lines_for_the_start_of_a_print_are_copied_as_they_should_read(cx: &mut TestAppContext) {
    let server = Server::that_lacks_the_macros();
    let mut bench = Bench::setting_up(cx, &server);

    bench.click("Copy the lines");

    let copied = bench
        .window
        .update(|_, cx| cx.read_from_clipboard().unwrap().text().unwrap());

    assert!(copied.starts_with("[gcode_macro PRINT_START]\ngcode:\n"));
    assert!(copied.ends_with("  TILLER_PURGE\n"));
}

#[gpui::test]
fn a_stock_moonraker_offers_no_way_there(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::live(cx, &server);

    bench.click("machine");

    assert!(!bench.shows("Open"));
    assert_eq!(server.heard(LOOK), 0);
}
