use std::collections::BTreeSet;

use gpui::prelude::*;
use tiller_client::{Likeness, Nearby, NearbyPrinter, Stranger};

use crate::{
    desk::MovedPrinter,
    ui::{
        banner::{a_stranger, buttons, it_is_the_same},
        found::{Found, FoundPrinter, Known},
        parts::card::Card,
        skin::Skin,
    },
};

pub fn found() -> Card {
    let line = |name: &str, address: &str, known| FoundPrinter {
        printer: NearbyPrinter {
            name: name.to_owned(),
            address: address.to_owned(),
            uuid: None,
            sockets: BTreeSet::new(),
        },
        known,
    };
    let moved = "192.168.1.40:7125"
        .parse()
        .ok()
        .zip("192.168.1.12:7125".parse().ok())
        .map(|(to, printer)| {
            Known::Moved(MovedPrinter {
                printer,
                name: "Voron".to_owned(),
                to,
            })
        });

    let lines = [
        Some(line("Tiller @ shed", "192.168.1.20:7125", Known::No)),
        Some(line("Tiller @ attic", "192.168.1.21:7125", Known::Added)),
        moved.map(|moved| line("Tiller @ voron", "192.168.1.40:7125", moved)),
    ];

    Card::new(Nearby::HEADLINE)
        .child(Found::new(
            lines.into_iter().flatten().collect(),
            true,
            |_, _, _| {},
            |_, _, _| {},
        ))
        .child(Found::new(Vec::new(), false, |_, _, _| {}, |_, _, _| {}))
        .child(Found::new(Vec::new(), true, |_, _, _| {}, |_, _, _| {}))
}

pub fn strangers(skin: Skin) -> Card {
    let one = |hostname: Option<&str>, was_shown_the_key, proof_failed| {
        let stranger = Stranger {
            seen: Likeness {
                hostname: hostname.map(str::to_owned),
                ..Likeness::default()
            },
            was_shown_the_key,
            proof_failed,
        };

        a_stranger("Voron", "192.168.1.12:7125", &stranger, skin)
            .child(buttons().child(it_is_the_same(|_, _| {})))
    };

    Card::new("Another device at a printer's address")
        .child(one(Some("ender"), false, false))
        .child(one(None, true, false))
        .child(one(None, false, true))
}
