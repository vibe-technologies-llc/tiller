use std::rc::Rc;

use gpui::{ScrollHandle, div, prelude::*, px};
use tiller_client::{PrinterElsewhere, Session, SessionOptions, Switcher, SwitcherAround};
use tiller_protocol::calls::server::ClientKind;

use crate::ui::{
    parts::card::Card,
    skin::Skin,
    switcher::{OnTake, field_box, places},
};

const HEIGHT: f32 = 320.0;

pub fn switchers(skin: Skin) -> [Card; 2] {
    let session = Session::new(SessionOptions::new("example", "1", ClientKind::Desktop));
    let printers = [PrinterElsewhere {
        key: "192.168.1.20:7125".to_owned(),
        name: "Voron".to_owned(),
    }];

    let around = SwitcherAround {
        session: &session,
        here: None,
        printers: &printers,
    };

    let listed = Switcher::open(around);
    let mut unfound = listed.clone();

    unfound.typed("zzzz", around);

    let card = |title: &'static str, id: &'static str, switcher: &Switcher| {
        let on_take: OnTake = Rc::new(|_, _, _| {});
        let typed = if switcher.text().is_empty() {
            div().text_color(skin.muted).child(Switcher::PLACEHOLDER)
        } else {
            div().child(switcher.text().to_owned())
        };

        Card::new(title).child(
            div()
                .id(id)
                .flex()
                .flex_col()
                .gap(px(8.0))
                .child(field_box(skin).items_center().child(typed))
                .child(places(
                    switcher,
                    &ScrollHandle::new(),
                    px(HEIGHT),
                    &on_take,
                    skin,
                )),
        )
    };

    [
        card("Switcher", "switcher-listed", &listed),
        card("Switcher, nothing found", "switcher-unfound", &unfound),
    ]
}
