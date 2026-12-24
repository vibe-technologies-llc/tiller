use gpui::TestAppContext;
use serde_json::json;
use tiller_theme::{Colour, Theme, Token, default_theme};

use super::{Bench, server::Server};
use crate::{
    ui::{
        Shown,
        skin::{Skin, paint},
    },
    vault::pretend::Pretend,
};

const NORD: u32 = 0x0088_c0d0;

impl Bench {
    fn area_shows(&self) -> Option<Shown> {
        self.window.read(|cx| {
            let area = self.shell.read(cx).page.as_ref()?;

            Some(area.read(cx).shown())
        })
    }
}

#[gpui::test]
fn the_parts_stay_when_the_printers_theme_arrives_and_leave_for_a_chosen_page(
    cx: &mut TestAppContext,
) {
    let server = Server::start("ready", "standby");
    let mut nord = Theme {
        name: "Nord".to_owned(),
        ..default_theme()
    };

    nord.palette.paint(Token::Accent, Colour::hex(NORD));
    server.keep_in(
        "tiller_settings",
        json!({"theme": "nord", "themes": {"nord": nord}}),
    );

    let first = Bench::open(cx, &[&server]);
    let folder = first.folder.clone();

    drop(first);

    let mut bench = Bench::start_showing(cx, folder, Pretend::default(), Shown::Parts);

    bench.until("the printer's theme is worn", |bench| {
        bench
            .window
            .read(|cx| Skin::of(cx).accent == paint(Colour::hex(NORD)))
    });

    assert_eq!(bench.area_shows(), Some(Shown::Parts));

    bench.click("dashboard");

    assert_eq!(
        bench.area_shows(),
        Some(Shown::Page(tiller_client::Page::Dashboard))
    );
}
