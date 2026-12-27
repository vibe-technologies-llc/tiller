use std::fs;

use gpui::{
    Bounds, Modifiers, MouseButton, Pixels, TestAppContext, TestBackgroundExecutorExt as _, point,
    px, size,
};
use serde_json::{Value, json};
use tiller_client::Phase;

use super::{Bench, server::Server};
use crate::{test_folder, ui::prepare, vault::pretend::Pretend};

const OURS: &str = "tiller_settings";
const OPEN: &str = "Arrange the dashboard";
const DONE: &str = "Done";
const AS_USUAL: &str = "Back to the usual";
const PRINT: &str = "card Print";
const TEMPERATURES: &str = "card Temperatures";
const TUNING: &str = "card Extrude and tune";
const OUTPUTS: &str = "card Fans and outputs";
const LIGHTS: &str = "card Lights";
const MOVES: &str = "card Move";
const GAP: f32 = 16.0;
const NARROWEST_WITH_TWO_COLUMNS: f32 = 1200.0;

impl Bench {
    pub(super) fn bounds_of(&mut self, selector: &'static str) -> Bounds<Pixels> {
        self.settle();
        self.window
            .debug_bounds(selector)
            .unwrap_or_else(|| panic!("{selector:?} is not on the screen"))
    }

    fn kept_by_another_app(&mut self, server: &Server, dashboard: &Value) {
        server.keep_in(OURS, json!({"dashboard": dashboard}));
        self.look_again();
    }

    fn arranges(&mut self) {
        self.click(OPEN);
        self.until("the cards can be moved", |bench| {
            bench.shows("arranged print")
        });
    }

    fn said_of_the_cards(&self) -> String {
        let dashboard = self.dashboard();

        self.window.read(|cx| {
            let arranger = dashboard.read(cx).arranger().unwrap();

            arranger.read(cx).said().to_owned()
        })
    }

    fn drag_a_card(&mut self, card: &'static str, onto: &'static str) {
        let nothing_held = Modifiers::default();
        let start = self.bounds_of(card).center();
        let onto = self.bounds_of(onto);
        let end = point(onto.center().x, onto.top() + px(4.0));

        self.window
            .simulate_mouse_down(start, MouseButton::Left, nothing_held);

        for place in [start + point(px(0.0), px(8.0)), end, end] {
            self.window
                .simulate_mouse_move(place, MouseButton::Left, nothing_held);
        }

        self.settle();

        assert!(self.shows("drop-place"));

        self.window
            .simulate_mouse_up(end, MouseButton::Left, nothing_held);
        self.settle();
    }
}

fn first_column(server: &Server) -> Value {
    server.kept_in(OURS)["dashboard"]["columns"][0].clone()
}

#[gpui::test]
fn a_card_moved_or_hidden_in_another_app_is_so_here(cx: &mut TestAppContext) {
    let server = Server::equipped("standby");
    let mut bench = Bench::equipped(cx, &server);

    assert!(bench.bounds_of(TEMPERATURES).left() > bench.bounds_of(PRINT).left());
    assert!(bench.shows(LIGHTS));

    bench.kept_by_another_app(
        &server,
        &json!({
            "columns": [["temperatures", "print"], ["moves"]],
            "hidden": {"lights": true}
        }),
    );
    bench.until("the lights are gone", |bench| !bench.shows(LIGHTS));

    let (temperatures, print) = (bench.bounds_of(TEMPERATURES), bench.bounds_of(PRINT));

    assert_eq!(temperatures.left(), print.left());
    assert!(temperatures.bottom() < print.top());
    assert!(bench.bounds_of(MOVES).left() > print.left());
}

