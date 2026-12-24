use gpui::{Bounds, Modifiers, Pixels, ScrollHandle, TestAppContext, point, px, size};
use serde_json::Value;
use tiller_client::Page;

use super::{
    Bench,
    pretend_cameras::{PretendCameras, camera},
    server::{Server, a_report_of},
};
use crate::ui::{SMALLEST, parts::sight};

pub(super) const MOST_STOPS: usize = 300;
const ROUNDING: Pixels = px(1.0);

impl Bench {
    fn at_the_smallest(cx: &mut TestAppContext, server: &Server, page: Page) -> Self {
        let mut bench = Self::live(cx, server);

        bench.click(page.slug());
        bench.window.simulate_resize(SMALLEST);
        bench.settle();
        bench.until_nothing_is_asked_any_more(server);
        bench
    }

    pub fn page_scroll(&self) -> ScrollHandle {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).scroll().clone()
        })
    }

    pub(super) fn tab_to_the_next(&mut self, keys: &'static str) -> Bounds<Pixels> {
        self.window.update(|_, cx| sight::last_seen(cx));
        self.press(keys);
        self.window
            .update(|_, cx| sight::last_seen(cx))
            .expect("what has the focus tells where it is")
    }

    pub fn goes_round_in_sight(&mut self, keys: &'static str, area: &'static str) -> usize {
        self.tab_to_the_next(keys);

        let first = self.window.update(|window, cx| window.focused(cx));
        let mut stops_in_the_area = 0;

        for _ in 0..MOST_STOPS {
            let control = self.tab_to_the_next(keys);
            let view = self.bounds_of(area);

            if control.center().x >= view.left() && !self.focus_is_in_the_header() {
                assert_in_sight(control, view);
                stops_in_the_area += 1;
            }

            if self.window.update(|window, cx| window.focused(cx)) == first {
                return stops_in_the_area;
            }
        }

        panic!("Tab never came round");
    }
}

pub(super) fn assert_in_sight(control: Bounds<Pixels>, view: Bounds<Pixels>) {
    let is_higher_than_the_view = control.size.height > view.size.height;

    assert!(
        control.top() >= view.top() - ROUNDING || is_higher_than_the_view,
        "{control:?} begins above {view:?}"
    );
    assert!(
        control.bottom() <= view.bottom() + ROUNDING || is_higher_than_the_view,
        "{control:?} ends below {view:?}"
    );
}

#[gpui::test]
fn tab_through_the_page_of_a_checked_file_leaves_each_control_in_sight(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    server.keep("gcodes/benchy.gcode", "G28");
    server.says_of_a_check("checked", &a_report_of(36));

    let mut bench = Bench::at_the_smallest(cx, &server, Page::Files);

    bench.until("the folder is read", |bench| {
        bench.shows("file benchy.gcode")
    });
    bench.click("file benchy.gcode");
    bench.until("the findings are there", |bench| {
        bench.shows("Ends the print: 12")
    });
    bench.until_nothing_is_asked_any_more(&server);

    assert!(bench.page_scroll().max_offset().y > px(500.0));
    assert!(bench.goes_round_in_sight("tab", "page-area") > 8);
    assert!(bench.goes_round_in_sight("shift-tab", "page-area") > 8);
}

#[gpui::test]
fn tab_through_the_settings_leaves_each_control_in_sight(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::at_the_smallest(cx, &server, Page::Settings);

    assert!(bench.page_scroll().max_offset().y > px(500.0));
    assert!(bench.goes_round_in_sight("tab", "page-area") > 10);
    assert!(bench.goes_round_in_sight("shift-tab", "page-area") > 10);
}

#[gpui::test]
fn tab_through_the_machine_leaves_each_control_in_sight(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::at_the_smallest(cx, &server, Page::Machine);

    bench.until("the cards are there", |bench| bench.shows("card Services"));
    bench.until_nothing_is_asked_any_more(&server);

    assert!(bench.page_scroll().max_offset().y > px(500.0));
    assert!(bench.goes_round_in_sight("tab", "page-area") > 5);
    assert!(bench.goes_round_in_sight("shift-tab", "page-area") > 5);
}

#[gpui::test]
fn tab_through_the_cameras_leaves_each_control_in_sight(cx: &mut TestAppContext) {
    let cameras = PretendCameras::of(["back", "front"].map(|uid| camera(uid, "pictures")).into());
    let server = Server::that_shows(&cameras);
    let mut bench = Bench::live(cx, &server);

    bench.click(Page::Cameras.slug());
    bench.until("the cameras are there", |bench| bench.shows("card front"));
    bench.until_it_is_seen("back");
    bench.until_it_is_seen("front");
    bench.window.simulate_resize(SMALLEST);
    bench.settle();

    assert!(bench.page_scroll().max_offset().y > px(500.0));
    assert!(bench.goes_round_in_sight("tab", "page-area") > 7);
    assert!(bench.goes_round_in_sight("shift-tab", "page-area") > 7);
}

