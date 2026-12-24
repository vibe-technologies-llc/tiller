use gpui::{TestAppContext, px, size};
use serde_json::json;
use tiller_client::{MachineNote, Page, ShownRun};

use super::{Bench, pretend_updates::PretendUpdates, server::Server};

const FORWARD: &str = "machine.update.klipper";
const BACK: &str = "machine.update.rollback";
const RECOVERY: &str = "machine.update.recover";
const LOSSES: &str = "tiller.updates.recovery";
const STATUS: &str = "machine.update.status";

impl Bench {
    fn at_the_updates(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench.click(Page::Machine.slug());
        bench.window.simulate_resize(size(px(1280.0), px(3200.0)));
        bench.until("the updates are read", |bench| {
            bench.shows("Update klipper")
        });
        bench
    }

    fn steps_told(&mut self) -> usize {
        let connection = self.connection().unwrap();

        self.window.read(|cx| {
            connection
                .read(cx)
                .read(|session| ShownRun::of(session).map_or(0, |run| run.lines.len()))
        })
    }
}

fn step(server: &Server, message: &str, is_the_last: bool) {
    server.tell(
        "notify_update_response",
        &json!([{
            "application": "klipper", "proc_id": 1, "message": message, "complete": is_the_last
        }]),
    );
}

#[gpui::test]
fn klipper_goes_forward_and_back_after_a_yes(cx: &mut TestAppContext) {
    let server = Server::that_updates("standby");
    let mut bench = Bench::at_the_updates(cx, &server);

    assert!(bench.shows("klipper: 2 new commits"));

    bench.click("Update klipper");

    assert_eq!(bench.question().as_deref(), Some("Update klipper?"));
    assert_eq!(server.heard(FORWARD), 0);

    bench.click("Update");
    bench.until("it went forward", |bench| {
        bench.shows("klipper: Up to date")
    });

    assert_eq!(server.heard(FORWARD), 1);

    bench.click("Details of klipper");
    bench.until("the way back is offered", |bench| {
        bench.shows("Take klipper back")
    });
    bench.click("Take klipper back");
    bench.click("Go back");
    bench.until("it went back", |bench| {
        bench.shows("klipper: 2 new commits")
    });

    assert_eq!(server.heard(BACK), 1);
}

#[gpui::test]
fn a_step_that_failed_is_shown_also_of_an_update_begun_elsewhere(cx: &mut TestAppContext) {
    let server = Server::that_updates("standby");
    let mut bench = Bench::at_the_updates(cx, &server);

    step(&server, "Restarting klipper...", false);
    bench.until("it is followed", |bench| {
        bench.shows("Klipper is being updated")
    });

    server.klipper_starts_again();
    step(
        &server,
        "Error: klipper is as it was before, since it failed: pip gave up",
        true,
    );
    bench.until("its end is told", |bench| {
        bench.shows("The update of klipper failed, and all is as it was before")
    });

    assert!(bench.shows("toast"));
    assert_eq!(server.heard(FORWARD), 0);
}

#[gpui::test]
fn the_cards_below_make_room_for_every_step(cx: &mut TestAppContext) {
    let server = Server::that_updates("standby");
    let mut bench = Bench::at_the_updates(cx, &server);

    for told in 1..=4 {
        step(&server, &format!("Step {told}"), false);
        bench.until("the step is told", |bench| bench.steps_told() == told);

        let updates = bench.window.debug_bounds("card Updates").unwrap();
        let below = bench.window.debug_bounds("card Endstops").unwrap();

        assert!(updates.bottom() < below.top(), "{told}");
    }
}

#[gpui::test]
fn a_recovery_asks_what_is_lost_before_a_yes_counts(cx: &mut TestAppContext) {
    let server = Server::that_updates("standby");
    let mut bench = Bench::at_the_updates(cx, &server);

    bench.click("Details of klipper");
    bench.until("the recovery is offered", |bench| {
        bench.shows("Recover klipper")
    });
    bench.click("Recover klipper");

    assert_eq!(bench.question().as_deref(), Some("Recover klipper?"));

    bench.until("the losses are read", |_| server.heard(LOSSES) == 1);
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(server.heard(RECOVERY), 0);

    bench.click("Recover");
    bench.until("it is sent", |_| server.heard(RECOVERY) == 1);
}

#[gpui::test]
fn a_print_refuses_with_its_reason_and_nothing_is_asked(cx: &mut TestAppContext) {
    let server = Server::that_updates("printing");
    let mut bench = Bench::at_the_updates(cx, &server);

    assert!(bench.shows("said once in Updates"));

    for refused in ["Update klipper", "Update everything", "Look for updates"] {
        bench.click(refused);

        assert_eq!(bench.question(), None, "{refused}");
    }

    assert_eq!(server.heard(FORWARD), 0);
}

#[gpui::test]
fn only_an_update_that_went_wrong_marks_the_page(cx: &mut TestAppContext) {
    let server = Server::that_updates("standby");
    let mut bench = Bench::at_the_updates(cx, &server);

    server.cut_the_update_short();
    server.tell(
        "notify_update_refreshed",
        &json!([PretendUpdates::with_two_commits_to_come().status()]),
    );
    bench.until("the warning is told", |bench| {
        bench.connection().is_some_and(|connection| {
            bench.window.read(|cx| {
                connection
                    .read(cx)
                    .read(|session| MachineNote::mark(session).as_deref() == Some("2 warnings"))
            })
        })
    });

    assert!(bench.shows("warning mark"));
}

#[gpui::test]
fn a_reading_that_changes_nothing_shown_draws_nothing(cx: &mut TestAppContext) {
    let server = Server::that_updates("standby");
    let mut bench = Bench::at_the_updates(cx, &server);

    bench.until_nothing_is_asked_any_more(&server);

    let drawn = bench.cards_drawn();
    let asked = server.heard("server.info");

    server.tell(
        "notify_update_refreshed",
        &json!([PretendUpdates::with_two_commits_to_come().status()]),
    );
    bench.until("it was heard", |_| server.heard("server.info") > asked);
    bench.warm_the_nozzle(&server, 60.0);

    assert_eq!(bench.cards_drawn(), drawn);
    assert_eq!(server.heard(STATUS), 1);
}
