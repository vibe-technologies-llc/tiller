use gpui::{
    Bounds, ClipboardItem, Entity, Focusable as _, Modifiers, MouseButton, Pixels, TestAppContext,
    point, px, size,
};
use tiller_client::{ConsoleFilter, ConsoleInk, Page};

use super::{Bench, server::Server};
use crate::ui::pages::Console;

const FIELD: &str = "Command";
const LINES: usize = 60;
const REFUSAL: &str = "Must home axis first";

impl Bench {
    fn at_the_console(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        let desk = bench.window.read(|cx| bench.shell.read(cx).desk.clone());

        bench
            .window
            .update(|_, cx| desk.update(cx, |desk, cx| desk.open_page(Page::Console, cx)));
        bench.until("the console is open", |bench| bench.shows(FIELD));
        bench
    }

    fn console(&self) -> Entity<Console> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).console().unwrap().clone()
        })
    }

    fn typed(&self) -> String {
        let console = self.console();

        self.window.read(|cx| console.read(cx).typed(cx))
    }

    fn lines(&self) -> Vec<(String, ConsoleInk)> {
        let console = self.console();

        self.window
            .read(|cx| console.read(cx).log().read(cx).lines())
    }

    fn last_line(&self) -> Option<String> {
        self.lines().pop().map(|(text, _)| text)
    }

    fn times_the_log_was_drawn(&self) -> usize {
        let console = self.console();

        self.settle();
        self.window
            .read(|cx| console.read(cx).log().read(cx).times_drawn)
    }

    fn hears(&mut self, server: &Server, line: &'static str) {
        server.say(line);
        self.until("the line arrives", |bench| {
            bench.last_line().as_deref() == Some(line)
        });
    }

    fn fill(&mut self, server: &Server) {
        let before = self.lines().len();

        for index in 0..LINES {
            server.say(&format!("number {index}"));

            if index % 10 == 9 {
                self.until("the lines arrive", |bench| {
                    bench.lines().len() == before + index + 1
                });
            }
        }
    }

    fn place_of(&mut self, line: &'static str) -> Option<Bounds<Pixels>> {
        self.window.update(|window, _| window.refresh());
        self.settle();
        self.window.debug_bounds(line)
    }

    fn sees(&mut self, line: &'static str) -> bool {
        self.place_of(line).is_some()
    }
}

#[gpui::test]
fn a_macro_is_found_by_a_part_of_its_name_and_taken_with_the_keyboard(cx: &mut TestAppContext) {
    let server = Server::that_loads_filament();
    let mut bench = Bench::at_the_console(cx, &server);

    bench.click(FIELD);
    bench.window.simulate_input("filam");

    assert!(bench.shows("suggestion LOAD_FILAMENT"));

    bench.press("down");
    bench.press("enter");

    assert_eq!(bench.typed(), "LOAD_FILAMENT ");
    assert!(bench.shows("suggestion LENGTH"));

    bench.press("tab");
    bench.window.simulate_input("80");

    assert_eq!(bench.typed(), "LOAD_FILAMENT LENGTH=80");

    bench.press("enter");
    bench.until("the macro is run", |_| {
        server.heard("LOAD_FILAMENT LENGTH=80") == 1
    });

    assert_eq!(bench.typed(), "");
}

#[gpui::test]
fn a_typed_line_is_sent_as_it_was_written(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::at_the_console(cx, &server);

    bench.click(FIELD);
    bench.window.simulate_input("  m117 Hot  ; żółty {x}");
    bench.press("enter");
    bench.until("the line is heard", |_| {
        server.heard("  m117 Hot  ; żółty {x}") == 1
    });
    bench.window.update(|_, cx| {
        cx.write_to_clipboard(ClipboardItem::new_string("G28 X\nG1 X5\n".to_owned()));
    });
    bench.press("ctrl-v");

    assert_eq!(bench.typed(), "G28 X↲G1 X5");

    bench.press("enter");
    bench.until("both lines are heard", |_| {
        server.heard("G28 X\nG1 X5") == 1
    });
}

#[gpui::test]
fn what_was_sent_comes_back_with_the_arrow_and_a_draft_outlives_the_page(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::at_the_console(cx, &server);

    let desk = bench.window.read(|cx| bench.shell.read(cx).desk.clone());

    bench.click(FIELD);
    bench.window.simulate_input("G28");
    bench.press("enter");
    bench.window.simulate_input("zz");
    bench.press("up");

    assert_eq!(bench.typed(), "G28");

    bench.press("down");

    assert_eq!(bench.typed(), "zz");

    for page in [Page::Files, Page::Console] {
        bench
            .window
            .update(|_, cx| desk.update(cx, |desk, cx| desk.open_page(page, cx)));
        bench.settle();
    }

    assert_eq!(bench.typed(), "zz");
}

