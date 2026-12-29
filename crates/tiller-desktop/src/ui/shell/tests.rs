mod arranging;
mod assistant;
mod authority;
mod background;
mod bed_mesh;
mod cameras;
mod console;
mod dashboard;
mod dropping;
mod editor;
mod files;
mod held_keys;
mod held_port;
mod history;
mod home_and_away;
mod lights;
mod lined_up;
mod machine;
mod nearby;
mod notices;
mod parts;
mod pretend_cameras;
mod pretend_host;
mod pretend_lights;
mod pretend_notices;
mod pretend_sensors;
mod pretend_setup;
mod pretend_spools;
mod pretend_updates;
mod queue;
mod recorder;
mod roads;
mod sensors;
mod server;
mod settings;
mod setup;
mod sight;
mod signing_in;
mod spools;
mod switcher;
mod timelapse;
mod updates;
mod viewer;

use std::{
    fs,
    rc::Rc,
    thread,
    time::{Duration, Instant},
};

use gpui::{
    Entity, KeyDownEvent, KeyUpEvent, Keystroke, Modifiers, TestAppContext,
    TestBackgroundExecutorExt as _, VisualTestContext, size,
};
use serde_json::json;
use tempfile::TempDir;
use tiller_client::{Action, Homing, Page, Phase};
use tiller_link::Standing;

use self::server::Server;
use super::*;
use crate::{
    memory::Memory, preferences::StopPress, test_folder, ui::prepare, vault::pretend::Pretend,
};

const PATIENCE: Duration = Duration::from_secs(5);
const ROUNDS_WITHOUT_A_QUESTION: usize = 3;
const BETWEEN_LOOKS: Duration = Duration::from_millis(2);
const FRAMES_UNTIL_STILL: usize = 3;
const REPEATS: usize = 20;
const LONG_ENOUGH_TO_SAVE: Duration = Duration::from_secs(1);
const WELL_AFTER_A_RELEASE: Duration = Duration::from_millis(100);

struct Bench {
    shell: Entity<Shell>,
    window: VisualTestContext,
    folder: Rc<TempDir>,
    vault: Pretend,
}

impl Bench {
    fn open(cx: &mut TestAppContext, servers: &[&Server]) -> Self {
        let folder = test_folder::that_outlives_the_app(cx);
        let file = folder.path().join("desktop.toml");

        if !servers.is_empty() {
            let printers = servers.iter().enumerate().map(|(index, server)| {
                format!(
                    "[[printers]]\nname = \"Printer {index}\"\naddress = \"{}\"\n",
                    server.address()
                )
            });

            fs::write(
                &file,
                format!("version = 1\n{}", printers.collect::<String>()),
            )
            .unwrap();
        }

        cx.executor().allow_parking();
        cx.update(prepare);

        Self::start(cx, folder, Pretend::default())
    }

    fn start(cx: &mut TestAppContext, folder: Rc<TempDir>, vault: Pretend) -> Self {
        Self::start_showing(cx, folder, vault, Shown::Page(Page::Dashboard))
    }

    fn start_showing(
        cx: &mut TestAppContext,
        folder: Rc<TempDir>,
        vault: Pretend,
        shown: Shown,
    ) -> Self {
        let memory = Memory::open(Ok(folder.path().join("desktop.toml")));

        let desk = cx.update(|cx| cx.new(|cx| Desk::new(memory, Rc::new(vault.clone()), cx)));
        let (shell, window) = cx.add_window_view(|window, cx| {
            let assistant = cx.new(|cx| Assistant::new(desk.clone(), cx));

            Shell::new(desk, assistant, shown, window, cx)
        });

        window.simulate_resize(size(px(1280.0), px(800.0)));

        Self {
            shell,
            window,
            folder,
            vault,
        }
    }

