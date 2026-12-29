use std::time::Duration;

use gpui::TestAppContext;
use serde_json::json;
use tiller_client::Action;

use super::{
    Bench, WELL_AFTER_A_RELEASE,
    assistant::{a_bench_for, on_the_printer},
    dashboard::HOME_X,
    server::Server,
};
use crate::{
    preferences::{Allowed, StopPress},
    ui::dialogs::ask_for_a_name,
};

const HOMES_X: &str = "G28 X";
const CUBE: &str = "G28\nG1 X10 F3000\n";
const LONG_ENOUGH_TO_READ: Duration = Duration::from_secs(2);
const NOTHING_THAT_ACTS: [&str; 7] = [
    "server.",
    "tiller.",
    "machine.",
    "access.",
    "printer.objects.",
    "printer.info",
    "printer.gcode.help",
];

impl Bench {
    fn keeps_down_held(&mut self, key: &'static str) {
        for is_held in [false, false, true, false, true, false] {
            self.key_down(key, is_held);
            self.settle();
        }
    }

    fn press_and_keep_down(&mut self, key: &'static str) {
        self.key_down(key, false);
        self.settle();
        self.key_up(key);
        self.settle();
        self.keeps_down_held(key);
        self.key_up(key);
        self.settle();
    }

    fn until_x_homed(&mut self, server: &Server) {
        self.until("the printer is told to home X", |_| {
            server.heard(HOMES_X) == 1
        });
    }

    fn assert_nothing_acted(server: &Server, before: usize) {
        let asked = server.everything_heard().split_off(before);

        assert!(
            asked.iter().all(|said| NOTHING_THAT_ACTS
                .iter()
                .any(|start| said.starts_with(start))),
            "{asked:?}"
        );
    }
}

#[gpui::test]
fn a_question_closed_by_enter_on_no_or_yes_kept_down_presses_nothing_under_it(
    cx: &mut TestAppContext,
) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::whole_page(cx, &server);

    bench.tabs_to(HOME_X);
    bench.until_nothing_is_asked_any_more(&server);

    let before = server.everything_heard().len();

    bench.ask(&Action::RestartKlipper);

    assert!(bench.question().is_some());

    bench.press_and_keep_down("enter");
    bench.until_nothing_is_asked_any_more(&server);

    assert!(bench.question().is_none());
    assert_eq!(server.heard(HOMES_X), 0);
    assert_eq!(server.heard("printer.restart"), 0);

    Bench::assert_nothing_acted(&server, before);

    bench.waits(WELL_AFTER_A_RELEASE);
    bench.ask(&Action::RestartKlipper);

    assert!(bench.question().is_some());

    bench.press("tab");
    bench.press_and_keep_down("enter");
    bench.until("the restart is heard", |_| {
        server.heard("printer.restart") == 1
    });
    bench.until_nothing_is_asked_any_more(&server);

    assert!(bench.question().is_none());
    assert_eq!(server.heard("printer.restart"), 1);
    assert_eq!(server.heard(HOMES_X), 0);

    bench.waits(WELL_AFTER_A_RELEASE);
    bench.press("enter");
    bench.until_x_homed(&server);
}

#[gpui::test]
fn a_question_closed_by_escape_kept_down_leaves_what_is_under_it_alone(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    server.keep("gcodes/cube.gcode", CUBE);

    let mut bench = Bench::with_the_cube(cx, &server, CUBE);

    bench.press("ctrl-f");

    assert!(bench.shows("Next"));

    bench.until_nothing_is_asked_any_more(&server);

    let before = server.everything_heard().len();

    bench.ask(&Action::RestartKlipper);

    assert!(bench.question().is_some());

    bench.key_down("escape", false);
    bench.settle();

    assert!(bench.question().is_none());

    bench.keeps_down_held("escape");
    bench.key_up("escape");
    bench.until_nothing_is_asked_any_more(&server);

    assert!(bench.shows("Next"));

    Bench::assert_nothing_acted(&server, before);

    bench.waits(WELL_AFTER_A_RELEASE);
    bench.press("escape");

    assert!(!bench.shows("Next"));
}

#[gpui::test]
fn enter_kept_down_on_a_button_that_opens_a_question_leaves_it_open_and_unanswered(
    cx: &mut TestAppContext,
) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::whole_page(cx, &server);

    bench.tabs_to("Cancel print");
    bench.until_nothing_is_asked_any_more(&server);

    let before = server.everything_heard().len();

    bench.press_and_keep_down("enter");
    bench.until_nothing_is_asked_any_more(&server);

    assert!(bench.question().is_some());
    assert_eq!(server.heard("printer.print.cancel"), 0);

    Bench::assert_nothing_acted(&server, before);

    bench.waits(WELL_AFTER_A_RELEASE);
    bench.press("enter");

    assert!(bench.question().is_none());
    assert_eq!(server.heard("printer.print.cancel"), 0);
}