#[gpui::test]
fn escape_closes_the_suggestions_and_tab_goes_on_once_there_are_none(cx: &mut TestAppContext) {
    let server = Server::that_loads_filament();
    let mut bench = Bench::at_the_console(cx, &server);

    bench.click(FIELD);
    bench.window.simulate_input("filam");
    bench.press("escape");

    assert!(!bench.shows("suggestion LOAD_FILAMENT"));

    bench.press("tab");
    bench.window.simulate_input("x");

    assert_eq!(bench.typed(), "filam");
}

#[gpui::test]
fn a_line_arriving_while_somebody_reads_further_up_does_not_move_the_list(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::at_the_console(cx, &server);

    bench.fill(&server);

    assert!(bench.sees("line number 59"));
    assert!(!bench.sees("line number 0"));

    let log = bench
        .console()
        .read_with(&bench.window, |console, _| console.log().clone());

    bench
        .window
        .update(|window, cx| window.focus(&log.focus_handle(cx), cx));
    bench.press("home");

    let place = bench.place_of("line number 5").unwrap();

    bench.hears(&server, "one more");

    assert_eq!(bench.place_of("line number 5"), Some(place));
    assert!(bench.shows("1 new line"));

    bench.click("1 new line");

    assert!(bench.sees("line one more"));
    assert!(!bench.shows("1 new line"));

    bench.hears(&server, "and another");

    assert!(bench.sees("line and another"));
}

#[gpui::test]
fn a_filter_hides_the_reports_of_temperatures(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::at_the_console(cx, &server);

    bench.hears(&server, "B:60.0 /60.0 T0:214.9 /215.0");
    bench.hears(&server, "echo: purging");

    assert!(bench.sees(ConsoleFilter::Presses.about().unwrap()));

    bench.click("Hide temperatures");

    assert_eq!(bench.lines().len(), 1);

    bench.click("Hide temperatures");

    assert_eq!(bench.lines().len(), 2);
}

#[gpui::test]
fn a_refusal_of_klippers_stands_out_and_is_told_in_the_console_alone(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::at_the_console(cx, &server);

    server.refuse_scripts(REFUSAL);
    bench.click(FIELD);
    bench.window.simulate_input("G1 X10");
    bench.press("enter");
    bench.until("the refusal is told", |bench| {
        bench.last_line().as_deref() == Some(REFUSAL)
    });

    let inks: Vec<_> = bench.lines().into_iter().map(|(_, ink)| ink).collect();
    let overlays = bench
        .window
        .read(|cx| bench.shell.read(cx).overlays.clone());

    assert_eq!(inks, [ConsoleInk::Sent, ConsoleInk::Danger]);
    assert_eq!(bench.window.read(|cx| overlays.read(cx).told().len()), 0);
}

#[gpui::test]
fn text_is_marked_over_several_lines_and_copied(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::at_the_console(cx, &server);

    for line in ["first", "second", "third"] {
        bench.hears(&server, line);
    }

    let from = bench.place_of("line first").unwrap();
    let to = bench.place_of("line second").unwrap();

    bench.window.simulate_mouse_down(
        from.origin + point(px(104.0), px(12.0)),
        MouseButton::Left,
        Modifiers::default(),
    );
    bench.window.simulate_mouse_move(
        point(to.right() - px(40.0), to.center().y),
        MouseButton::Left,
        Modifiers::default(),
    );
    bench.window.simulate_mouse_up(
        point(to.right() - px(40.0), to.center().y),
        MouseButton::Left,
        Modifiers::default(),
    );
    bench.press("ctrl-c");

    let copied = bench
        .window
        .read(gpui::App::read_from_clipboard)
        .and_then(|item| item.text())
        .unwrap();
    let lines: Vec<_> = copied.lines().collect();

    assert_eq!(lines.len(), 2);
    assert!(lines[0].ends_with("irst") && lines[1].ends_with(" second"));
}

#[gpui::test]
fn neither_a_temperature_nor_a_typed_letter_redraws_the_lines(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::at_the_console(cx, &server);

    bench.fill(&server);
    bench.click(FIELD);
    bench.window.simulate_input("f");

    let before = bench.times_the_log_was_drawn();

    bench.window.simulate_input("ilam");
    server.report(&serde_json::json!({"extruder": {"temperature": 99.0}}));
    bench.until("the nozzle warms", |bench| bench.nozzle() == Some(99.0));

    assert_eq!(bench.times_the_log_was_drawn(), before);
}

#[gpui::test]
fn the_stop_goes_out_over_open_suggestions(cx: &mut TestAppContext) {
    let server = Server::that_loads_filament();
    let mut bench = Bench::at_the_console(cx, &server);

    bench.window.simulate_resize(size(px(720.0), px(560.0)));
    bench.click(FIELD);
    bench.window.simulate_input("filam");
    bench.press("shift-escape");
    bench.until("the stop is heard", |_| {
        server.heard("printer.emergency_stop") == 1
    });

    assert!(bench.shows("suggestion LOAD_FILAMENT"));
}
