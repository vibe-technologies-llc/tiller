use gpui::{Entity, TestAppContext};
use serde_json::{Value, json};

use super::{
    Bench,
    server::{NOBODY, Server},
};
use crate::{
    clock::since_the_epoch,
    ui::pages::{History, PrintList},
};

const HOUR: f64 = 3600.0;
const THOUSANDS: usize = 3000;
const MOST_ROWS_IN_SIGHT: usize = 30;
const START: &str = "printer.print.start";
const DELETE: &str = "server.history.delete_job";
const LIST: &str = "server.history.list";

impl Bench {
    fn with_the_history(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench.click("history");
        bench
    }

    fn history(&self) -> Entity<History> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).history().unwrap().clone()
        })
    }

    fn list(&self) -> Entity<PrintList> {
        let history = self.history();

        self.window
            .read(|cx| history.read(cx).prints().read(cx).list.clone())
    }

    fn enter_the_list(&mut self) {
        self.click("search");
        self.press("tab tab tab tab");
    }

    fn rows_drawn(&self) -> usize {
        let list = self.list();

        self.window.read(|cx| list.read(cx).rows_drawn)
    }

    fn times_drawn(&self) -> usize {
        let list = self.list();

        self.settle();
        self.window.read(|cx| list.read(cx).times_drawn)
    }
}

fn print(id: usize, hours_ago: f64) -> Value {
    let began = since_the_epoch().as_secs_f64() - hours_ago * HOUR;

    json!({
        "job_id": format!("{id:06}"),
        "user": null,
        "filename": format!("part_{id}.gcode"),
        "exists": true,
        "status": "completed",
        "start_time": began,
        "end_time": began + 0.5 * HOUR,
        "print_duration": 0.4 * HOUR,
        "total_duration": 0.5 * HOUR,
        "filament_used": 1500.0,
        "metadata": {"filament_type": "PLA", "filament_weight_total": 4.5, "filament_total": 1500.0},
        "auxiliary_data": []
    })
}

fn thousands() -> Vec<Value> {
    (0..THOUSANDS)
        .zip(1_u32..)
        .map(|(index, hours_ago)| print(THOUSANDS - index, f64::from(hours_ago)))
        .collect()
}

#[gpui::test]
fn of_thousands_of_prints_only_those_in_sight_are_drawn(cx: &mut TestAppContext) {
    let server = Server::that_printed(thousands());
    let mut bench = Bench::with_the_history(cx, &server);

    bench.until("the newest is shown", |bench| bench.shows("print 003000"));

    assert!(!bench.shows("print 002900"));
    assert!(bench.rows_drawn() < MOST_ROWS_IN_SIGHT);

    bench.click("search");
    bench.window.simulate_input("part_12.gcode");
    bench.until("the whole history is searched", |bench| {
        bench.shows("print 000012")
    });

    assert!(server.heard(LIST) >= THOUSANDS / 100);
    assert_eq!(bench.rows_drawn(), 1);

    bench.click("Show all");
    bench.until("everything is back", |bench| bench.shows("print 003000"));
    bench.enter_the_list();
    bench.press("end");
    bench.until("the oldest is scrolled into sight", |bench| {
        bench.shows("print 000001")
    });

    assert!(!bench.shows("print 003000"));
    assert!(bench.rows_drawn() < MOST_ROWS_IN_SIGHT);
}

#[gpui::test]
fn a_print_that_finishes_meanwhile_appears_by_itself(cx: &mut TestAppContext) {
    let server = Server::that_printed(vec![print(1, 5.0)]);
    let mut bench = Bench::with_the_history(cx, &server);

    bench.until("the first is shown", |bench| bench.shows("print 000001"));

    assert!(!bench.shows("print 000002"));

    server.finish_a_print(&print(2, 1.0));
    bench.until("the second is shown", |bench| bench.shows("print 000002"));

    assert!(bench.shows("print 000001"));
}

#[gpui::test]
fn a_print_is_printed_again_only_after_a_question_that_names_it(cx: &mut TestAppContext) {
    let server = Server::that_printed(vec![print(2, 1.0), print(1, 5.0)]);
    let mut bench = Bench::with_the_history(cx, &server);

    bench.until("the prints are shown", |bench| bench.shows("print 000001"));
    bench.click("print 000001");

    assert!(bench.shows("past-print-name"));
    assert!(!bench.shows("print 000002"));

    bench.click("Print again");

    let question = bench.question().unwrap();

    assert!(question.contains("part_1.gcode"), "{question}");
    assert_eq!(server.heard(START), 0);

    bench.press("escape");

    assert_eq!(server.heard(START), 0);

    bench.click("Print again");
    bench.click("Print");
    bench.until("the print is started", |_| server.heard(START) == 1);
}

