use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*};
use tiller_client::{BedShape, MeshFace};

use super::{BedMap, BedSurface, legend::legend, numbers::numbers, the_bed};
use crate::{
    connection::{Connection, Heard},
    ui::{
        pages::dashboard::old_tag,
        parts::{card::Card, choice::Choice},
        skin::{HeightColours, Skin},
    },
};

pub struct ShapeCard {
    shape: BedShape,
    face: usize,
    surface: Entity<BedSurface>,
    map: Entity<BedMap>,
    _following: Subscription,
    #[cfg(test)]
    pub times_drawn: usize,
}

impl ShapeCard {
    pub fn new(connection: &Entity<Connection>, cx: &mut Context<Self>) -> Self {
        let shape = connection.read(cx).read(BedShape::of).unwrap_or_default();

        Self {
            surface: cx.new(|cx| BedSurface::new(shape.clone(), cx)),
            map: cx.new(|cx| BedMap::new(shape.clone(), cx)),
            shape,
            face: 0,
            _following: cx.subscribe(connection, |card, connection, Heard(changes), cx| {
                if the_bed().is_touched_by(changes) {
                    card.look_again(&connection, cx);
                }
            }),
            #[cfg(test)]
            times_drawn: 0,
        }
    }

    fn look_again(&mut self, connection: &Entity<Connection>, cx: &mut Context<Self>) {
        let shape = connection.read(cx).read(BedShape::of).unwrap_or_default();

        if self.shape != shape {
            self.surface
                .update(cx, |surface, cx| surface.show(shape.clone(), cx));
            self.map.update(cx, |map, cx| map.show(shape.clone(), cx));
            self.shape = shape;
            cx.notify();
        }
    }

    #[cfg(test)]
    pub fn surface(&self) -> &Entity<BedSurface> {
        &self.surface
    }
}

impl Render for ShapeCard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(test)]
        {
            self.times_drawn += 1;
        }

        let skin = Skin::of(cx);
        let card = cx.entity();
        let faces = Choice::new(
            "face",
            MeshFace::LABEL,
            MeshFace::ALL.map(MeshFace::label),
            self.face,
            move |face, _, cx| {
                card.update(cx, |card, cx| {
                    card.face = face;
                    cx.notify();
                });
            },
        )
        .segmented();
        let scale = || legend(&self.shape, HeightColours::of(cx), skin);

        let shown = Card::new(BedShape::TITLE)
            .when(self.shape.is_old, |card| card.tool(old_tag(skin)))
            .child(div().flex().child(faces));

        match MeshFace::ALL[self.face] {
            MeshFace::Surface => shown.child(self.surface.clone()).child(scale()),
            MeshFace::Map => shown.child(self.map.clone()).child(scale()),
            MeshFace::Numbers => shown.child(numbers(&self.shape, skin)),
        }
    }
}