    fn restart(self) -> Self {
        self.saved();

        let Self {
            shell,
            mut window,
            folder,
            vault,
        } = self;

        let desk = window.read(|cx| shell.read(cx).desk.downgrade());

        drop(shell);
        window.update(|window, _| window.remove_window());
        window.run_until_parked();

        assert!(desk.upgrade().is_none());

        Self::start(&mut window, folder, vault)
    }

    fn live(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::open(cx, &[server]);

        bench.until("the printer is followed", |bench| {
            bench.phase() == Some(Phase::Live)
        });
        bench
    }

    fn settle(&self) {
        for _ in 0..FRAMES_UNTIL_STILL {
            self.window.run_until_parked_with_frame();
        }
    }

    fn until(&mut self, what: &str, holds: impl Fn(&mut Self) -> bool) {
        self.until_within(PATIENCE, what, holds);
    }

    fn until_within(&mut self, patience: Duration, what: &str, holds: impl Fn(&mut Self) -> bool) {
        let given_up_at = Instant::now() + patience;

        loop {
            self.settle();

            if holds(self) {
                return;
            }

            assert!(Instant::now() < given_up_at, "never happened: {what}");

            thread::sleep(BETWEEN_LOOKS);
        }
    }

    fn shows(&mut self, selector: &'static str) -> bool {
        self.settle();
        self.window.debug_bounds(selector).is_some()
    }

    fn click(&mut self, selector: &'static str) {
        self.until(&format!("{selector:?} is on the screen"), |bench| {
            bench.click_if_still_shown(selector)
        });
    }

    fn click_if_still_shown(&mut self, selector: &'static str) -> bool {
        self.settle();

        let Some(bounds) = self.window.debug_bounds(selector) else {
            return false;
        };

        self.window
            .simulate_click(bounds.center(), Modifiers::default());
        self.settle();
        true
    }

    fn press(&mut self, keys: &'static str) {
        self.window.simulate_keystrokes(keys);

        for keys in keys.split_whitespace() {
            self.window.simulate_event(KeyUpEvent {
                keystroke: Keystroke::parse(keys).unwrap(),
            });
        }

        self.settle();
    }

    fn key_down(&mut self, keys: &'static str, is_held: bool) {
        self.window.simulate_event(KeyDownEvent {
            keystroke: Keystroke::parse(keys).unwrap(),
            is_held,
            prefer_character_input: false,
        });
    }

    fn key_up(&mut self, keys: &'static str) {
        self.window.simulate_event(KeyUpEvent {
            keystroke: Keystroke::parse(keys).unwrap(),
        });
    }

    fn waits(&mut self, time: Duration) {
        self.window.executor().advance_clock(time);
        self.settle();
    }

    fn hears_no_more_stops_than(&mut self, server: &Server, expected: usize) {
        let marker = server.heard("printer.print.pause") + 1;

        self.until("the stops are heard", |_| {
            server.heard("printer.emergency_stop") >= expected
        });
        self.ask(&Action::Pause);
        self.until("what was pressed after them is heard", |_| {
            server.heard("printer.print.pause") == marker
        });

        assert_eq!(server.heard("printer.emergency_stop"), expected);
    }

    fn ask(&mut self, action: &Action) {
        let shell = self.shell.clone();

        self.window.update(|window, cx| {
            let controls = shell.read(cx).controls().unwrap();

            controls.press(action, |_, _| {}, window, cx);
        });
        self.settle();
    }

    fn connection(&self) -> Option<Entity<Connection>> {
        self.window
            .read(|cx| self.shell.read(cx).desk.read(cx).connection().cloned())
    }

    fn phase(&self) -> Option<Phase> {
        let connection = self.connection()?;

        Some(
            self.window
                .read(|cx| connection.read(cx).read(tiller_client::Session::phase)),
        )
    }

    fn nozzle(&self) -> Option<f64> {
        let connection = self.connection()?;

        self.window.read(|cx| {
            connection.read(cx).read(|session| {
                let known = session.known().printer;

                known.heater("extruder").map(|heater| heater.temperature)
            })
        })
    }

