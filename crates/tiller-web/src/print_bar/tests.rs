use leptos::prelude::*;
use serde_json::{Value, json};
use tiller_client::{Action, Page};

use super::*;
use crate::{
    bench::{Bench, assert_tells_the_share_as_a_figure},
    controls::Controls,
    wash::PrintColour,
};

fn printing() -> Value {
    json!({
        "print_stats": {"filename": "benchy.gcode", "state": "printing", "print_duration": 60.0},
        "virtual_sdcard": {"progress": 0.25},
        "pause_resume": {"is_paused": false}
    })
}

fn drawn(bench: &Bench, route: Route) -> String {
    let _it_may_be_there_already = any_spawner::Executor::init_futures_executor();

    provide_context(bench.link);
    provide_context(Controls::new(bench.link));
    provide_context(PrintColour::new());

    view! { <PrintBar route=Signal::stored(route) /> }.to_html()
}

#[test]
fn a_print_stands_at_the_foot_of_another_page_named_and_leading_to_the_dashboard() {
    let bench = Bench::with(printing());

    let html = drawn(&bench, Route::Page(Page::Files));

    assert_tells_the_share_as_a_figure(&html);

    for word in [
        "class=\"print-bar\"",
        "href=\"/\"",
        "aria-label=\"benchy.gcode, Printing, 25.0 %. Open the dashboard\"",
        "<span>Pause<",
        "<span>Cancel print<",
    ] {
        assert!(html.contains(word), "{word} is missing in {html}");
    }
}

#[test]
fn the_bar_is_away_on_the_dashboard_and_on_all_printers() {
    let bench = Bench::with(printing());

    let on_the_dashboard = drawn(&bench, Route::Page(Page::Dashboard));
    let on_all_printers = drawn(&bench, Route::Printers);

    assert!(
        !on_the_dashboard.contains("print-bar"),
        "{on_the_dashboard}"
    );
    assert!(!on_all_printers.contains("print-bar"), "{on_all_printers}");
}

#[test]
fn the_bar_leaves_once_the_print_has_ended() {
    let bench = Bench::with(printing());

    let during = drawn(&bench, Route::Page(Page::Console));

    bench.report(&json!({"print_stats": {"state": "complete"}}));

    let after = drawn(&bench, Route::Page(Page::Console));

    assert!(during.contains("print-bar"), "{during}");
    assert!(!after.contains("print-bar"), "{after}");
}

#[test]
fn cancelling_from_the_bar_asks_first_and_pausing_does_not() {
    let bench = Bench::with(printing());
    let controls = Controls::new(bench.link);
    let card = follow_the_print_under_way(bench.link)
        .get_untracked()
        .unwrap();

    controls.press(&cancelling().action, RwSignal::new(None));

    assert_eq!(controls.question().unwrap().title, "Cancel benchy.gcode?");
    assert_eq!(bench.answer_everything(), []);

    let next = next_deed(&card);

    assert_eq!(next.action, Action::Pause);
    assert_eq!(next.icon, Icon::Pause);
}

#[test]
fn a_paused_print_is_resumed_from_the_bar() {
    let bench = Bench::with(printing());

    bench.report(&json!({
        "print_stats": {"state": "paused"},
        "pause_resume": {"is_paused": true}
    }));

    let card = follow_the_print_under_way(bench.link)
        .get_untracked()
        .unwrap();
    let next = next_deed(&card);

    assert_eq!(next.action, Action::Resume);
    assert_eq!(next.icon, Icon::Play);
}
