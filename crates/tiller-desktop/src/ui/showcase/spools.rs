use gpui::{ElementId, prelude::*};
use tiller_client::{DashboardCard, SpoolCard, SpoolChoice};

use crate::ui::{
    pages::{spool_face, spool_row},
    parts::card::Card,
    skin::Skin,
};

pub fn spools(skin: Skin) -> Card {
    let faces = SpoolCard::examples().map(|card| spool_face(&card, skin));
    let rows = SpoolChoice::examples()
        .into_iter()
        .zip(0..)
        .map(|(choice, index)| {
            spool_row(
                ElementId::NamedInteger("shown-spool".into(), index),
                &choice,
                skin,
            )
        });

    Card::new(DashboardCard::Spool.title())
        .children(faces)
        .children(rows)
}