#[gpui::test]
fn a_card_that_gets_another_width_is_measured_anew(cx: &mut TestAppContext) {
    let server = Server::equipped("standby");
    let mut bench = Bench::equipped(cx, &server);

    bench
        .window
        .simulate_resize(size(px(NARROWEST_WITH_TWO_COLUMNS), px(2400.0)));

    for width in ["narrow", "wide", "narrow"] {
        let before = bench.bounds_of(TUNING);

        bench.kept_by_another_app(&server, &json!({"width": width}));
        bench.until("the columns have changed", |bench| {
            bench.bounds_of(TUNING).size.width != before.size.width
        });

        let tuning = bench.bounds_of(TUNING);
        let outputs = bench.bounds_of(OUTPUTS);

        assert_ne!(tuning.size.height, before.size.height, "{width}");
        assert_eq!(outputs.top() - tuning.bottom(), px(GAP), "{width}");
    }
}

#[gpui::test]
fn every_card_fits_into_the_narrowest_column(cx: &mut TestAppContext) {
    let server = Server::equipped("standby");
    let mut bench = Bench::equipped(cx, &server);

    bench
        .window
        .simulate_resize(size(px(NARROWEST_WITH_TWO_COLUMNS), px(2400.0)));
    bench.kept_by_another_app(
        &server,
        &json!({
            "columns": [["print", "temperatures", "moves"], ["macros"]],
            "width": "narrow"
        }),
    );
    bench.until("the columns have changed", |bench| {
        bench.bounds_of(TEMPERATURES).left() == bench.bounds_of(PRINT).left()
    });

    for (card, inside) in [
        (TEMPERATURES, "Turn Bed off"),
        (TEMPERATURES, "Target of Bed"),
        (TEMPERATURES, "chart"),
        (MOVES, "Home X"),
        (MOVES, "Home all"),
    ] {
        let (card, inside) = (bench.bounds_of(card), bench.bounds_of(inside));

        assert!(inside.right() < card.right(), "{inside:?} in {card:?}");
    }
}

#[gpui::test]
fn a_card_is_moved_by_its_button_and_the_way_back_is_one_press(cx: &mut TestAppContext) {
    let server = Server::equipped("standby");
    let mut bench = Bench::equipped(cx, &server);

    bench.arranges();
    bench.click("Lights: into the second column");
    bench.until("it is kept", |_| {
        first_column(&server) == json!(["print", "camera", "extrude-and-tune", "spool", "outputs"])
    });
    bench.until("it is told", |bench| !bench.said_of_the_cards().is_empty());

    assert!(bench.said_of_the_cards().starts_with("Lights"));

    bench.click(DONE);

    assert!(bench.bounds_of(LIGHTS).left() > bench.bounds_of(PRINT).left());

    bench.arranges();
    bench.click(AS_USUAL);
    bench.until("nothing is kept", |_| {
        server.kept_in(OURS).get("dashboard").is_none()
    });

    assert!(!bench.shows("dialog"));

    bench.click(DONE);

    assert_eq!(
        bench.bounds_of(LIGHTS).left(),
        bench.bounds_of(PRINT).left()
    );
}

#[gpui::test]
fn a_card_is_dragged_into_the_other_column(cx: &mut TestAppContext) {
    let server = Server::equipped("standby");
    let mut bench = Bench::equipped(cx, &server);

    bench.arranges();
    bench.drag_a_card("arranged temperatures", "arranged print");
    bench.until("it is kept", |_| {
        first_column(&server)[0] == json!("temperatures")
    });

    bench.until("it stands there", |bench| {
        let (temperatures, print) = (
            bench.bounds_of("arranged temperatures"),
            bench.bounds_of("arranged print"),
        );

        temperatures.left() == print.left() && temperatures.top() < print.top()
    });

    assert!(!bench.shows("drop-place"));
}

