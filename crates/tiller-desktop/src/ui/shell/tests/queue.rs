use std::time::Duration;

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, point, px};
use serde_json::json;
use tiller_client::{Page, QueueRow};

use super::{Bench, server::Server};
use crate::ui::pages::QueueList;

const THOUSANDS: usize = 3000;
const MOST_ROWS_IN_SIGHT: usize = 30;
const STATUS: &str = "server.job_queue.status";
const ORDER: &str = "tiller.queue.order";
const START: &str = "server.job_queue.start";
const REMOVE: &str = "server.job_queue.delete_job";
const THREE: [&str; 3] = ["benchy.gcode", "clip.gcode", "parts/lid.gcode"];

impl Bench {
    fn with_the_queue(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench.click("queue");
        bench
    }

    fn with_three_lined_up(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::with_the_queue(cx, server);

        bench.until("the queue is read", |bench| {
            bench.shows("queued benchy.gcode at 1")
        });
        bench
    }

    fn queue(&self) -> Entity<QueueList> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();
            let queue = page.read(cx).queue().unwrap();

            queue.read(cx).list().clone()
        })
    }

    fn enter_the_queue(&mut self) {
        let list = self.queue();

        self.window
            .update(|window, cx| list.update(cx, |list, cx| list.take_the_focus(window, cx)));
        self.press("home");
    }

    fn page(&self) -> Page {
        self.window
            .read(|cx| self.shell.read(cx).desk.read(cx).page())
    }

    fn told_of_the_queue(&self) -> String {
        let list = self.queue();

        self.window.read(|cx| list.read(cx).said().to_owned())
    }

    fn named_beside(&self) -> Vec<Option<String>> {
        let connection = self.connection().unwrap();

        self.window.read(|cx| {
            connection.read(cx).read(|session| {
                QueueRow::of_those(session, 0..usize::MAX, 48, Duration::ZERO, |_| 0)
                    .into_iter()
                    .map(|row| row.by)
                    .collect()
            })
        })
    }

    fn drag_between(&mut self, from: &'static str, onto: &'static str, further_down: f32) {
        let nothing_held = Modifiers::default();
        let start = self.window.debug_bounds(from).unwrap().center();
        let end =
            self.window.debug_bounds(onto).unwrap().center() + point(px(0.0), px(further_down));

        self.window
            .simulate_mouse_down(start, MouseButton::Left, nothing_held);

        for place in [start + point(px(0.0), px(8.0)), end, end] {
            self.window
                .simulate_mouse_move(place, MouseButton::Left, nothing_held);
        }

        self.settle();
    }

    fn drop_over(&mut self, onto: &'static str) {
        let place = self.window.debug_bounds(onto).unwrap().center();

        self.window
            .simulate_mouse_up(place, MouseButton::Left, Modifiers::default());
        self.settle();
    }
}

#[gpui::test]
fn whoever_queued_a_print_is_named_beside_it_wherever_it_is_moved(cx: &mut TestAppContext) {
    let server = Server::that_lined_up(&THREE);
    let mut bench = Bench::with_three_lined_up(cx, &server);
    let ann = Some("by ann".to_owned());

    bench.until("the person is told", |bench| {
        bench.named_beside() == [ann.clone(), None, None]
    });
    bench.enter_the_queue();
    bench.press("alt-down");
    bench.until("the name moved along", |bench| {
        bench.named_beside() == [None, ann.clone(), None]
    });

    assert_eq!(server.heard("tiller.queue.people"), 1);
}

#[gpui::test]
fn a_print_is_moved_by_keyboard_and_the_move_is_told(cx: &mut TestAppContext) {
    let server = Server::that_lined_up(&THREE);
    let mut bench = Bench::with_three_lined_up(cx, &server);

    bench.enter_the_queue();
    bench.press("alt-down");
    bench.until("it has moved down", |bench| {
        bench.shows("queued benchy.gcode at 2")
    });

    assert_eq!(
        bench.told_of_the_queue(),
        "benchy.gcode is number 2 of 3 now"
    );

    bench.press("alt-end");
    bench.until("it is the last", |bench| {
        bench.shows("queued benchy.gcode at 3")
    });
    bench.press("alt-home");
    bench.until("it is the first again", |bench| {
        bench.shows("queued benchy.gcode at 1")
    });

    assert_eq!(server.lined_up(), THREE);
    assert_eq!(server.heard(ORDER), 3);

    bench.press("alt-up");

    assert_eq!(
        bench.told_of_the_queue(),
        "benchy.gcode is number 1 of 3 now"
    );
    assert_eq!(server.heard(ORDER), 3);
}

#[gpui::test]
fn a_print_is_dragged_to_its_place_and_the_others_make_way(cx: &mut TestAppContext) {
    let server = Server::that_lined_up(&THREE);
    let mut bench = Bench::with_three_lined_up(cx, &server);

    bench.drag_between("queued benchy.gcode at 1", "queued clip.gcode at 2", 20.0);

    assert!(bench.shows("queued clip.gcode at 1"));
    assert!(bench.shows("queued benchy.gcode at 2"));
    assert!(bench.shows("queued lid.gcode at 3"));
    assert_eq!(server.heard(ORDER), 0);

    bench.drop_over("queued benchy.gcode at 2");
    bench.until("the server has the new order", |_| server.heard(ORDER) == 1);
    bench.until("it is shown", |bench| {
        bench.shows("queued benchy.gcode at 2")
    });

    assert_eq!(
        server.lined_up(),
        ["clip.gcode", "benchy.gcode", "parts/lid.gcode"]
    );
}

