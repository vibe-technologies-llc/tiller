use tiller_client::Place;

use super::{roads::Road, *};
use crate::{browser::Opened, test_folder};

const PRINTER: &str = "Printer 0";

impl Bench {
    fn with_two_ways(cx: &mut TestAppContext, home: &Road, away: &Road) -> Self {
        let folder = test_folder::that_outlives_the_app(cx);

        fs::write(
            folder.path().join("desktop.toml"),
            format!(
                "version = 3\n[[printers]]\nname = \"{PRINTER}\"\naddress = \"{}\"\nother = \"{}\"\n",
                home.address(),
                away.address()
            ),
        )
        .unwrap();

        cx.executor().allow_parking();
        cx.update(prepare);

        Self::start(cx, folder, Pretend::default())
    }

    fn place(&self) -> Option<Place> {
        let connection = self.connection()?;

        self.window.read(|cx| connection.read(cx).place())
    }

    fn is_followed_at(&mut self, place: Place) {
        self.until("the printer is followed", |bench| {
            bench.phase() == Some(Phase::Live) && bench.place() == Some(place)
        });
    }

    fn opened_page(&self) -> Option<String> {
        self.window
            .read(|cx| cx.try_global::<Opened>().map(|Opened(page)| page.clone()))
    }

    fn somebody_signs_in_in_the_browser(&mut self, but_not_on: Option<&str>) -> String {
        self.until("the browser is opened", |bench| {
            bench
                .opened_page()
                .is_some_and(|page| Some(page.as_str()) != but_not_on)
        });

        let page = self.opened_page().unwrap();

        Road::somebody_signs_in(&page);
        page
    }
}

#[gpui::test]
fn from_nothing_to_a_printer_through_cloudflare_and_after_a_restart_without_a_question(
    cx: &mut TestAppContext,
) {
    let server = Server::start("ready", "standby");
    let tunnel = Road::through_cloudflare(&server);
    let mut bench = Bench::open(cx, &[]);

    bench.window.simulate_input(&tunnel.address().to_string());
    bench.press("enter");
    bench.until("a sign-in is offered", |bench| {
        bench.shows("Sign in to Cloudflare")
    });

    assert_eq!(bench.opened_page(), None);

    bench.click("Sign in to Cloudflare");
    bench.somebody_signs_in_in_the_browser(None);
    bench.is_followed_at(Place::Away);

    let token = tunnel.guard(|guard| guard.token.clone());

    assert_eq!(bench.printers(), ["shed"]);
    assert!(bench.shows("Away"));
    assert!(!bench.shows("banner"));
    assert!(bench.vault.holds(&token));
    assert_eq!(bench.vault.labels(), ["tiller: shed (Cloudflare)"]);

    let saved = bench.saved();

    assert!(saved.contains("has_pass = true"), "{saved}");
    assert!(!saved.contains(&token) && !saved.contains("renewal-"));

    let mut bench = bench.restart();

    bench.is_followed_at(Place::Away);

    assert!(!bench.shows("dialog"));
}

#[gpui::test]
fn away_from_home_one_press_signs_in_and_the_last_known_printer_stays_shown(
    cx: &mut TestAppContext,
) {
    let server = Server::start("ready", "standby");
    let mut home = Road::at_home(&server);
    let tunnel = Road::through_cloudflare(&server);

    let mut bench = Bench::with_two_ways(cx, &home, &tunnel);

    bench.is_followed_at(Place::Home);

    assert!(bench.shows("At home"));
    assert!(tunnel.guard(|guard| guard.tokens_shown.is_empty()));

    home.go_away();
    bench.until("a sign-in is offered", |bench| {
        bench.shows("Sign in to Cloudflare")
    });

    assert!(bench.shows("banner"));
    assert_eq!(bench.nozzle(), Some(20.0));
    assert!(bench.is_old());

    bench.click("Sign in to Cloudflare");

    let first = bench.somebody_signs_in_in_the_browser(None);

    bench.is_followed_at(Place::Away);

    assert!(bench.shows("Away"));
    assert!(!bench.shows("dialog"));

    bench.click("emergency-stop");
    bench.until("the stop is heard", |_| {
        server.heard("printer.emergency_stop") == 1
    });
    tunnel.guard(|guard| {
        guard.token.clear();
        guard.renewal.clear();
    });

    let mut tunnel = tunnel;

    tunnel.go_away();
    tunnel.come_back();
    bench.until("a sign-in is offered again", |bench| {
        bench.shows("Sign in to Cloudflare")
    });
    bench.until("the pass is forgotten", |bench| {
        bench.vault.labels().is_empty()
    });

    assert_eq!(bench.nozzle(), Some(20.0));

    bench.click("Sign in to Cloudflare");
    bench.somebody_signs_in_in_the_browser(Some(&first));
    bench.is_followed_at(Place::Away);
}

#[gpui::test]
fn signing_out_of_cloudflare_forgets_the_token_after_a_yes(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut home = Road::at_home(&server);
    let tunnel = Road::through_cloudflare(&server);

    home.go_away();

    let mut bench = Bench::with_two_ways(cx, &home, &tunnel);

    bench.until("a sign-in is offered", |bench| {
        bench.shows("Sign in to Cloudflare")
    });
    bench.click("Sign in to Cloudflare");
    bench.somebody_signs_in_in_the_browser(None);
    bench.is_followed_at(Place::Away);
    bench.click("Printers");
    bench.click("Sign out of Cloudflare");

    assert!(bench.shows("dialog"));

    bench.click("Sign out of Cloudflare");
    bench.until("a sign-in is offered", |bench| {
        bench.shows("Sign in to Cloudflare") && bench.vault.labels().is_empty()
    });

    assert!(!bench.saved().contains("has_pass"));
}

#[gpui::test]
fn the_address_outside_is_offered_once_and_taken_with_one_press(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    server.is_served_under("printer.example.com");

    let mut bench = Bench::live(cx, &server);

    bench.until("the address is offered", |bench| bench.shows("offer"));

    assert!(!bench.shows("banner"));

    bench.click("No, thanks");

    assert!(!bench.shows("offer"));

    let mut bench = bench.restart();

    bench.is_followed_at(Place::Home);
    bench.settle();

    assert!(!bench.shows("offer"));
    assert!(bench.saved().contains("declined"));

    bench.click("Printers");
    bench.click("Address from outside");
    bench.window.simulate_input("http://printer.example.com");
    bench.press("enter");

    assert!(bench.shows("dialog"));
}

#[gpui::test]
fn an_offered_address_is_kept_with_the_printer(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");

    server.is_served_under("printer.example.com");

    let mut bench = Bench::live(cx, &server);

    bench.until("the address is offered", |bench| bench.shows("offer"));
    bench.click("Use it too");
    bench.is_followed_at(Place::Home);

    assert!(!bench.shows("offer"));
    assert!(bench.shows("At home"));

    bench.until("the computer is known again by its address", |bench| {
        bench.saved().contains("d8:3a:dd:00:00:01")
    });

    let saved = bench.saved();

    assert!(
        saved.contains("other = \"https://printer.example.com:443\""),
        "{saved}"
    );
}
