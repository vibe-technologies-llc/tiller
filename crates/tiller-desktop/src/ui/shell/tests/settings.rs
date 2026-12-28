use gpui::{Entity, TestAppContext, px, size};
use serde_json::{Value, json};
use tiller_client::{Clock, Degrees, Page, Session, ShownThemes};
use tiller_theme::{Colour, Theme, Token, default_theme};

use super::{
    Bench,
    server::{KEY, PASS, PASSWORD, RENEWED_KEY, Server},
    signing_in::Way,
};
use crate::{
    preferences::Scrollbars,
    ui::{
        pages::{Settings, SettingsDrawn},
        skin::{Skin, paint},
    },
};

const OURS: &str = "tiller_settings";
const HEATS: &str = "SET_HEATER_TEMPERATURE HEATER=extruder TARGET=210";
const POST: &str = "server.database.post_item";
const NORD: u32 = 0x0088_c0d0;

impl Bench {
    fn at_the_settings(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench.open_the_settings();
        bench
    }

    fn open_the_settings(&mut self) {
        self.click(Page::Settings.slug());
        self.window.simulate_resize(size(px(1280.0), px(2600.0)));
        self.until("the settings are read", |bench| {
            bench.shown().refused.is_none()
        });
    }

    fn submit_user_form(&mut self, button: &'static str, first: &str) {
        self.click(button);
        self.window.simulate_input(first);
        self.click("New password");
        self.window.simulate_input("replacement");
        self.click("Repeat new password");
        self.window.simulate_input("replacement");
        self.press("enter");
    }

    fn settings(&self) -> Entity<Settings> {
        self.window.read(|cx| {
            let page = self.shell.read(cx).page.clone().unwrap();

            page.read(cx).settings().unwrap().clone()
        })
    }

    fn shown(&self) -> ShownThemes {
        let settings = self.settings();

        self.window
            .read(|cx| settings.read(cx).themes().read(cx).shown().clone())
    }

    fn settings_drawn(&self) -> SettingsDrawn {
        let settings = self.settings();

        self.settle();
        self.window.read(|cx| settings.read(cx).draws(cx))
    }

    fn wears(&self, accent: u32) -> bool {
        self.window
            .read(|cx| Skin::of(cx).accent == paint(Colour::hex(accent)))
    }

    fn degrees(&self) -> Degrees {
        let connection = self.connection().unwrap();

        self.window
            .read(|cx| connection.read(cx).read(Session::units).degrees)
    }

    fn import(&mut self, file: &str) {
        let themes = {
            let settings = self.settings();

            self.window.read(|cx| settings.read(cx).themes().clone())
        };

        self.window
            .update(|_, cx| themes.update(cx, |themes, cx| themes.take_in(file.as_bytes(), cx)));
        self.settle();
    }

    pub(super) fn another_app_wants_twelve_hours(&mut self, server: &Server) {
        server.keep_in(OURS, json!({"units": {"clock": "12"}}));
        self.look_again();
        self.until("the clock is known", |bench| {
            let connection = bench.connection().unwrap();

            bench
                .window
                .read(|cx| connection.read(cx).read(Session::units).clock == Clock::TwelveHours)
        });
        self.settle();
    }

    fn leave_the_window_and_come_back(&mut self) {
        self.window.deactivate_window();
        self.window.update(|window, _| window.activate_window());
        self.settle();
    }

    pub(super) fn look_again(&mut self) {
        let connection = self.connection().unwrap();

        self.window.read(|cx| connection.read(cx).check_now());
        self.settle();
    }
}

fn nord() -> Theme {
    let mut theme = Theme {
        name: "Nord".to_owned(),
        ..default_theme()
    };

    theme.palette.paint(Token::Accent, Colour::hex(NORD));
    theme
}

fn started(kept: Value) -> Server {
    let server = Server::start("ready", "standby");

    server.keep_in(OURS, kept);
    server
}

