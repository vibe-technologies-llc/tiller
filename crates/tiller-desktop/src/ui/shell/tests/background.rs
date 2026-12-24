use std::{cell::Cell, future::ready};

use gpui::WindowDecorations;
use serde_json::Value;
use tiller_client::TidingKind;
use tiller_link::{Address, Authorities};
use tiller_tray::{Bus, PretendDesktop, ShownNotice};

use super::{assistant::Client, *};
use crate::{desk::NewPrinter, preferences::Allowed, window::TheWindow};

const ENOUGH_ROUNDS_FOR_A_NOTICE: usize = 40;

struct App<'a> {
    cx: &'a mut TestAppContext,
    desk: Entity<Desk>,
    folder: Rc<TempDir>,
    has_quit: Rc<Cell<bool>>,
}

impl<'a> App<'a> {
    fn open(
        cx: &'a mut TestAppContext,
        desktop: &PretendDesktop,
        servers: &[&Server],
        background: &str,
    ) -> Self {
        let folder = test_folder::that_outlives_the_app(cx);
        let settings = folder.path().join("desktop.toml");
        let printers = servers.iter().enumerate().map(|(index, server)| {
            format!(
                "[[printers]]\nname = \"Printer {index}\"\naddress = \"{}\"\n",
                server.address()
            )
        });

        fs::write(
            &settings,
            format!(
                "version = 11\n[background]\n{background}\n{}",
                printers.collect::<String>()
            ),
        )
        .unwrap();
        cx.executor().allow_parking();

        let bus = Bus::At(desktop.address().to_owned());
        let has_quit = Rc::new(Cell::new(false));
        let quits = Rc::clone(&has_quit);

        let desk = cx.update(|cx| {
            prepare(cx);
            cx.on_app_quit(move |_| {
                quits.set(true);
                ready(())
            })
            .detach();

            let memory = Memory::open(Ok(settings));
            let desk = cx.new(|cx| Desk::new(memory, Rc::new(Pretend::default()), cx));

            TheWindow::open(
                desk.clone(),
                Shown::Page(Page::Dashboard),
                WindowDecorations::Server,
                Some(bus),
                cx,
            );
            desk
        });
        let mut app = Self {
            cx,
            desk,
            folder,
            has_quit,
        };

        app.until("the window is open", |app| app.cx.windows().len() == 1);
        app
    }

    fn settle(&mut self) {
        self.cx.run_until_parked();

        for window in self.cx.windows() {
            VisualTestContext::from_window(window, self.cx).run_until_parked_with_frame();
        }
    }

    fn until(&mut self, what: &str, mut holds: impl FnMut(&mut Self) -> bool) {
        let given_up_at = Instant::now() + PATIENCE;

        loop {
            self.settle();

            if holds(self) {
                return;
            }

            assert!(Instant::now() < given_up_at, "never happened: {what}");

            thread::sleep(BETWEEN_LOOKS);
        }
    }

    fn until_the_tray_says(&mut self, desktop: &PretendDesktop, wanted: &str) {
        self.until(wanted, |_| {
            desktop
                .item()
                .is_some_and(|item| item.words.contains(wanted))
        });
    }

    fn until_a_tray_is_known(&mut self) {
        self.until("the tray is known", |app| {
            app.cx.read(|cx| app.desk.read(cx).has_a_tray())
        });
    }

    fn close_the_window(&mut self) {
        let window = self.cx.windows()[0];

        window
            .update(self.cx, |_, window, _| window.remove_window())
            .unwrap();
        self.cx.run_until_parked();

        assert_eq!(self.cx.windows(), []);
    }

    fn shown(&self) -> Option<Address> {
        self.cx.read(|cx| {
            self.desk
                .read(cx)
                .shown()
                .map(|printer| printer.address.0.clone())
        })
    }

    fn the_only_notice(&mut self, desktop: &PretendDesktop) -> ShownNotice {
        self.until("a notice", |_| !desktop.notices().is_empty());

        for _ in 0..ENOUGH_ROUNDS_FOR_A_NOTICE {
            self.cx.run_until_parked();
            thread::sleep(BETWEEN_LOOKS);
        }

        let mut notices = desktop.notices();

        assert_eq!(notices.len(), 1, "{notices:?}");
        notices.remove(0)
    }

    fn saved(&mut self) -> String {
        self.cx.executor().advance_clock(LONG_ENOUGH_TO_SAVE);
        self.cx.run_until_parked();

        fs::read_to_string(self.folder.path().join("desktop.toml")).unwrap()
    }
}