#[gpui::test]
fn escape_puts_a_dragged_print_back(cx: &mut TestAppContext) {
    let server = Server::that_lined_up(&THREE);
    let mut bench = Bench::with_three_lined_up(cx, &server);

    bench.drag_between("queued benchy.gcode at 1", "queued lid.gcode at 3", 20.0);

    assert!(bench.shows("queued benchy.gcode at 3"));

    bench.press("escape");

    assert!(bench.shows("queued benchy.gcode at 1"));

    bench.drop_over("queued lid.gcode at 3");

    assert_eq!(server.heard(ORDER), 0);
    assert_eq!(server.lined_up(), THREE);
}

#[gpui::test]
fn plus_minus_and_delete_change_how_often_it_is_printed(cx: &mut TestAppContext) {
    let server = Server::that_lined_up(&THREE);
    let mut bench = Bench::with_three_lined_up(cx, &server);

    bench.enter_the_queue();
    bench.press("+");
    bench.until("there is one more", |bench| {
        bench.told_of_the_queue() == "benchy.gcode is lined up 2 times now"
    });

    assert_eq!(server.lined_up()[..2], ["benchy.gcode", "benchy.gcode"]);

    bench.press("-");
    bench.until("there is one less", |bench| {
        bench.told_of_the_queue() == "benchy.gcode is lined up once now"
    });

    assert_eq!(server.lined_up(), THREE);

    bench.click("One more of clip.gcode");
    bench.until("the button does the same", |bench| {
        bench.told_of_the_queue() == "clip.gcode is lined up 2 times now"
    });
    bench.press("home delete");

    let question = bench.question().unwrap();

    assert!(question.contains("benchy.gcode"), "{question}");
    assert_eq!(server.heard(REMOVE), 1);

    bench.click("Take out");
    bench.until("it is out", |_| {
        !server.lined_up().contains(&"benchy.gcode".to_owned())
    });

    assert_eq!(server.heard(REMOVE), 2);
}

#[gpui::test]
fn what_somebody_else_changed_meanwhile_is_not_overwritten(cx: &mut TestAppContext) {
    let server = Server::that_lined_up(&THREE);
    let mut bench = Bench::with_three_lined_up(cx, &server);

    server.line_up_without_a_word("cube.gcode");
    bench.enter_the_queue();
    bench.press("alt-end");
    bench.until("the server refuses it", |_| server.heard(ORDER) == 1);
    bench.until("the queue is read again", |bench| {
        bench.shows("queued cube.gcode at 4")
    });

    assert!(bench.shows("queued benchy.gcode at 1"));
    assert_eq!(server.lined_up().len(), 4);

    server.line_up("vase.gcode");
    bench.until("what is announced appears by itself", |bench| {
        bench.shows("queued vase.gcode at 5")
    });
}

#[gpui::test]
fn the_queue_starts_only_after_a_question_that_names_the_first_print(cx: &mut TestAppContext) {
    let server = Server::that_lined_up(&THREE);
    let mut bench = Bench::with_three_lined_up(cx, &server);

    bench.click("Start queue");

    let question = bench.question().unwrap();

    assert!(question.contains("benchy.gcode"), "{question}");
    assert_eq!(server.heard(START), 0);

    bench.press("escape");

    assert_eq!(bench.question(), None);
    assert_eq!(server.heard(START), 0);
}

#[gpui::test]
fn of_thousands_lined_up_only_the_rows_in_sight_are_drawn(cx: &mut TestAppContext) {
    let names = ["benchy.gcode", "clip.gcode"].repeat(THOUSANDS / 2);
    let server = Server::that_lined_up(&names);
    let mut bench = Bench::with_the_queue(cx, &server);

    bench.until("the queue is read", |bench| {
        bench.shows("queued benchy.gcode at 1")
    });
    bench.enter_the_queue();
    bench.press("end");

    let list = bench.queue();

    assert!(bench.shows("queued clip.gcode at 3000"));
    assert!(!bench.shows("queued benchy.gcode at 1"));
    assert!(bench.window.read(|cx| list.read(cx).rows_drawn) < MOST_ROWS_IN_SIGHT);
}

#[gpui::test]
fn a_temperature_does_not_draw_the_queue_again(cx: &mut TestAppContext) {
    let server = Server::that_lined_up(&THREE);
    let mut bench = Bench::with_three_lined_up(cx, &server);

    bench.until_nothing_is_asked_any_more(&server);

    let list = bench.queue();
    let drawn = bench.window.read(|cx| list.read(cx).times_drawn);

    bench.warm_the_nozzle(&server, 41.0);
    server.report(&json!({"heater_bed": {"temperature": 33.0}}));
    bench.warm_the_nozzle(&server, 42.0);

    assert_eq!(bench.window.read(|cx| list.read(cx).times_drawn), drawn);
}

#[gpui::test]
fn an_empty_queue_says_so_and_leads_to_the_files(cx: &mut TestAppContext) {
    let server = Server::that_lined_up(&[]);
    let mut bench = Bench::with_the_queue(cx, &server);

    bench.until("the queue is read", |bench| bench.shows("Add files"));

    assert_eq!(server.heard(STATUS), 1);

    bench.click("Add files");

    assert!(!bench.shows("Add files"));
    assert_eq!(bench.page(), Page::Files);
}