#[gpui::test]
fn a_theme_kept_by_another_app_is_offered_here_and_worn_once_it_is_the_printers(
    cx: &mut TestAppContext,
) {
    let server = started(json!({}));
    let mut bench = Bench::at_the_settings(cx, &server);

    assert!(!bench.shows("theme nord"));

    server.keep_in(OURS, json!({"themes": {"nord": nord()}}));
    bench.until("it is offered", |bench| {
        bench.look_again();
        bench.shows("theme nord")
    });

    assert!(!bench.wears(NORD));

    bench.click("theme nord");
    bench.until("it is worn", |bench| bench.wears(NORD));

    assert_eq!(server.kept_in(OURS)["theme"], "nord");

    let mut bench = bench.restart();

    assert!(bench.wears(NORD));

    server.keep_in(OURS, json!({"theme": "fjord"}));
    bench.until("what the next app picked is worn", |bench| {
        bench.look_again();
        !bench.wears(NORD)
    });
}

#[gpui::test]
fn a_theme_of_this_computer_alone_is_kept_here_and_sent_nowhere(cx: &mut TestAppContext) {
    let server = started(json!({"themes": {"nord": nord()}}));
    let mut bench = Bench::at_the_settings(cx, &server);

    bench.click("This device shows Its own");
    bench.click("theme nord");

    assert!(bench.wears(NORD));
    assert_eq!(server.heard(POST), 0);
    assert!(bench.saved().contains("shows = \"one\""));

    server.keep_in(OURS, json!({}));

    let mut bench = bench.restart();

    bench.open_the_settings();

    assert!(bench.wears(NORD));
    assert!(bench.shows("theme nord"));
}

#[gpui::test]
fn a_file_is_taken_in_as_a_theme_or_told_why_not(cx: &mut TestAppContext) {
    let server = started(json!({}));
    let mut bench = Bench::at_the_settings(cx, &server);

    bench.import("<html>");

    assert!(bench.shows("toast"));
    assert_eq!(server.heard(POST), 0);

    bench.import(&nord().to_toml().unwrap());
    bench.until("it is offered", |bench| bench.shows("theme nord"));

    assert_eq!(server.kept_in(OURS)["themes"]["nord"], json!(nord()));
}

#[gpui::test]
fn a_theme_like_another_is_made_in_a_dialog_and_deleted_after_a_question(cx: &mut TestAppContext) {
    let server = started(json!({}));
    let mut bench = Bench::at_the_settings(cx, &server);

    bench.click("More of Glacier");
    bench.click("Make one like it");

    assert_eq!(bench.question().unwrap(), "A theme of your own");

    bench.press("ctrl-a");
    bench.window.simulate_input("Mine");
    bench.press("enter");
    bench.until("it is kept", |bench| {
        bench.question().is_none() && bench.shows("theme mine")
    });
    bench.click("More of Mine");
    bench.click("Delete");

    assert!(bench.question().unwrap().contains("Mine"));

    bench.press("tab");
    bench.press("enter");
    bench.until("it is gone", |bench| !bench.shows("theme mine"));
}

#[gpui::test]
fn a_preset_typed_here_is_a_button_on_the_dashboard_that_heats(cx: &mut TestAppContext) {
    let server = started(json!({}));
    let mut bench = Bench::at_the_settings(cx, &server);

    bench.click("New preset");
    bench.window.simulate_input("PLA");
    bench.press("tab");
    bench.window.simulate_input("210");
    bench.press("enter");
    bench.until("it is kept", |bench| bench.question().is_none());

    assert_eq!(
        server.kept_in(OURS)["presets"]["pla"]["targets"],
        json!({"extruder": 210.0})
    );

    bench.click(Page::Dashboard.slug());
    bench.until("it is a button", |bench| {
        bench.shows("Set PLA: Extruder 210 °C")
    });
    bench.click("Set PLA: Extruder 210 °C");
    bench.until("it heats", |_| server.heard(HEATS) == 1);
}

