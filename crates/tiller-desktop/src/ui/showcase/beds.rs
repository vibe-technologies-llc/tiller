use gpui::{Context, Entity, ParentElement as _, prelude::*};
use tiller_client::BedShape;

use super::Showcase;
use crate::ui::{
    pages::{BedMap, BedSurface},
    parts::card::Card,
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