const TOLD_ALREADY: &str = "said_that_it_stays = true";

fn finish(server: &Server) {
    server.report(&json!({"print_stats": {"state": "complete"}}));
}

#[gpui::test]
fn a_print_that_finishes_with_the_window_closed_is_told_and_pressing_it_opens_its_printer(
    cx: &mut TestAppContext,
) {
    let desktop = PretendDesktop::with_a_tray();
    let first = Server::start("ready", "standby");
    let second = Server::start("ready", "printing");

    let mut app = App::open(cx, &desktop, &[&first, &second], TOLD_ALREADY);

    app.until_the_tray_says(&desktop, "Printer 1: Printing · 25 %");
    app.close_the_window();

    assert!(!app.has_quit.get());

    finish(&second);

    let notice = app.the_only_notice(&desktop);

    assert_eq!(notice.title, "Printer 1 · Finished: benchy.gcode");
    assert_eq!(app.shown(), Some(first.address()));

    desktop.presses_the_notice(notice.id);
    app.until("the window is back", |app| app.cx.windows().len() == 1);

    assert_eq!(app.shown(), Some(second.address()));
}

#[gpui::test]
fn each_printer_has_one_connection_and_the_menu_stops_the_one_it_names(cx: &mut TestAppContext) {
    let desktop = PretendDesktop::with_a_tray();
    let first = Server::start("ready", "printing");
    let second = Server::start("ready", "printing");

    let mut app = App::open(cx, &desktop, &[&first, &second], TOLD_ALREADY);

    app.until_the_tray_says(&desktop, "Printer 0: Printing · 25 %");
    app.until_the_tray_says(&desktop, "Printer 1: Printing · 25 %");

    assert_eq!((first.connections(), second.connections()), (1, 1));

    app.close_the_window();
    desktop.chooses("Stop Printer 1");
    app.until("the second is stopped", |_| {
        second.heard("printer.emergency_stop") == 1
    });

    assert_eq!(first.heard("printer.emergency_stop"), 0);
    assert_eq!(app.cx.windows(), []);

    desktop.chooses("Printer 1: Printing · 25 %");
    app.until("the window is back", |app| app.cx.windows().len() == 1);
    app.until("the second has the one connection", |_| {
        second.connections() == 1 && first.connections() == 1
    });

    assert_eq!(app.shown(), Some(second.address()));
}

#[gpui::test]
fn overview_shares_the_connections_of_the_tray(cx: &mut TestAppContext) {
    let desktop = PretendDesktop::with_a_tray();
    let first = Server::start("ready", "standby");
    let second = Server::start("ready", "standby");

    let mut app = App::open(cx, &desktop, &[&first, &second], TOLD_ALREADY);

    app.until_the_tray_says(&desktop, "Printer 1: Ready");
    app.desk.clone().update(app.cx, Desk::open_overview);
    app.cx.run_until_parked();

    assert_eq!((first.connections(), second.connections()), (1, 1));
    assert_eq!(second.heard("server.connection.identify"), 1);
}

#[gpui::test]
fn closing_for_the_first_time_says_that_it_stays_and_quit_ends_it(cx: &mut TestAppContext) {
    let desktop = PretendDesktop::with_a_tray();
    let server = Server::start("ready", "standby");

    let mut app = App::open(cx, &desktop, &[&server], "");

    app.until_a_tray_is_known();
    app.close_the_window();

    let notice = app.the_only_notice(&desktop);

    assert_eq!(notice.title, "tiller is still here");
    assert!(app.saved().contains(TOLD_ALREADY));

    desktop.chooses("Open tiller");
    app.until("the window is back", |app| app.cx.windows().len() == 1);
    app.close_the_window();

    assert_eq!(desktop.notices().len(), 1);
    assert!(!app.has_quit.get());

    desktop.chooses("Quit");
    app.until("it has ended", |app| app.has_quit.get());
}

#[gpui::test]
fn closing_ends_it_where_there_is_no_tray_or_it_is_not_to_stay(cx: &mut TestAppContext) {
    let without_a_tray = PretendDesktop::start();
    let server = Server::start("ready", "standby");

    let mut app = App::open(cx, &without_a_tray, &[&server], "");

    app.close_the_window();
    app.until("it has ended", |app| app.has_quit.get());
}

