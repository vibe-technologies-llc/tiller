use gpui::{Context, Entity, ParentElement as _, prelude::*};
use tiller_client::{BedShape, ByHand};

use super::Showcase;
use crate::ui::{
    pages::{BedMap, BedSurface, by_hand_sample},
    parts::card::Card,
    skin::Skin,
};

pub struct Bed {
    name: &'static str,
    surface: Entity<BedSurface>,
    map: Entity<BedMap>,
}

impl Bed {
    pub fn card(&self) -> Card {
        Card::new(self.name)
            .child(self.surface.clone())
            .child(self.map.clone())
    }
}

pub fn beds(cx: &mut Context<Showcase>) -> Vec<Bed> {
    BedShape::examples()
        .into_iter()
        .map(|(name, shape)| Bed {
            name,
            surface: cx.new(|cx| BedSurface::new(shape.clone(), cx)),
            map: cx.new(|cx| BedMap::new(shape, cx)),
        })
        .collect()
}

pub fn by_hand_cards(skin: Skin) -> [Card; 2] {
    [
        by_hand_sample(ByHand::TITLE, &ByHand::example_active(), skin),
        by_hand_sample("Manual Z probe, idle", &ByHand::example_idle(), skin),
    ]
}
