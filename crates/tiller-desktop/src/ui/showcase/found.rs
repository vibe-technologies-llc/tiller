use std::collections::BTreeSet;

use gpui::prelude::*;
use tiller_client::{Nearby, NearbyPrinter};

use crate::{
    desk::MovedPrinter,
    ui::{
        found::{Found, FoundPrinter, Known},
        parts::card::Card,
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
