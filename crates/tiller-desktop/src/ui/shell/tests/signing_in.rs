use std::path::Path;

use super::{
    server::{KEY, PASS, PASSWORD},
    *,
};
use crate::vault::pretend::Mood;

const LOGINS: &str = "access.login";
const RENEWALS: &str = "access.refresh_jwt";
const LOGOUTS: &str = "access.logout";
pub(super) const WAYS: [Way; 2] = [Way::ApiKey, Way::User];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Way {
    ApiKey,
    User,
}

impl Way {
    fn secret(self) -> &'static str {
        match self {
            Self::ApiKey => KEY,
            Self::User => PASS,
        }
    }
}

impl Bench {
    fn asked_for_a_key(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::open(cx, &[]);

        bench.window.simulate_input(&server.address().to_string());
        bench.press("enter");
        bench.until("a key is asked for", |bench| bench.shows("setback"));
        bench
    }

    pub(super) fn signed_in(cx: &mut TestAppContext, server: &Server, way: Way) -> Self {
        let mut bench = Self::asked_for_a_key(cx, server);

        bench.show_a_key(way);
        bench.is_followed();
        bench
    }

    fn show_a_key(&mut self, way: Way) {
        match way {
            Way::ApiKey => self.window.simulate_input(KEY),

            Way::User => {
                self.click("User");
                self.click("User name");
                self.window.simulate_input("anna");
                self.click("Password");
                self.window.simulate_input(PASSWORD);
            }
        }

        self.press("enter");
    }

    fn is_followed(&mut self) {
        self.until("the printer is followed", |bench| {
            bench.phase() == Some(Phase::Live)
        });
    }

    fn is_refused(&mut self) {
        self.until("the banner offers signing in", |bench| {
            bench.phase() == Some(Phase::Refused) && bench.shows("Sign in")
        });
    }

    pub(super) fn notices(&self) -> Vec<String> {
        self.window.read(|cx| {
            let overlays = self.shell.read(cx).overlays.read(cx);

            overlays
                .told()
                .into_iter()
                .map(|(title, _)| title)
                .collect()
        })
    }

    fn files_with(&self, secret: &str) -> usize {
        self.saved();
        files_with(self.folder.path(), secret)
    }
}

fn files_with(folder: &Path, secret: &str) -> usize {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .map(|path| {
            if path.is_dir() {
                files_with(&path, secret)
            } else {
                let holds_it = String::from_utf8_lossy(&fs::read(path).unwrap()).contains(secret);

                usize::from(holds_it)
            }
        })
        .sum()
}

#[gpui::test]
fn a_printer_that_asks_for_a_key_is_followed_without_a_question_after_a_restart(
    cx: &mut TestAppContext,
) {
    for way in WAYS {
        let server = Server::that_forces_logins();
        let mut bench = Bench::signed_in(cx, &server, way);

        assert_eq!(bench.printers(), ["shed"]);
        assert!(!bench.shows("banner"));
        assert!(bench.vault.holds(way.secret()));
        assert!(!bench.vault.holds(PASSWORD));

        for secret in [KEY, PASS, PASSWORD] {
            assert_eq!(bench.files_with(secret), 0, "{way:?}");
        }

        assert_eq!(bench.files_with("has_key = true"), 1);

        let logins = server.heard(LOGINS);
        let mut bench = bench.restart();

        bench.is_followed();

        assert!(!bench.shows("banner"));
        assert!(!bench.shows("dialog"));
        assert_eq!(server.heard(LOGINS), logins);
        assert_eq!(bench.notices(), [] as [String; 0]);
    }
}

#[gpui::test]
fn a_sign_in_that_ended_is_asked_for_again_once_and_loses_no_printer(cx: &mut TestAppContext) {
    let server = Server::that_forces_logins();
    let bench = Bench::signed_in(cx, &server, Way::User);

    server.sign_everybody_out();

    let renewals = server.heard(RENEWALS);
    let mut bench = bench.restart();

    bench.is_refused();
    thread::sleep(Duration::from_millis(300));
    bench.settle();

    assert_eq!(server.heard(RENEWALS), renewals + 1);
    assert_eq!(bench.printers(), ["shed"]);
    assert!(bench.shows("emergency-stop"));

    bench.click("Sign in");
    bench.show_a_key(Way::User);
    bench.is_followed();

    let mut bench = bench.restart();

    bench.is_followed();
}

#[gpui::test]
fn a_key_that_is_not_accepted_is_told_and_can_be_typed_again(cx: &mut TestAppContext) {
    let server = Server::that_forces_logins();
    let mut bench = Bench::asked_for_a_key(cx, &server);

    bench.press("enter");

    assert!(!bench.shows("setback"));

    bench.window.simulate_input("wrong");

    let tries = server.heard("server.connection.identify");

    bench.press("enter");
    bench.until("the refusal is told", |bench| bench.shows("setback"));

    assert_eq!(server.heard("server.connection.identify"), tries + 2);
    assert_eq!(bench.printers(), [] as [String; 0]);
    assert_eq!(bench.vault.times_asked(), 0);

    bench.press("backspace backspace backspace backspace backspace");
    bench.show_a_key(Way::ApiKey);
    bench.is_followed();
}