    fn is_old(&self) -> bool {
        let connection = self.connection().unwrap();

        self.window.read(|cx| {
            connection
                .read(cx)
                .read(|session| session.known().old_since.is_some())
        })
    }

    fn printers(&self) -> Vec<String> {
        self.window.read(|cx| {
            let desk = self.shell.read(cx).desk.read(cx);

            desk.printers()
                .iter()
                .map(|printer| printer.name.clone())
                .collect()
        })
    }

    fn question(&self) -> Option<String> {
        self.window
            .read(|cx| self.shell.read(cx).overlays.read(cx).question())
    }

    fn warm_the_nozzle(&mut self, server: &Server, celsius: f64) {
        server.report(&json!({"extruder": {"temperature": celsius}}));
        self.until("the nozzle warms", |bench| bench.nozzle() == Some(celsius));
        self.settle();
    }

    fn until_nothing_is_asked_any_more(&mut self, server: &Server) {
        let mut quiet_rounds = 0;
        let mut celsius = 0.0;

        while quiet_rounds < ROUNDS_WITHOUT_A_QUESTION {
            let asked = server.heard_in_all();

            celsius += 0.5;
            self.warm_the_nozzle(server, celsius);
            quiet_rounds = if server.heard_in_all() == asked {
                quiet_rounds + 1
            } else {
                0
            };
        }
    }

    fn title(&mut self) -> String {
        self.settle();
        self.window.read(|cx| self.shell.read(cx).title.clone())
    }

    fn saved(&self) -> String {
        self.window.executor().advance_clock(LONG_ENOUGH_TO_SAVE);
        self.settle();

        fs::read_to_string(self.folder.path().join("desktop.toml")).unwrap_or_default()
    }

    fn focus_is_in_the_dialog(&mut self) -> bool {
        let shell = self.shell.clone();

        self.window.update(|window, cx| {
            let overlays = shell.read(cx).overlays.read(cx);

            overlays.holds_focus(window, cx)
        })
    }

    fn focus_is_in_the_header(&mut self) -> bool {
        let shell = self.shell.clone();

        self.window.update(|window, cx| {
            let following = shell.read(cx).following.as_ref().unwrap();
            let header = following.header.read(cx);
            let face = following.face.read(cx);

            header.focus.contains_focused(window, cx) || face.focus.contains_focused(window, cx)
        })
    }
}