#[gpui::test]
fn a_hidden_card_is_gone_until_it_is_shown_again_and_the_print_always_stays(
    cx: &mut TestAppContext,
) {
    let server = Server::equipped("standby");
    let mut bench = Bench::equipped(cx, &server);

    bench.arranges();
    bench.click("Print: hide");
    bench.click("Lights: hide");
    bench.until("it is kept", |_| {
        server.kept_in(OURS)["dashboard"]["hidden"] == json!({"lights": true})
    });
    bench.until("it can be shown again", |bench| bench.shows("Lights: show"));
    bench.click(DONE);

    assert!(!bench.shows(LIGHTS));
    assert!(bench.shows(PRINT));

    bench.arranges();
    bench.click("Lights: show");
    bench.until("it can be hidden again", |bench| {
        bench.shows("Lights: hide")
    });
    bench.click(DONE);

    assert!(bench.shows(LIGHTS));
}

#[gpui::test]
fn a_temperature_redraws_no_other_card_where_the_owner_moved_them(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::equipped(cx, &server);

    bench.kept_by_another_app(
        &server,
        &json!({"columns": [["temperatures", "moves"], ["print", "extrude-and-tune"]]}),
    );
    bench.until("the cards have moved", |bench| {
        bench.bounds_of(TEMPERATURES).left() < bench.bounds_of(PRINT).left()
    });
    bench.until_nothing_is_asked_any_more(&server);
    bench.warm_the_nozzle(&server, 25.0);

    let before = bench.draws();

    for celsius in [30.0, 40.0, 50.0] {
        bench.warm_the_nozzle(&server, celsius);
    }

    let after = bench.draws();

    assert!(after.rows[0] > before.rows[0]);
    assert_eq!((after.print, after.tuning), (before.print, before.tuning));
    assert_eq!((after.axes, after.chart), (before.axes, before.chart));
}

const TEMPERATURES_FIRST: &str = r#"{"columns":[["temperatures","print"]]}"#;

#[gpui::test]
fn the_dashboard_is_in_its_owners_order_before_the_printer_has_answered(cx: &mut TestAppContext) {
    let folder = test_folder::that_outlives_the_app(cx);

    fs::write(
        folder.path().join("desktop.toml"),
        format!(
            "version = 9\n[[printers]]\nname = \"Away\"\naddress = \"127.0.0.1:9\"\n\
             dashboard = '{TEMPERATURES_FIRST}'\n"
        ),
    )
    .unwrap();
    cx.executor().allow_parking();
    cx.update(prepare);

    let mut bench = Bench::start(cx, folder, Pretend::default());

    assert_ne!(bench.phase(), Some(Phase::Live));
    assert!(bench.bounds_of(TEMPERATURES).top() < bench.bounds_of(PRINT).top());
}

#[gpui::test]
fn the_dashboard_is_remembered_for_the_printer_and_follows_one_changed_elsewhere(
    cx: &mut TestAppContext,
) {
    let server = Server::equipped("standby");
    let mut bench = Bench::equipped(cx, &server);

    bench.kept_by_another_app(&server, &json!({"columns": [["temperatures", "print"]]}));
    bench.until("it is shown", |bench| {
        bench.bounds_of(TEMPERATURES).top() < bench.bounds_of(PRINT).top()
    });

    assert!(bench.saved().contains("dashboard = "));

    server.keep_in(OURS, json!({}));

    let mut bench = bench.restart();

    bench.until("what was changed meanwhile follows", |bench| {
        bench.shows(PRINT) && bench.bounds_of(PRINT).top() <= bench.bounds_of(TEMPERATURES).top()
    });

    assert!(!bench.saved().contains("dashboard = "));
}

#[gpui::test]
fn a_dashboard_being_arranged_stays_so_when_a_change_is_told(cx: &mut TestAppContext) {
    let server = Server::equipped("standby");
    let mut bench = Bench::equipped(cx, &server);

    bench.arranges();
    server.keep_in(OURS, json!({"dashboard": {"hidden": {"lights": true}}}));
    server.tells_that_the_settings_changed();
    bench.until("the lights are shown as hidden", |bench| {
        bench.shows("Lights: show")
    });

    assert!(bench.shows("arranged print"));

    bench.click("Lights: show");
    bench.until("they are shown again", |_| {
        server.kept_in(OURS)["dashboard"]["hidden"]["lights"].is_null()
    });
}