#[gpui::test]
fn the_presets_of_mainsail_are_taken_over_and_stay_as_they_were(cx: &mut TestAppContext) {
    let server = started(json!({}));
    let theirs = json!({"presets": {"presets": {"1": {
        "name": "PETG", "gcode": "",
        "values": {"extruder": {"bool": true, "type": "heater", "value": 240}}
    }}}});

    server.keep_in("mainsail", theirs.clone());

    let mut bench = Bench::at_the_settings(cx, &server);

    bench.until("it is offered", |bench| {
        bench.shows("Take PETG over from Mainsail")
    });
    bench.click("Take PETG over from Mainsail");
    bench.until("it is ours", |bench| bench.shows("Change PETG"));

    assert!(!bench.shows("Take PETG over from Mainsail"));
    assert_eq!(server.kept_in("mainsail"), theirs);
}

#[gpui::test]
fn a_unit_changes_every_page_and_a_reading_that_changes_nothing_draws_nothing(
    cx: &mut TestAppContext,
) {
    let server = started(json!({"themes": {"nord": nord()}}));
    let mut bench = Bench::at_the_settings(cx, &server);

    bench.warm_the_nozzle(&server, 60.0);

    let drawn = bench.settings_drawn();

    bench.warm_the_nozzle(&server, 61.5);
    bench.look_again();

    assert_eq!(bench.settings_drawn(), drawn);

    bench.click("Temperatures °F");
    bench.until("it is the unit", |bench| {
        bench.degrees() == Degrees::Fahrenheit
    });

    assert!(bench.settings_drawn().units > drawn.units);
    assert_eq!(server.kept_in(OURS)["units"]["temperature"], "fahrenheit");

    bench.click(Page::Dashboard.slug());
    bench.click("Target of Extruder");
    bench.window.simulate_input("410");
    bench.press("enter");
    bench.until("it heats", |_| server.heard(HEATS) == 1);
}

#[gpui::test]
fn a_theme_changed_elsewhere_is_worn_when_the_window_comes_back(cx: &mut TestAppContext) {
    let server = started(json!({}));
    let mut bench = Bench::live(cx, &server);

    bench.until_nothing_is_asked_any_more(&server);
    server.keep_in(OURS, json!({"theme": "nord", "themes": {"nord": nord()}}));

    assert!(!bench.wears(NORD));

    bench.leave_the_window_and_come_back();
    bench.until("it is worn", |bench| bench.wears(NORD));
}

#[gpui::test]
fn a_theme_and_a_layout_changed_elsewhere_are_worn_at_once_when_it_is_told(
    cx: &mut TestAppContext,
) {
    let server = Server::equipped("standby");
    let mut bench = Bench::equipped(cx, &server);

    bench.until_nothing_is_asked_any_more(&server);
    server.keep_in(
        OURS,
        json!({
            "theme": "nord",
            "themes": {"nord": nord()},
            "dashboard": {"hidden": {"lights": true}}
        }),
    );

    assert!(!bench.wears(NORD));
    assert!(bench.shows("card Lights"));

    server.tells_that_the_settings_changed();
    bench.until("they are worn", |bench| {
        bench.wears(NORD) && !bench.shows("card Lights")
    });
}

#[gpui::test]
fn a_theme_being_edited_stays_as_typed_when_a_change_is_told(cx: &mut TestAppContext) {
    let server = started(json!({}));
    let mut bench = Bench::at_the_settings(cx, &server);

    bench.click("More of Glacier");
    bench.click("Make one like it");
    bench.press("ctrl-a");
    bench.window.simulate_input("Mine");

    server.keep_in(OURS, json!({"theme": "nord", "themes": {"nord": nord()}}));
    server.tells_that_the_settings_changed();
    bench.until("it is worn", |bench| bench.wears(NORD));

    assert_eq!(bench.question().unwrap(), "A theme of your own");

    bench.press("enter");
    bench.until("it is kept under the typed name", |bench| {
        bench.question().is_none() && bench.shows("theme mine")
    });

    assert!(bench.shows("theme nord"));
}