#[gpui::test]
fn the_first_start_asks_for_the_address_and_remembers_the_printer(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::open(cx, &[]);

    assert!(bench.shows("Address"));
    assert!(!bench.shows("emergency-stop"));

    bench.window.simulate_input(&server.address().to_string());
    bench.press("enter");
    bench.until("the printer is followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });

    assert_eq!(bench.printers(), ["shed"]);
    assert_eq!(bench.title(), "Ready · shed");
    assert!(bench.shows("emergency-stop"));
    assert!(!bench.shows("Address"));

    let saved = bench.saved();

    assert!(saved.contains("name = \"shed\""), "{saved}");
    assert!(saved.contains(&server.address().to_string()), "{saved}");
}

#[gpui::test]
fn an_address_mistyped_or_already_known_adds_nothing(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::live(cx, &server);

    for typed in ["a b", &server.address().to_string()] {
        bench.click("Printers");
        bench.click("Add a printer");
        bench.window.simulate_input(typed);
        bench.press("enter");

        assert!(bench.shows("dialog"), "{typed}");
        assert!(!bench.shows("setback"), "{typed}");

        bench.press("escape");

        assert!(!bench.shows("dialog"), "{typed}");
    }

    assert_eq!(bench.printers(), ["Printer 0"]);
}

#[gpui::test]
fn a_printer_that_does_not_answer_can_be_added_all_the_same(cx: &mut TestAppContext) {
    let mut server = Server::start("ready", "standby");
    let mut bench = Bench::open(cx, &[]);

    server.go_away();
    bench.window.simulate_input(&server.address().to_string());
    bench.press("enter");
    bench.until("the refusal is told", |bench| bench.shows("setback"));

    assert_eq!(bench.printers(), [] as [std::string::String; 0]);

    bench.click("Add it anyway");

    assert_eq!(bench.printers(), ["127.0.0.1"]);

    server.come_back();
    bench.until("the printer is followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });
}

#[gpui::test]
fn printers_are_switched_renamed_and_removed(cx: &mut TestAppContext) {
    let first = Server::start("ready", "standby");
    let second = Server::start("ready", "printing");

    let mut bench = Bench::open(cx, &[&first, &second]);

    bench.until("the first is followed", |bench| {
        bench.title() == "Ready · Printer 0"
    });
    bench.click("Printers");
    bench.click("Printer 1");
    bench.until("the second is followed", |bench| {
        bench.title().ends_with("Printer 1") && bench.phase() == Some(Phase::Live)
    });

    bench.click("Printers");
    bench.click("Rename Printer 1");
    bench.press(if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    });
    bench.window.simulate_input("Voron");
    bench.press("enter");

    assert_eq!(bench.printers(), ["Printer 0", "Voron"]);
    assert!(bench.title().ends_with("Voron"));

    bench.click("Printers");
    bench.click("Remove Voron");
    bench.click("Keep it");

    assert_eq!(bench.printers(), ["Printer 0", "Voron"]);

    bench.click("Printers");
    bench.click("Remove Voron");
    bench.click("Remove");

    assert_eq!(bench.printers(), ["Printer 0"]);

    bench.until("the first is followed again", |bench| {
        bench.title() == "Ready · Printer 0"
    });
}

#[gpui::test]
fn every_state_is_told_in_words_and_offers_what_helps(cx: &mut TestAppContext) {
    let states: [(&str, &str, &str, bool, &[&str]); 6] = [
        ("ready", "standby", "Ready", false, &[]),
        ("ready", "printing", "Printing", false, &[]),
        ("ready", "paused", "Paused", false, &[]),
        ("startup", "standby", "Klipper is starting", true, &[]),
        (
            "shutdown",
            "standby",
            "Klipper has shut down",
            true,
            &["Restart firmware", "Restart Klipper"],
        ),
        (
            "error",
            "standby",
            "Klipper reports an error",
            true,
            &["Restart Klipper", "Restart firmware"],
        ),
    ];

    for (klippy, job, headline, is_trouble, remedies) in states {
        let server = Server::start(klippy, job);
        let mut bench = Bench::open(cx, &[&server]);

        bench.until(headline, |bench| bench.title().contains(headline));

        assert_eq!(bench.shows("banner"), is_trouble, "{headline}");
        assert!(bench.shows("emergency-stop"), "{headline}");

        for remedy in ["Restart firmware", "Restart Klipper"] {
            assert_eq!(
                bench.shows(remedy),
                remedies.contains(&remedy),
                "{headline}: {remedy}"
            );
        }
    }
}

#[gpui::test]
fn a_server_that_restarts_is_followed_again_and_meanwhile_the_last_known_is_old(
    cx: &mut TestAppContext,
) {
    let mut server = Server::start("ready", "printing");

    let mut bench = Bench::live(cx, &server);

    server.report(&json!({"extruder": {"temperature": 205.0}}));
    bench.until("the nozzle is hot", |bench| bench.nozzle() == Some(205.0));

    server.go_away();
    bench.until("the server is missed", |bench| {
        let connection = bench.connection().unwrap();

        bench
            .window
            .read(|cx| matches!(connection.read(cx).standing(), Standing::Waiting { .. }))
    });

    assert!(bench.is_old());
    assert_eq!(bench.nozzle(), Some(205.0));
    assert!(bench.shows("banner"));

    bench.click("emergency-stop");
    bench.until("another try is offered", |bench| bench.shows("Try now"));
    server.come_back();

    let _not_if_the_app_was_quicker = bench.click_if_still_shown("Try now");

    bench.until("the printer is followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });

    assert!(!bench.is_old());
    assert_eq!(bench.nozzle(), Some(20.0));
    assert!(!bench.shows("banner"));
    assert_eq!(server.heard("printer.emergency_stop"), 0);
}

#[gpui::test]
fn a_dangerous_press_is_sent_only_after_a_yes(cx: &mut TestAppContext) {
    let server = Server::start("shutdown", "standby");
    let mut bench = Bench::open(cx, &[&server]);

    bench.until("the restart is offered", |bench| {
        bench.shows("Restart Klipper")
    });

    for refusing in ["escape", "enter"] {
        bench.click("Restart Klipper");

        assert!(bench.shows("dialog"));

        bench.press(refusing);

        assert!(!bench.shows("dialog"), "{refusing}");
    }

    assert_eq!(server.heard("printer.restart"), 0);

    bench.click("Restart Klipper");
    bench.click("Restart");
    bench.until("the restart is sent", |_| {
        server.heard("printer.restart") == 1
    });

    assert!(!bench.shows("dialog"));
}

#[gpui::test]
fn a_question_that_no_longer_fits_is_asked_again(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    bench.click("files");
    bench.ask(&Action::Cancel);
    server.report(&json!({"print_stats": {"filename": "bracket.gcode"}}));

    let connection = bench.connection().unwrap();

    bench.until("another file is printed", |bench| {
        bench.window.read(|cx| {
            connection
                .read(cx)
                .read(|session| session.printer().job().name() == "bracket.gcode")
        })
    });
    bench.click("Cancel print");

    assert!(bench.shows("dialog"));
    assert_eq!(server.heard("printer.print.cancel"), 0);

    bench.click("Cancel print");
    bench.until("the print is cancelled", |_| {
        server.heard("printer.print.cancel") == 1
    });
}

#[gpui::test]
fn one_press_stops_the_printer_from_any_page_and_from_behind_a_dialog(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);
    let mut sent = 0;

    for page in Page::ALL.into_iter().filter(|page| *page != Page::Lights) {
        bench.click(page.slug());
        bench.click("emergency-stop");
        sent += 1;
        bench.until("the stop is heard", |_| {
            server.heard("printer.emergency_stop") == sent
        });
    }

    for keys in ["shift-escape", "tab shift-escape"] {
        bench.press(keys);
        sent += 1;
        bench.until("the keys are heard", |_| {
            server.heard("printer.emergency_stop") == sent
        });
    }

    bench.ask(&Action::Cancel);
    bench.click("emergency-stop");
    bench.press("shift-escape");
    sent += 2;
    bench.until("the stops behind the dialog are heard", |_| {
        server.heard("printer.emergency_stop") == sent
    });
}

#[gpui::test]
fn a_held_key_stops_the_printer_once_and_every_new_press_stops_it_again(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    bench.key_down("shift-escape", false);

    for _ in 0..REPEATS {
        bench.key_down("shift-escape", true);
    }

    bench.hears_no_more_stops_than(&server, 1);

    bench.key_up("shift-escape");
    bench.key_down("shift-escape", false);
    bench.hears_no_more_stops_than(&server, 2);
}

#[gpui::test]
fn a_press_stops_again_when_the_release_of_the_one_before_was_never_heard(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    for _ in 0..3 {
        bench.key_down("shift-escape", false);
    }

    bench.window.deactivate_window();
    bench.key_down("shift-escape", false);
    bench.hears_no_more_stops_than(&server, 4);
}

#[gpui::test]
fn the_stop_key_needs_no_focus_and_leaves_a_field_and_a_dialog_as_they_are(
    cx: &mut TestAppContext,
) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    bench.window.update(gpui::Window::blur);
    bench.key_down("shift-escape", false);
    bench.hears_no_more_stops_than(&server, 1);

    bench.click("Printers");
    bench.click("Rename Printer 0");
    bench.key_down("shift-escape", false);
    bench.key_down("shift-escape", true);

    assert!(bench.shows("dialog"));
    assert!(bench.focus_is_in_the_dialog());

    bench.until("the stop from the field is heard", |_| {
        server.heard("printer.emergency_stop") == 2
    });
}

