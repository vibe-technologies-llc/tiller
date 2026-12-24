use gpui::{TestAppContext, px, size};
use tiller_client::Page;

use super::{Bench, server::Server};

const CODE: &str = "QR code for the address below";

impl Bench {
    fn holds_a_code(&self) -> bool {
        let connection = self.connection().unwrap();

        self.settle();
        self.window.read(|cx| {
            connection
                .read(cx)
                .read(|session| session.receivers().code().is_some())
        })
    }
}

#[gpui::test]
fn a_phone_is_set_up_tested_changed_and_removed(cx: &mut TestAppContext) {
    let server = Server::that_sends_notices();
    let mut bench = Bench::live(cx, &server);

    bench.click(Page::Settings.slug());
    bench.window.simulate_resize(size(px(1280.0), px(2600.0)));
    bench.until("notices are offered", |bench| {
        bench.shows("Set up notices on a phone")
    });
    bench.click("Set up notices on a phone");
    bench.until("the code is shown", |bench| bench.shows(CODE));

    assert_eq!(bench.question().as_deref(), Some("Notices on your phone"));
    assert_eq!(server.heard("tiller.notices.add"), 1);

    bench.click("Phone iPhone");

    assert!(bench.shows(CODE));

    bench.click("Close");

    assert_eq!(bench.question(), None);
    assert!(!bench.holds_a_code());

    bench.click("Send a test to ntfy");
    bench.until("the outcome is told", |bench| {
        bench.shows("ntfy.sh did not answer")
    });

    bench.click("Change ntfy");

    assert_eq!(bench.question().as_deref(), Some("Change ntfy"));

    bench.press("ctrl-a");
    bench.window.simulate_input("Anna");
    bench.click("Save");
    bench.until("the change is kept", |bench| bench.question().is_none());
    bench.until("the new name is listed", |bench| bench.shows("Tell Anna"));

    assert_eq!(server.heard("tiller.notices.change"), 1);

    bench.click("Remove Anna");

    assert_eq!(bench.question().as_deref(), Some("Remove Anna?"));
    assert_eq!(server.heard("tiller.notices.remove"), 0);

    bench.click("Remove");
    bench.until("nobody is told", |bench| {
        bench.shows("Set up notices on a phone")
    });

    assert_eq!(server.heard("tiller.notices.remove"), 1);
}