#[gpui::test]
fn a_click_and_a_temperature_leave_the_page_where_it_was_scrolled_to(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::at_the_smallest(cx, &server, Page::Settings);

    let scroll = bench.page_scroll();

    let mut control = bench.tab_to_the_next("tab");

    for _ in 0..MOST_STOPS {
        if scroll.offset().y <= px(-200.0) {
            break;
        }

        control = bench.tab_to_the_next("tab");
    }

    assert!(scroll.offset().y <= px(-200.0));

    let content_top = control.top() - scroll.offset().y;

    for _ in 0..4 {
        bench.tab_to_the_next("shift-tab");
    }

    let view = bench.bounds_of("page-area");
    let half_below = point(
        px(0.0),
        view.bottom() - control.size.height / 2.0 - content_top,
    );

    scroll.set_offset(half_below);
    bench.window.update(|window, _| window.refresh());
    bench.settle();

    let control_top = content_top + half_below.y;

    bench.window.simulate_click(
        point(control.center().x, control_top + px(4.0)),
        Modifiers::default(),
    );
    bench.settle();

    assert_eq!(scroll.offset(), half_below);

    bench.window.simulate_keystrokes("escape");
    bench.settle();
    bench.tab_to_the_next("tab");

    let away = point(px(0.0), px(0.0));

    scroll.set_offset(away);
    bench.window.update(|window, _| window.refresh());
    bench.warm_the_nozzle(&server, 123.0);
    bench.settle();

    assert_eq!(scroll.offset(), away);
}

#[gpui::test]
fn tab_through_a_dialog_that_scrolls_leaves_each_control_in_sight(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::at_the_smallest(cx, &server, Page::Settings);

    bench.window.simulate_resize(size(px(1280.0), px(2600.0)));
    bench.click("More of Glacier");
    bench.click("Make one like it");
    bench.window.simulate_resize(SMALLEST);
    bench.settle();

    let dialog = bench
        .window
        .read(|cx| bench.shell.read(cx).overlays.read(cx).dialog_scroll())
        .unwrap();

    assert!(dialog.max_offset().y > px(200.0));

    let page = bench.page_scroll().offset();

    assert!(bench.goes_round_in_sight("tab", "dialog") > 5);
    assert!(bench.goes_round_in_sight("shift-tab", "dialog") > 5);

    bench.press("escape");

    assert_eq!(bench.page_scroll().offset(), page);
    assert_eq!(bench.question(), None);
}

#[gpui::test]
fn the_folders_in_a_dialog_scroll_to_the_one_tab_reaches(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    for folder in 0..20 {
        server.keep(&format!("gcodes/folder {folder:02}/a.gcode"), "G28");
    }

    server.keep("gcodes/benchy.gcode", "G28");
    server.says_of_a_check("checked", &Value::Null);

    let mut bench = Bench::at_the_smallest(cx, &server, Page::Files);

    bench.window.simulate_resize(size(px(1280.0), px(2400.0)));
    bench.until("the folder is read", |bench| {
        bench.shows("file benchy.gcode")
    });
    bench.click("file benchy.gcode");
    bench.window.simulate_resize(SMALLEST);
    bench.until("the page of the file is there", |bench| bench.shows("Move"));
    bench.click("Move");
    bench.until("the folders are listed", |bench| bench.shows("folder 19"));

    assert!(bench.goes_round_in_sight("tab", "dialog") > 20);
    assert!(bench.goes_round_in_sight("shift-tab", "dialog") > 20);
}

#[gpui::test]
fn the_overview_keeps_both_open_buttons_and_both_stops_in_keyboard_reach(cx: &mut TestAppContext) {
    let first = Server::start("ready", "standby");
    let second = Server::start("ready", "printing");

    let mut bench = Bench::open(cx, &[&first, &second]);

    bench.until("the first is followed", |bench| {
        bench.title() == "Ready · Printer 0"
    });
    bench.click("Printers");
    bench.click("All printers");
    bench.until("the second is followed", |bench| {
        bench.shows("Printer 1 · Printing")
    });
    bench.window.simulate_resize(SMALLEST);
    bench.settle();

    assert_eq!(bench.goes_round_in_sight("tab", "page-area"), 4);
    assert_eq!(bench.goes_round_in_sight("shift-tab", "page-area"), 4);
}
