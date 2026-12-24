use gpui::{ClipboardItem, Entity, TestAppContext, px, size};
use serde_json::{Value, json};
use tiller_client::Page;

use super::{
    Bench,
    pretend_host::{device, running, stats},
    server::Server,
};
use crate::ui::pages::{CardsDrawn, Machine};

const SWITCH: &str = "machine.device_power.post_device";
const RESTART_SERVICE: &str = "machine.services.restart";
const REBOOT: &str = "machine.reboot";
const REFUSED_ONCE: &str = "said once in This computer";

impl Bench {
    fn at_the_machine(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench.click(Page::Machine.slug());
        bench.window.simulate_resize(size(px(1280.0), px(2600.0)));
        bench.until("every card is there", |bench| {
            [
                "card Load",
                "card This computer",
                "card Versions",
                "card Power devices",
                "card Services",
                "card Endstops",
                "card Logs",
                "card Devices",
            ]
            .into_iter()
            .all(|card| bench.shows(card))
        });
        bench
    }

    fn machine(&self) -> Entity<Machine> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).machine().unwrap().clone()
        })
    }

    pub(super) fn cards_drawn(&self) -> CardsDrawn {
        let machine = self.machine();

        self.window.read(|cx| machine.read(cx).draws(cx))
    }

    fn another_second_of_load(&mut self, server: &Server, processor: f64) {
        let drawn = self.cards_drawn().load;

        server.tell("notify_proc_stat_update", &json!([stats(processor)]));
        self.until("the curves move", |bench| bench.cards_drawn().load > drawn);
    }
}

fn tell_the_service(server: &Server, name: &str, state: &Value) {
    server.tell("notify_service_state_changed", &json!([{name: state}]));
}

#[gpui::test]
fn the_page_shows_what_the_computer_is_and_a_mark_leads_to_its_warnings(cx: &mut TestAppContext) {
    let server = Server::on_a_computer("standby");
    let mut bench = Bench::live(cx, &server);

    bench.until("the warning is marked", |bench| bench.shows("warning mark"));
    drop(bench);

    let mut bench = Bench::at_the_machine(cx, &server);

    for told in [
        "note The server warns",
        "Model: A board",
        "curve Processor",
        "curve Memory",
        "klipper: Running",
        "crowsnest: Failed",
        "psu: On",
        "plug: Does not answer",
        "Download klippy.log",
        "Look for boards on can0",
    ] {
        assert!(bench.shows(told), "{told}");
    }
}

#[gpui::test]
fn a_service_changes_before_the_eyes_and_the_same_word_twice_draws_nothing(
    cx: &mut TestAppContext,
) {
    let server = Server::on_a_computer("standby");
    let mut bench = Bench::at_the_machine(cx, &server);

    assert!(bench.shows("Start crowsnest"));

    tell_the_service(&server, "crowsnest", &running());
    bench.until("it runs", |bench| bench.shows("crowsnest: Running"));

    assert!(bench.shows("Stop crowsnest"));
    assert!(!bench.shows("Start crowsnest"));

    let drawn = bench.cards_drawn();

    tell_the_service(&server, "crowsnest", &running());
    bench.warm_the_nozzle(&server, 60.0);

    assert_eq!(bench.cards_drawn(), drawn);
}

#[gpui::test]
fn a_second_of_load_draws_the_curves_and_nothing_beside_them(cx: &mut TestAppContext) {
    let server = Server::on_a_computer("standby");
    let mut bench = Bench::at_the_machine(cx, &server);

    bench.another_second_of_load(&server, 30.0);

    let before = bench.cards_drawn();

    bench.another_second_of_load(&server, 60.0);

    let after = bench.cards_drawn();

    assert_eq!(
        CardsDrawn {
            load: before.load,
            page: before.page,
            ..after.clone()
        },
        before
    );
}

#[gpui::test]
fn klipper_is_not_restarted_during_a_print_and_the_reason_stands_there(cx: &mut TestAppContext) {
    let server = Server::on_a_computer("printing");
    let mut bench = Bench::at_the_machine(cx, &server);

    assert!(bench.shows(REFUSED_ONCE));

    for refused in [
        "Restart Klipper",
        "Restart klipper",
        "Restart the computer",
        "Switch the computer off",
        "Ask the endstops",
        "Begin a new log",
        "psu",
    ] {
        bench.click(refused);

        assert_eq!(bench.question(), None, "{refused}");
    }

    bench.click("Start crowsnest");
    bench.until("another service may be started", |_| {
        server.heard("machine.services.start") == 1
    });

    assert_eq!(server.heard(RESTART_SERVICE), 0);
    assert_eq!(server.heard("printer.restart"), 0);
    assert_eq!(server.heard("printer.query_endstops.status"), 0);
}