#[gpui::test]
fn a_key_typed_for_one_address_is_never_shown_to_another(cx: &mut TestAppContext) {
    let server = Server::that_forces_logins();
    let another = Server::that_forces_logins();
    let mut bench = Bench::asked_for_a_key(cx, &server);

    bench.window.simulate_input(KEY);
    bench.click("Address");
    bench.press(if cfg!(target_os = "macos") {
        "cmd-a"
    } else {
        "ctrl-a"
    });
    bench.window.simulate_input(&another.address().to_string());

    assert!(!bench.shows("API key"));

    bench.press("enter");
    bench.until("a key is asked for", |bench| bench.shows("setback"));

    assert_eq!(bench.phase(), None);

    bench.press("enter");

    assert!(!bench.shows("setback"));
    assert_eq!(bench.phase(), None);
}

#[gpui::test]
fn a_store_that_stays_locked_leaves_the_key_in_use_until_the_app_closes(cx: &mut TestAppContext) {
    let mut server = Server::that_forces_logins();

    let mut bench = Bench::asked_for_a_key(cx, &server);

    bench.vault.behave(Mood::Locked);
    bench.show_a_key(Way::ApiKey);
    bench.is_followed();

    let notices = bench.notices();

    assert_eq!(notices.len(), 1);
    assert!(
        notices[0].contains("asks for it again after a restart"),
        "{notices:?}"
    );
    assert_eq!(bench.files_with(KEY), 0);
    assert_eq!(bench.files_with("has_key"), 0);

    server.go_away();
    bench.until("the printer is lost", |bench| {
        bench.phase() == Some(Phase::Offline)
    });
    server.come_back();
    bench.is_followed();

    let mut bench = bench.restart();

    bench.is_refused();

    assert_eq!(bench.printers(), ["shed"]);
}

#[gpui::test]
fn a_store_that_cannot_be_opened_is_told_and_asked_again_on_a_press(cx: &mut TestAppContext) {
    let server = Server::that_forces_logins();
    let bench = Bench::signed_in(cx, &server, Way::ApiKey);

    bench.vault.behave(Mood::Locked);

    let mut bench = bench.restart();

    bench.until("the store is given up", |bench| bench.shows("Look again"));
    bench.vault.behave(Mood::Willing);
    bench.click("Look again");
    bench.is_followed();
}

#[gpui::test]
fn a_store_that_does_not_answer_holds_up_neither_the_stop_nor_another_printer(
    cx: &mut TestAppContext,
) {
    let locked = Server::that_forces_logins();
    let open = Server::start("ready", "standby");
    let mut bench = Bench::open(cx, &[&open]);

    bench.is_followed();
    bench.click("Printers");
    bench.click("Add a printer");
    bench.window.simulate_input(&locked.address().to_string());
    bench.press("enter");
    bench.until("a key is asked for", |bench| bench.shows("setback"));
    bench.show_a_key(Way::ApiKey);
    bench.until("the second is followed", |bench| {
        bench.title() == "Ready · shed" && bench.phase() == Some(Phase::Live)
    });
    bench.settle();
    bench.vault.behave(Mood::Silent);

    let mut bench = bench.restart();

    let asked = bench.vault.times_asked();

    bench.until("the store is asked", |bench| {
        bench.vault.times_asked() > asked || bench.phase() == Some(Phase::Refused)
    });
    bench.click("emergency-stop");
    bench.until("the stop is heard", |_| {
        locked.heard("printer.emergency_stop") == 1
    });
    bench.click("Printers");
    bench.click("Printer 0");
    bench.until("the first is followed", |bench| {
        bench.title() == "Ready · Printer 0" && bench.phase() == Some(Phase::Live)
    });
}

#[gpui::test]
fn a_printer_that_needs_no_key_never_touches_the_store(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::live(cx, &server);

    bench.click("Printers");
    bench.click("Rename Printer 0");
    bench.window.simulate_input("X");
    bench.press("enter");

    let mut bench = bench.restart();

    bench.is_followed();
    bench.click("Printers");
    bench.click("Remove Printer 0X");
    bench.click("Remove");

    assert_eq!(bench.printers(), [] as [String; 0]);
    assert_eq!(bench.vault.times_asked(), 0);
}

#[gpui::test]
fn a_key_follows_the_printers_name_and_goes_with_the_printer(cx: &mut TestAppContext) {
    let server = Server::that_forces_logins();
    let mut bench = Bench::signed_in(cx, &server, Way::ApiKey);

    assert_eq!(bench.vault.labels(), ["tiller: shed"]);

    bench.click("Printers");
    bench.click("Rename shed");
    bench.window.simulate_input("2");
    bench.press("enter");

    assert_eq!(bench.vault.labels(), ["tiller: shed2"]);
    assert_eq!(bench.phase(), Some(Phase::Live));

    bench.click("Printers");
    bench.click("Remove shed2");
    bench.click("Remove");

    assert!(!bench.vault.holds(KEY));
}

#[gpui::test]
fn signing_out_tells_the_printer_and_forgets_the_key(cx: &mut TestAppContext) {
    for way in WAYS {
        let server = Server::that_forces_logins();
        let mut bench = Bench::signed_in(cx, &server, way);

        bench.click("Printers");
        bench.click("Sign out of shed");
        bench.click("Sign out");
        bench.is_refused();
        bench.until("the printer is told", |_| {
            server.heard(LOGOUTS) == usize::from(way == Way::User)
        });

        assert!(!bench.vault.holds(way.secret()));
        assert_eq!(bench.files_with("has_key"), 0);
        assert_eq!(bench.printers(), ["shed"]);
    }
}
