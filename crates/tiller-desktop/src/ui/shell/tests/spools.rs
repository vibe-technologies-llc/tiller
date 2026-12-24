use gpui::{TestAppContext, px, size};
use tiller_client::SpoolCard;

use super::{Bench, server::Server};

const CARD: &str = "card Spool";
const CHANGE: &str = "Change the spool";
const BLACK: &str = "choose Prusament Galaxy Black";
const RED: &str = "choose Prusament Signal Red";
const NONE: &str = "choose No spool";
const SET: &str = "server.spoolman.post_spool_id";

impl Bench {
    fn with_the_spool_card(cx: &mut TestAppContext, server: &Server) -> Self {
        let mut bench = Self::live(cx, server);

        bench.window.simulate_resize(size(px(1280.0), px(2400.0)));
        bench.until("the spool can be changed", |bench| {
            bench.shows(CARD) && bench.spool_card().change_refused.is_none()
        });
        bench
    }

    fn spool_card(&mut self) -> SpoolCard {
        let connection = self.connection().unwrap();

        self.window
            .read(|cx| connection.read(cx).read(SpoolCard::of))
    }

    fn title_of_the_spool(&mut self) -> Option<String> {
        self.spool_card().spool.map(|spool| spool.title)
    }

    fn pick(&mut self, row: &'static str) {
        self.click(CHANGE);
        self.until("the spools are listed", |bench| bench.shows(row));
        self.click(row);
    }
}

#[gpui::test]
fn a_spool_is_chosen_changed_and_taken_away(cx: &mut TestAppContext) {
    let server = Server::that_keeps_spools("standby");
    let mut bench = Bench::with_the_spool_card(cx, &server);

    bench.pick(BLACK);
    bench.until("the chosen spool is shown", |bench| {
        bench.title_of_the_spool().as_deref() == Some("Prusament Galaxy Black")
    });

    assert!(!bench.shows(BLACK));

    bench.pick(RED);
    bench.until("the other spool is shown", |bench| {
        bench.title_of_the_spool().as_deref() == Some("Prusament Signal Red")
    });

    bench.pick(NONE);
    bench.until("no spool is left", |bench| {
        bench.title_of_the_spool().is_none()
    });

    assert_eq!(server.heard(SET), 3);
}

#[gpui::test]
fn the_spool_is_changed_under_a_print_only_after_a_yes(cx: &mut TestAppContext) {
    let server = Server::that_keeps_spools("printing");
    let mut bench = Bench::with_the_spool_card(cx, &server);

    bench.pick(BLACK);
    bench.until("it is asked", |bench| {
        bench.question().as_deref() == Some("Change to Prusament Galaxy Black during this print?")
    });

    assert_eq!(server.heard(SET), 0);

    bench.click("Change spool");
    bench.until("the chosen spool is shown", |bench| {
        bench.title_of_the_spool().is_some()
    });

    assert_eq!(server.heard(SET), 1);
}

#[gpui::test]
fn a_server_without_spoolman_has_no_spool_card(cx: &mut TestAppContext) {
    let server = Server::start("ready", "standby");
    let mut bench = Bench::live(cx, &server);

    assert!(bench.shows("card Print"));
    assert!(!bench.shows(CARD));
}