#[gpui::test]
fn a_relay_is_switched_and_shown_as_somebody_else_leaves_it(cx: &mut TestAppContext) {
    let server = Server::on_a_computer("standby");
    let mut bench = Bench::at_the_machine(cx, &server);

    assert!(bench.shows("lamp: Off"));

    bench.click("lamp");
    bench.until("it is on", |bench| bench.shows("lamp: On"));

    assert_eq!(bench.question(), None);
    assert_eq!(server.heard(SWITCH), 1);

    server.tell(
        "notify_power_changed",
        &json!([device("lamp", "off", false)]),
    );
    bench.until("somebody switched it off", |bench| bench.shows("lamp: Off"));

    server.tell(
        "notify_power_changed",
        &json!([device("lamp", "on", false)]),
    );
    bench.until("and on again", |bench| bench.shows("lamp: On"));
    bench.click("lamp");

    assert_eq!(bench.question().as_deref(), Some("Switch lamp off?"));
    assert_eq!(server.heard(SWITCH), 1);

    bench.click("Switch off");
    bench.until("it is off", |bench| bench.shows("lamp: Off"));

    assert_eq!(server.heard(SWITCH), 2);
}

#[gpui::test]
fn a_device_that_does_not_answer_can_still_be_told_both_ways(cx: &mut TestAppContext) {
    let server = Server::on_a_computer("standby");
    let mut bench = Bench::at_the_machine(cx, &server);

    bench.click("Switch plug on");
    bench.until("it is sent", |_| server.heard(SWITCH) == 1);

    assert_eq!(bench.question(), None);
}

#[gpui::test]
fn the_endstops_are_asked_on_a_press_and_not_before(cx: &mut TestAppContext) {
    let server = Server::on_a_computer("standby");
    let mut bench = Bench::at_the_machine(cx, &server);

    assert!(!bench.shows("x: Triggered"));

    bench.click("Ask the endstops");
    bench.until("they have answered", |bench| bench.shows("x: Triggered"));

    assert!(bench.shows("y: Open"));
    assert_eq!(server.heard("printer.query_endstops.status"), 1);
}

#[gpui::test]
fn a_path_is_copied_as_a_configuration_wants_it(cx: &mut TestAppContext) {
    let server = Server::on_a_computer("standby");
    let mut bench = Bench::at_the_machine(cx, &server);

    bench.click("Copy /dev/serial/by-id/usb-Klipper-if00");

    let copied = bench
        .window
        .update(|_, cx| cx.read_from_clipboard())
        .as_ref()
        .and_then(ClipboardItem::text);

    assert_eq!(
        copied.as_deref(),
        Some("/dev/serial/by-id/usb-Klipper-if00")
    );
}

#[gpui::test]
fn a_computer_that_restarts_is_waited_for_in_words_and_followed_again(cx: &mut TestAppContext) {
    let mut server = Server::on_a_computer("standby");

    let mut bench = Bench::at_the_machine(cx, &server);

    bench.click("Restart the computer");

    assert_eq!(server.heard(REBOOT), 0);

    bench.click("Restart");
    bench.until("it is sent", |_| server.heard(REBOOT) == 1);
    bench.until("the farewell is told", |bench| bench.shows("banner"));

    server.go_away();
    bench.until("the way back is offered", |bench| bench.shows("Try now"));
    server.come_back();

    let _not_if_the_app_was_quicker = bench.click_if_still_shown("Try now");

    bench.until("the printer is followed again", |bench| {
        !bench.shows("banner")
    });
}

#[gpui::test]
fn what_the_server_refuses_is_told_in_its_words(cx: &mut TestAppContext) {
    let server = Server::on_a_computer("standby");

    server.refuse(RESTART_SERVICE, "Not allowed by polkit");

    let mut bench = Bench::at_the_machine(cx, &server);

    tell_the_service(&server, "crowsnest", &running());
    bench.until("it runs", |bench| bench.shows("Restart crowsnest"));
    bench.click("Restart crowsnest");
    bench.click("Restart");
    bench.until("the refusal is told", |bench| bench.shows("toast"));
}