#[gpui::test]
fn a_deleted_print_leaves_the_list_after_a_question(cx: &mut TestAppContext) {
    let server = Server::that_printed(vec![print(2, 1.0), print(1, 5.0)]);
    let mut bench = Bench::with_the_history(cx, &server);

    bench.until("the prints are shown", |bench| bench.shows("print 000001"));
    bench.enter_the_list();
    bench.press("down down enter");

    assert!(bench.shows("past-print-name"));

    bench.click("Delete entry");

    assert!(bench.question().unwrap().contains("part_1.gcode"));
    assert_eq!(server.heard(DELETE), 0);

    bench.press("tab");
    bench.press("enter");
    bench.until("the deletion is heard", |_| server.heard(DELETE) == 1);
    bench.until("the page says so", |bench| !bench.shows("past-print-name"));
    bench.click("← All prints");

    assert!(bench.shows("print 000002"));
    assert!(!bench.shows("print 000001"));
}

#[gpui::test]
fn the_history_takes_the_clock_of_another_app(cx: &mut TestAppContext) {
    let server = Server::that_printed(vec![print(1, 5.0)]);
    let mut bench = Bench::with_the_history(cx, &server);

    bench.until("the print is shown", |bench| bench.shows("print 000001"));
    bench.until_nothing_is_asked_any_more(&server);

    let before = bench.times_drawn();

    bench.another_app_wants_twelve_hours(&server);

    bench.until("the history is drawn again", |bench| {
        bench.times_drawn() > before
    });
}

#[gpui::test]
fn a_temperature_does_not_draw_the_history_again(cx: &mut TestAppContext) {
    let server = Server::that_printed(vec![print(1, 5.0)]);
    let mut bench = Bench::with_the_history(cx, &server);

    bench.until("the print is shown", |bench| bench.shows("print 000001"));

    bench.warm_the_nozzle(&server, 30.0);

    let before = bench.times_drawn();

    bench.warm_the_nozzle(&server, 31.5);

    assert_eq!(bench.times_drawn(), before);
}

#[gpui::test]
fn the_statistics_are_drawn_and_read_with_the_arrow_keys(cx: &mut TestAppContext) {
    let server = Server::that_printed(vec![print(2, 1.0), print(1, 30.0)]);
    let mut bench = Bench::with_the_history(cx, &server);

    bench.until("the prints are shown", |bench| bench.shows("print 000001"));
    bench.click("Statistics");

    assert!(bench.shows("chart Filament"));
    assert!(bench.shows("chart Hours printed"));
    assert!(!bench.shows("bar-readout"));

    bench.press("tab tab right");

    assert!(bench.shows("bar-readout"));

    bench.press("escape");

    assert!(!bench.shows("bar-readout"));
}

#[gpui::test]
fn a_price_typed_beside_the_materials_gives_the_cost_of_a_print_and_of_a_span(
    cx: &mut TestAppContext,
) {
    let server = Server::that_printed(vec![print(2, 1.0), print(1, 5.0)]);
    let mut bench = Bench::with_the_history(cx, &server);

    bench.until("the prints are shown", |bench| bench.shows("print 000001"));
    bench.click("Statistics");

    assert!(!bench.shows("Cost"));

    bench.until("the prices were read and open", |bench| {
        bench.click("Prices");
        bench.question().is_some()
    });

    assert!(bench.question().unwrap().contains("filament"));

    bench.window.simulate_input("€");
    bench.press("tab tab");
    bench.window.simulate_input("20,5");
    bench.press("enter");
    bench.until("the dialog closes", |bench| bench.question().is_none());
    bench.until("the span has a cost", |bench| bench.shows("Cost"));

    assert_eq!(
        server.kept_in("tiller_prices")["filament"],
        json!({"PLA": {"per_kilogram": 20.5}})
    );

    bench.click("dashboard");
    bench.click("history");
    bench.click("print 000001");

    assert!(bench.shows("Cost, at today's price: 0.09 €"));
}

#[gpui::test]
fn prints_are_imported_from_a_moonraker_and_what_came_is_told(cx: &mut TestAppContext) {
    let server = Server::that_records("standby");
    let mut bench = Bench::with_the_history(cx, &server);

    bench.click("Import prints");
    bench.click("Import");

    assert_eq!(server.heard("tiller.history.import"), 0);

    bench.window.simulate_input(NOBODY);
    bench.press("enter");
    bench.until("the first is refused", |_| {
        server.heard("tiller.history.import") == 1
    });
    bench.until("another address is imported from", |bench| {
        bench.press("ctrl-a");
        bench.window.simulate_input("old.local");
        bench.click_if_still_shown("Import");
        server.heard("tiller.history.import") == 2
    });
    bench.until("what came is told", |bench| {
        bench.shows("2 prints came from http://old.local:7125.")
    });
    bench.click("Close");

    assert_eq!(bench.question(), None);
    assert_eq!(server.heard("tiller.history.import"), 2);
}

#[gpui::test]
fn importing_prints_is_not_offered_on_a_stock_moonraker(cx: &mut TestAppContext) {
    let server = Server::that_printed(vec![print(1, 1.0)]);
    let mut bench = Bench::with_the_history(cx, &server);

    bench.until("the history is shown", |bench| bench.shows("print 000001"));

    assert!(!bench.shows("Import prints"));
}