#[gpui::test]
fn focus_stays_in_a_dialog_and_the_header_and_then_returns(cx: &mut TestAppContext) {
    let server = Server::start("ready", "printing");
    let mut bench = Bench::live(cx, &server);

    bench.press("tab");

    let before = bench.window.update(|window, cx| window.focused(cx));

    bench.ask(&Action::Cancel);

    assert!(bench.focus_is_in_the_dialog());

    let mut reached_the_header = false;

    for step in 0..30 {
        bench.press(if step < 15 { "tab" } else { "shift-tab" });

        let is_in_the_header = bench.focus_is_in_the_header();

        assert!(
            is_in_the_header || bench.focus_is_in_the_dialog(),
            "step {step}"
        );

        reached_the_header |= is_in_the_header;
    }

    bench.ask(&Action::Cancel);
    bench.press("escape");

    assert!(reached_the_header);
    assert!(!bench.shows("dialog"));
    assert!(before.is_some());
    assert_eq!(bench.window.update(|window, cx| window.focused(cx)), before);
}

#[gpui::test]
fn a_refusal_is_told_in_klippers_words_and_piles_up_as_one(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::live(cx, &server);

    server.refuse_scripts("Must home axis first");

    for _ in 0..2 {
        bench.ask(&Action::Home(Homing::All));
    }

    let shell = bench.shell.clone();

    bench.until("both refusals are told", |bench| {
        bench.window.read(|cx| {
            shell.read(cx).overlays.read(cx).told() == [("Must home axis first".to_owned(), 2)]
        })
    });

    assert!(bench.shows("toast"));

    bench.click("Dismiss");

    assert!(!bench.shows("toast"));
}