#[gpui::test]
fn escape_closes_a_dialog_after_the_stop_was_clicked_beside_it_and_never_stops_for_it(
    cx: &mut TestAppContext,
) {
    let server = started(json!({}));
    let mut bench = Bench::at_the_settings(cx, &server);

    bench.click("New preset");
    bench.click("emergency-stop");

    assert!(bench.question().is_some());

    bench.press("shift-escape");

    assert!(bench.question().is_some());

    bench.press("escape");

    assert_eq!(bench.question(), None);

    bench.press("escape");
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(server.heard("printer.emergency_stop"), 2);
}

#[gpui::test]
fn managing_users_from_settings_keeps_the_login_and_changes_only_the_chosen_account(
    cx: &mut TestAppContext,
) {
    let server = Server::that_forces_logins();
    let mut bench = Bench::signed_in(cx, &server, Way::User);

    bench.open_the_settings();
    bench.until("the users are listed", |bench| bench.shows("Remove anna"));
    bench.click("Remove anna");

    assert!(bench.question().is_none());

    for (button, first, method) in [
        ("Add user", "bob", "access.post_user"),
        ("Change password", PASSWORD, "access.user.password"),
    ] {
        bench.submit_user_form(button, first);
        bench.until("the form was submitted", |bench| {
            server.heard(method) == 1 && bench.question().is_none() && bench.shows("Remove bob")
        });
    }

    bench.click("Remove bob");

    assert_eq!(bench.question().as_deref(), Some("Remove bob?"));
    assert_eq!(server.heard("access.delete_user"), 0);

    bench.click("Remove");
    bench.until("bob is gone", |bench| !bench.shows("Remove bob"));

    assert!(bench.vault.holds(PASS));
    assert!(!bench.vault.holds("replacement"));
}

#[gpui::test]
fn managing_users_renews_only_after_a_yes_and_writes_the_vault_once(cx: &mut TestAppContext) {
    let server = Server::that_forces_logins();
    let mut bench = Bench::signed_in(cx, &server, Way::ApiKey);

    bench.until("the key is kept", |bench| bench.vault.holds(KEY));

    let before = bench.vault.times_asked();

    bench.open_the_settings();
    bench.until("the key is offered", |bench| bench.shows("Show API key"));
    bench.click("Show API key");
    bench.until("the key is shown", |bench| bench.shows("Copy API key"));
    bench.click(Page::Dashboard.slug());
    bench.open_the_settings();
    bench.until("the key is hidden again", |bench| {
        bench.shows("Show API key")
    });

    assert!(!bench.shows("Copy API key"));
    assert_eq!(bench.vault.times_asked(), before);

    bench.click("Renew API key");

    assert_eq!(bench.question().as_deref(), Some("Renew the API key?"));
    assert_eq!(server.heard("access.post_api_key"), 0);

    bench.click("Renew");
    bench.until("the new key is kept", |bench| {
        bench.vault.holds(RENEWED_KEY)
    });

    assert_eq!(server.heard("access.post_api_key"), 1);
    assert!(!bench.vault.holds(KEY));
    assert_eq!(bench.vault.times_asked(), before + 1);
}

#[gpui::test]
fn managing_users_keeps_the_fields_and_shows_the_refusal_until_corrected(cx: &mut TestAppContext) {
    let server = Server::that_forces_logins();
    let mut bench = Bench::signed_in(cx, &server, Way::User);

    bench.open_the_settings();
    bench.until("the users are listed", |bench| bench.shows("Remove anna"));

    for (button, first, method, refusal) in [
        (
            "Add user",
            "bob",
            "access.post_user",
            "User bob already exists",
        ),
        (
            "Change password",
            PASSWORD,
            "access.user.password",
            "Invalid Password",
        ),
    ] {
        server.refuse(method, refusal);
        bench.submit_user_form(button, first);
        bench.until("the form says why", |bench| bench.shows(refusal));

        assert_eq!(bench.question().as_deref(), Some(button));
        assert_eq!(server.heard(method), 1);

        server.stop_refusing();
        bench.press("enter");
        bench.until("the same fields were accepted", |bench| {
            server.heard(method) == 2 && bench.question().is_none()
        });
    }
}