#[gpui::test]
fn one_that_is_not_to_stay_shows_no_icon_and_ends_with_its_window(cx: &mut TestAppContext) {
    let desktop = PretendDesktop::with_a_tray();
    let server = Server::start("ready", "standby");

    let mut app = App::open(cx, &desktop, &[&server], "");

    app.until_a_tray_is_known();
    app.desk.clone().update(app.cx, |desk, cx| {
        desk.change_the_background(|background| background.stays_in_the_tray = false, cx);
    });
    app.until("the icon is gone", |app| {
        desktop.item().is_none() && !app.cx.read(|cx| app.desk.read(cx).has_a_tray())
    });
    app.close_the_window();
    app.until("it has ended", |app| app.has_quit.get());
}

#[gpui::test]
fn a_tray_that_goes_away_for_good_brings_the_window_back(cx: &mut TestAppContext) {
    let desktop = PretendDesktop::with_a_tray();
    let server = Server::start("ready", "standby");

    let mut app = App::open(cx, &desktop, &[&server], TOLD_ALREADY);

    app.until_a_tray_is_known();
    app.close_the_window();
    desktop.closes_its_tray();
    app.until("the tray is missed", |app| {
        !app.cx.read(|cx| app.desk.read(cx).has_a_tray())
    });

    assert_eq!(app.cx.windows(), []);

    app.cx.executor().advance_clock(Duration::from_secs(20));
    app.until("the window is back", |app| app.cx.windows().len() == 1);

    assert!(!app.has_quit.get());
}

#[gpui::test]
fn what_is_switched_off_is_not_told(cx: &mut TestAppContext) {
    let desktop = PretendDesktop::with_a_tray();
    let first = Server::start("ready", "printing");
    let second = Server::start("ready", "printing");

    let mut app = App::open(cx, &desktop, &[&first, &second], TOLD_ALREADY);

    app.until_the_tray_says(&desktop, "Printer 0: Printing");
    app.until_the_tray_says(&desktop, "Printer 1: Printing");
    app.desk.clone().update(app.cx, |desk, cx| {
        desk.change_the_background(
            |background| background.tell(TidingKind::Finished, false),
            cx,
        );
    });
    finish(&first);
    app.until_the_tray_says(&desktop, "Printer 0: Finished");
    second.report(&json!({"print_stats": {"state": "error", "message": "Must home axis first"}}));

    let notice = app.the_only_notice(&desktop);

    assert_eq!(notice.title, "Printer 1 · Failed: benchy.gcode");
    assert_eq!(notice.body, "Klipper says: Must home axis first");
}

#[gpui::test]
fn a_printer_added_or_removed_comes_to_the_tray_and_leaves_it(cx: &mut TestAppContext) {
    let desktop = PretendDesktop::with_a_tray();
    let first = Server::start("ready", "standby");
    let second = Server::start("ready", "standby");

    let mut app = App::open(cx, &desktop, &[&first], TOLD_ALREADY);

    app.until_the_tray_says(&desktop, "Printer 0: Ready");
    app.desk.clone().update(app.cx, |desk, cx| {
        desk.add(
            NewPrinter {
                name: "Shed".to_owned(),
                address: second.address(),
                is_outside: false,
                credential: None,
                pass: None,
                authorities: Authorities::default(),
            },
            cx,
        );
    });
    app.until_the_tray_says(&desktop, "Shed: Ready");
    app.until("each has one connection", |_| {
        (first.connections(), second.connections()) == (1, 1)
    });
    app.desk
        .clone()
        .update(app.cx, |desk, cx| desk.remove(&first.address(), cx));
    app.until("the first is left alone", |_| {
        first.connections() == 0
            && desktop
                .item()
                .is_some_and(|item| !item.words.contains("Printer 0"))
    });
}

#[gpui::test]
fn a_printer_that_wants_a_key_is_named_so_and_no_question_is_asked(cx: &mut TestAppContext) {
    let desktop = PretendDesktop::with_a_tray();
    let first = Server::start("ready", "standby");
    let second = Server::that_forces_logins();

    let mut app = App::open(cx, &desktop, &[&first, &second], TOLD_ALREADY);

    app.until_the_tray_says(&desktop, "Printer 1: The printer asks for a key");
    app.close_the_window();

    assert_eq!(desktop.notices(), []);
    assert_eq!(app.cx.windows(), []);
}