#[gpui::test]
fn a_temperature_does_not_redraw_a_page_that_shows_none(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    server.keep("gcodes/benchy.gcode", "G28");

    let mut bench = Bench::live(cx, &server);

    bench.click("files");
    bench.until("the folder is read", |bench| {
        bench.shows("file benchy.gcode")
    });
    bench.until_nothing_is_asked_any_more(&server);

    let page = bench
        .window
        .read(|cx| bench.shell.read(cx).page.clone().unwrap());
    let before = bench.window.read(|cx| page.read(cx).times_drawn);

    for celsius in [30.0, 40.0, 50.0] {
        server.report(&json!({"extruder": {"temperature": celsius}}));
        bench.until("the nozzle warms", |bench| bench.nozzle() == Some(celsius));
    }

    assert_eq!(bench.window.read(|cx| page.read(cx).times_drawn), before);

    bench.click("console");

    assert_ne!(bench.window.read(|cx| page.read(cx).times_drawn), before);
    assert!(bench.saved().contains("page = \"console\""));
}

#[gpui::test]
fn overview_keeps_stops_and_questions_with_the_named_printer(cx: &mut TestAppContext) {
    let first = Server::start("ready", "printing");
    let mut second = Server::start("ready", "standby");

    let mut bench = Bench::open(cx, &[&first, &second]);

    bench.until("the first is followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });
    bench.ask(&Action::Cancel);

    assert!(bench.question().unwrap().contains("Printer 0"));

    bench.click("Printers");
    bench.click("All printers");
    bench.until("both printers are live", |bench| {
        bench.shows("Printer 0 · Printing") && bench.shows("Printer 1 · Ready")
    });

    assert!(bench.question().is_none());
    assert_eq!(second.heard("server.gcode_store"), 0);

    bench.click("Stop Printer 1");
    bench.until("only the second stops", |_| {
        second.heard("printer.emergency_stop") == 1
    });

    assert_eq!(first.heard("printer.emergency_stop"), 0);

    second.go_away();
    first.report(&json!({"pause_resume":{"is_paused":true}}));
    bench.until("one is gone and the other is paused", |bench| {
        bench.shows("Printer 0 · Paused") && bench.shows("Printer 1 · Not connected")
    });
    bench.press("shift-escape");
    bench.until("the shortcut stays with the open printer", |_| {
        first.heard("printer.emergency_stop") == 1
    });
    bench.click("Open Printer 1");
    second.come_back();
    bench.until("the second printer is open", |bench| {
        bench.title() == "Ready · Printer 1"
    });

    assert_eq!(second.heard("printer.print.cancel"), 0);
    assert_eq!(first.heard("printer.print.cancel"), 0);
}

#[gpui::test]
fn a_stop_that_asks_first_names_the_printer_of_its_tile_and_stops_no_other(
    cx: &mut TestAppContext,
) {
    let first = Server::start("ready", "printing");
    let second = Server::start("ready", "standby");

    let mut bench = Bench::open(cx, &[&first, &second]);

    let desk = bench
        .shell
        .read_with(&bench.window, |shell, _| shell.desk.clone());

    desk.update(&mut bench.window, |desk, cx| {
        desk.change_the_stop_press(StopPress::AskFirst, cx);
    });
    bench.click("Printers");
    bench.click("All printers");
    bench.until("both printers are live", |bench| {
        bench.shows("Printer 0 · Printing") && bench.shows("Printer 1 · Ready")
    });
    bench.click("Stop Printer 1");

    assert_eq!(bench.question().as_deref(), Some("Stop Printer 1?"));
    assert_eq!(second.heard("printer.emergency_stop"), 0);

    bench.click("Stop");
    bench.until("only the second stops", |_| {
        second.heard("printer.emergency_stop") == 1
    });

    assert_eq!(first.heard("printer.emergency_stop"), 0);
}

#[gpui::test]
fn switching_printers_leaves_a_pending_call_and_a_question_with_the_first(cx: &mut TestAppContext) {
    let first = Server::start("ready", "printing");
    let second = Server::start("ready", "printing");

    let mut bench = Bench::open(cx, &[&first, &second]);

    bench.until("the first is followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });
    bench.ask(&Action::Cancel);

    assert!(bench.question().unwrap().contains("Printer 0"));

    let connection = bench.connection().unwrap();
    let shell = bench.shell.clone();

    let _pending = bench.window.update(|_, cx| {
        let desk = shell.read(cx).desk.clone();
        let pending = connection
            .update(cx, |printer, cx| {
                printer.press_and_listen(&Action::Pause, None, cx)
            })
            .unwrap();

        desk.update(cx, |desk, cx| desk.show(second.address(), cx));
        pending
    });

    bench.until(
        "the second printer is open and the first has heard the pause",
        |bench| {
            bench.title().ends_with("Printing · Printer 1")
                && first.heard("printer.print.pause") == 1
        },
    );

    assert!(bench.question().is_none());
    assert_eq!(second.heard("printer.print.pause"), 0);
    assert_eq!(second.heard("printer.print.cancel"), 0);
    assert_eq!(first.heard("printer.print.cancel"), 0);
}

#[gpui::test]
fn leaving_the_overview_closes_only_the_extra_connections(cx: &mut TestAppContext) {
    let first = Server::start("ready", "standby");
    let second = Server::that_forces_logins();

    let mut bench = Bench::open(cx, &[&first, &second]);

    bench.until("the first is followed", |bench| {
        bench.phase() == Some(Phase::Live)
    });
    bench.click("Printers");
    bench.click("All printers");
    bench.until("the other printer asks to sign in", |bench| {
        bench.shows("Printer 1 · The printer asks for a key")
    });

    assert_eq!(first.connections(), 1);
    assert_eq!(second.connections(), 1);

    bench.click("Open Printer 0");
    bench.until("the other socket closes", |_| second.connections() == 0);

    assert_eq!(first.connections(), 1);
    assert_eq!(first.heard("server.connection.identify"), 1);
}