#[gpui::test]
fn managing_users_keeps_the_form_open_when_the_answer_is_lost(cx: &mut TestAppContext) {
    let server = Server::that_forces_logins();
    let mut bench = Bench::signed_in(cx, &server, Way::User);

    bench.open_the_settings();
    bench.until("the users are listed", |bench| bench.shows("Remove anna"));
    server.lose_the_answer("access.post_user");
    bench.submit_user_form("Add user", "bob");
    bench.until("the form says the answer was lost", |bench| {
        bench.shows("The connection was lost before the answer came. Look at the printer before pressing again.")
    });

    assert_eq!(bench.question().as_deref(), Some("Add user"));
    assert_eq!(server.heard("access.post_user"), 1);
}

#[gpui::test]
fn the_stop_button_asks_first_once_told_to_and_the_key_still_stops_at_once(
    cx: &mut TestAppContext,
) {
    let server = started(json!({}));
    let mut bench = Bench::at_the_settings(cx, &server);

    bench.click("emergency-stop");
    bench.until("it is stopped", |_| {
        server.heard("printer.emergency_stop") >= 1
    });
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(server.heard("printer.emergency_stop"), 1);

    assert_eq!(bench.question(), None);

    bench.click("Emergency stop button Ask first");
    bench.click("emergency-stop");
    bench.click("emergency-stop");

    assert_eq!(bench.question().as_deref(), Some("Stop the printer?"));

    bench.click("Back");
    bench.until("it is stopped", |_| {
        server.heard("printer.emergency_stop") >= 1
    });
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(server.heard("printer.emergency_stop"), 1);

    assert_eq!(bench.question(), None);

    bench.click("emergency-stop");
    bench.click("Stop");
    bench.until("it is stopped", |_| {
        server.heard("printer.emergency_stop") >= 2
    });
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(server.heard("printer.emergency_stop"), 2);

    bench.press("shift-escape");
    bench.until("it is stopped", |_| {
        server.heard("printer.emergency_stop") >= 3
    });
    bench.until_nothing_is_asked_any_more(&server);

    assert_eq!(server.heard("printer.emergency_stop"), 3);

    assert_eq!(bench.question(), None);
    assert!(bench.saved().contains("emergency_stop = \"ask-first\""));
}

#[gpui::test]
fn the_question_before_a_stop_gives_back_the_dialog_it_covered(cx: &mut TestAppContext) {
    let server = started(json!({}));
    let mut bench = Bench::at_the_settings(cx, &server);

    bench.click("Emergency stop button Ask first");
    bench.click("New preset");

    let covered = bench.question();

    bench.click("emergency-stop");

    assert_ne!(bench.question(), covered);

    bench.click("Back");

    assert!(covered.is_some());
    assert_eq!(bench.question(), covered);
}

#[gpui::test]
fn scrollbars_are_hidden_or_shown_as_chosen_and_the_choice_is_kept(cx: &mut TestAppContext) {
    let server = started(json!({}));
    let mut bench = Bench::at_the_settings(cx, &server);
    let chosen = |bench: &Bench| bench.window.read(Scrollbars::of);

    assert_eq!(chosen(&bench), Scrollbars::On);

    for (name, scrollbars, kept) in [
        ("Scrollbars Off", Scrollbars::Off, "scrollbars = \"off\""),
        (
            "Scrollbars Auto-hide",
            Scrollbars::AutoHide,
            "scrollbars = \"auto-hide\"",
        ),
    ] {
        bench.click(name);

        assert_eq!(chosen(&bench), scrollbars);
        assert!(bench.saved().contains(kept));
    }

    let mut bench = bench.restart();

    bench.settle();

    assert_eq!(chosen(&bench), Scrollbars::AutoHide);
    assert!(bench.shows("emergency-stop"));
}