#[gpui::test]
fn settings_of_this_computer_are_changed_on_their_card_and_kept(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::live(cx, &server);

    bench.click("settings");
    bench.click("A print is paused");
    bench.click("Stay in the tray");

    let saved = bench.saved();

    assert!(saved.contains("tells_paused = false"), "{saved}");
    assert!(saved.contains("stays_in_the_tray = false"), "{saved}");

    bench.click("Tell about prints");
    bench.click("A print has failed");

    let saved = bench.saved();

    assert!(saved.contains("tells = false"), "{saved}");
    assert!(saved.contains("tells_failed = true"), "{saved}");
}

fn answer(app: &mut App, client: &Client) -> Value {
    let mut answer = None;

    app.until("the assistant is answered", |_| {
        answer = client.heard.try_recv().ok();
        answer.is_some()
    });

    serde_json::from_str(&answer.unwrap()).unwrap()
}

fn an_assistant_at(app: &mut App, servers: &[&Server]) -> Client {
    let desk = app.desk.clone();

    app.cx.update(|cx| {
        desk.update(cx, |desk, cx| {
            for server in servers {
                desk.allow_an_assistant(&server.address(), Allowed::Asking, cx);
            }

            desk.let_an_assistant_in(true, cx);
        });
    });

    let client = Client::knock(|visitor| {
        app.cx.update(|cx| {
            TheWindow::assistant(cx).update(cx, |assistant, cx| assistant.welcome(visitor, cx));
        });
    });

    assert_eq!(client.heard.recv().unwrap(), "welcome");
    client
}

#[gpui::test]
fn an_assistant_that_finds_the_window_closed_is_refused_and_it_is_told_once(
    cx: &mut TestAppContext,
) {
    let desktop = PretendDesktop::with_a_tray();
    let first = Server::equipped("printing");
    let second = Server::equipped("printing");
    let about_the_second = json!({"printer": "Printer 1"});

    let mut app = App::open(cx, &desktop, &[&first, &second], TOLD_ALREADY);

    app.until_the_tray_says(&desktop, "Printer 1: Printing");
    app.close_the_window();

    let mut client = an_assistant_at(&mut app, &[&first, &second]);

    for _ in 0..2 {
        client.ask("pause_print", &about_the_second);

        let refused = answer(&mut app, &client)["reply"].clone();

        assert_eq!(refused["is_refusal"], true);
        assert!(
            refused["words"]
                .as_str()
                .unwrap()
                .contains("window is closed")
        );
    }

    client.ask("get_printer_state", &about_the_second);

    assert_eq!(
        answer(&mut app, &client)["reply"]["data"]["printer"],
        "Printer 1"
    );

    let notice = app.the_only_notice(&desktop);

    assert_eq!(notice.title, "An assistant wanted to ask you something");
    assert!(notice.body.contains("Printer 1"));

    desktop.presses_the_notice(notice.id);
    app.until("the window is back", |app| app.cx.windows().len() == 1);

    assert_eq!(app.shown(), Some(first.address()));
    assert_eq!(first.heard("printer.print.pause"), 0);
    assert_eq!(second.heard("printer.print.pause"), 0);
}

#[gpui::test]
fn closing_the_window_withdraws_the_question_and_tells_it(cx: &mut TestAppContext) {
    let desktop = PretendDesktop::with_a_tray();
    let first = Server::equipped("printing");
    let second = Server::equipped("printing");

    let mut app = App::open(cx, &desktop, &[&first, &second], TOLD_ALREADY);

    app.until_the_tray_says(&desktop, "Printer 1: Printing");

    let mut client = an_assistant_at(&mut app, &[&first, &second]);

    client.ask("pause_print", &json!({"printer": "Printer 1"}));
    app.until("the question is open", |app| {
        app.cx
            .read(|cx| TheWindow::assistant(cx).read(cx).asking().is_some())
    });
    app.close_the_window();

    let refused = answer(&mut app, &client)["reply"].clone();
    let notice = app.the_only_notice(&desktop);

    assert_eq!(refused["is_refusal"], true);
    assert!(
        refused["words"]
            .as_str()
            .unwrap()
            .contains("window was closed")
    );

    desktop.presses_the_notice(notice.id);
    app.until("the window is back", |app| app.cx.windows().len() == 1);

    let is_asked = app
        .cx
        .read(|cx| TheWindow::assistant(cx).read(cx).asking().is_some());

    assert!(!is_asked);
    assert_eq!(second.heard("printer.print.pause"), 0);
}