#[gpui::test]
fn a_form_dialog_saved_by_enter_kept_down_presses_nothing_under_it(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::whole_page(cx, &server);

    bench.tabs_to(HOME_X);
    bench.until_nothing_is_asked_any_more(&server);

    let before = server.everything_heard().len();
    let shell = bench.shell.clone();

    bench.window.update(|window, cx| {
        let desk = shell.read(cx).desk.clone();
        let overlays = shell.read(cx).overlays.clone();
        let printer = desk.read(cx).shown().unwrap().clone();

        ask_for_a_name(&desk, &overlays, &printer, window, cx);
    });
    bench.settle();

    assert_eq!(bench.question().as_deref(), Some("Rename Printer 0"));

    bench.window.simulate_input("2");
    bench.settle();
    bench.key_down("enter", false);
    bench.settle();

    assert!(bench.question().is_none());

    bench.keeps_down_held("enter");
    bench.key_up("enter");
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(server.heard(HOMES_X), 0);

    Bench::assert_nothing_acted(&server, before);

    bench.waits(WELL_AFTER_A_RELEASE);
    bench.press("enter");
    bench.until_x_homed(&server);
}

#[gpui::test]
fn a_menu_chosen_by_enter_or_closed_by_escape_kept_down_does_nothing_more(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::whole_page(cx, &server);

    bench.tabs_to("Printers");
    bench.until_nothing_is_asked_any_more(&server);

    let before = server.everything_heard().len();

    bench.press("enter");
    bench.waits(WELL_AFTER_A_RELEASE);

    assert!(bench.shows("Add a printer"));

    bench.key_down("enter", false);
    bench.settle();

    assert!(!bench.shows("Add a printer"));

    bench.keeps_down_held("enter");
    bench.key_up("enter");
    bench.until_nothing_is_asked_any_more(&server);

    assert!(!bench.shows("Add a printer"));

    Bench::assert_nothing_acted(&server, before);

    bench.waits(WELL_AFTER_A_RELEASE);
    bench.ask(&Action::RestartKlipper);

    assert!(bench.question().is_some());

    bench.tabs_to("Printers");
    bench.press("enter");
    bench.waits(WELL_AFTER_A_RELEASE);

    assert!(bench.shows("Add a printer"));

    bench.key_down("escape", false);
    bench.settle();

    assert!(!bench.shows("Add a printer"));

    bench.keeps_down_held("escape");
    bench.key_up("escape");
    bench.until_nothing_is_asked_any_more(&server);

    assert!(bench.question().is_some());

    Bench::assert_nothing_acted(&server, before);

    bench.waits(WELL_AFTER_A_RELEASE);
    bench.press("escape");

    assert!(bench.question().is_none());
}

#[gpui::test]
fn a_question_above_another_dialog_closed_by_enter_kept_down_leaves_the_dialog_under_it_unpressed(
    cx: &mut TestAppContext,
) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::whole_page(cx, &server);

    let desk = bench
        .shell
        .read_with(&bench.window, |shell, _| shell.desk.clone());

    desk.update(&mut bench.window, |desk, cx| {
        desk.change_the_stop_press(StopPress::AskFirst, cx);
    });
    bench.until_nothing_is_asked_any_more(&server);

    let before = server.everything_heard().len();

    bench.ask(&Action::RestartKlipper);

    let underlying = bench.question();

    assert!(underlying.is_some());

    bench.tabs_to("emergency-stop");
    bench.press("enter");

    assert_eq!(bench.question().as_deref(), Some("Stop the printer?"));

    bench.waits(WELL_AFTER_A_RELEASE);
    bench.press_and_keep_down("enter");
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(bench.question(), underlying);
    assert_eq!(server.heard("printer.emergency_stop"), 0);
    assert_eq!(server.heard("printer.restart"), 0);

    Bench::assert_nothing_acted(&server, before);
}

#[gpui::test]
fn an_assistants_question_answered_by_enter_kept_down_sends_nothing_more(cx: &mut TestAppContext) {
    let (server, mut bench, mut client) = a_bench_for(cx, "standby", Allowed::Asking);

    bench.until_nothing_is_asked_any_more(&server);

    let before = server.everything_heard().len();

    client.ask("home", &on_the_printer(&json!({})));
    bench.until_asked();
    bench.tabs_to("No");
    bench.press_and_keep_down("enter");
    bench.until_nothing_is_asked_any_more(&server);

    assert!(!bench.shows("assistant-asks"));
    assert_eq!(server.heard("G28"), 0);

    Bench::assert_nothing_acted(&server, before);

    bench.waits(WELL_AFTER_A_RELEASE);
    client.ask("home", &on_the_printer(&json!({})));
    bench.until_asked();
    bench.waits(LONG_ENOUGH_TO_READ);
    bench.tabs_to("Allow");
    bench.press_and_keep_down("enter");
    bench.until("the printer is told to home once", |_| {
        server.heard("G28") == 1
    });
    bench.until_nothing_is_asked_any_more(&server);

    assert!(!bench.shows("assistant-asks"));
    assert_eq!(server.heard("G28"), 1);
}

#[gpui::test]
fn shift_escape_sends_the_stop_once_while_a_spent_key_is_still_down(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::whole_page(cx, &server);

    bench.tabs_to("Cancel print");
    bench.ask(&Action::Cancel);

    assert!(bench.question().is_some());

    bench.key_down("enter", false);
    bench.settle();
    bench.key_up("enter");
    bench.settle();
    bench.keeps_down_held("enter");

    assert!(bench.question().is_none());

    bench.press("shift-escape");
    bench.hears_no_more_stops_than(&server, 1);
    bench.key_up("enter");
    bench.settle();

    assert_eq!(server.heard("printer.print.cancel"), 0);
}
