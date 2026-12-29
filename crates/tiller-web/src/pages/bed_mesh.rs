mod by_hand;
mod flat;
mod legend;
mod map;
mod measure;
mod numbers;
mod profiles;
mod room;
mod shape;
mod surface;

use leptos::prelude::*;
use tiller_client::{BedShape, MeshBlank, Page};
use tiller_protocol::objects::BED_MESH;

pub use self::room::{follow_the_width, place_under};
use self::{
    by_hand::ByHandCard, flat::FlatCard, measure::MeasureCard, profiles::ProfilesCard,
    shape::ShapeCard,
};
#[cfg(debug_assertions)]
pub use self::{by_hand::ByHandSample, map::BedMap, surface::BedSurface};
use crate::{
    link::{Feed, Link, expect_link},
    parts::{empty::Empty, icon::Icon},
};

fn the_bed() -> Feed {
    Feed::Object(BED_MESH.to_owned())
}

pub fn follow_the_shape(link: Link) -> Memo<Option<BedShape>> {
    link.follow(the_bed(), BedShape::of)
}

pub fn follow_the_blank(link: Link) -> Memo<Option<MeshBlank>> {
    let from_the_printer = link.follow(Feed::Printer, MeshBlank::of);
    let from_the_measuring = link.follow(measure::the_measuring(), MeshBlank::of);

    Memo::new(move |_| {
        from_the_measuring.with(|_| ());
        from_the_printer.with(|_| ());
        link.read(MeshBlank::of)
    })
}

#[component]
pub fn BedMesh() -> impl IntoView {
    let link = expect_link();
    let shape = follow_the_shape(link);
    let blank = follow_the_blank(link);
    let has_a_shape = Memo::new(move |_| shape.read().is_some());
    let can_have_a_mesh = Memo::new(move |_| {
        blank
            .read()
            .as_ref()
            .is_none_or(|blank| blank.can_have_a_mesh)
    });

    let shown = Signal::derive(move || shape.get().unwrap_or_default());

    view! {
        <h1>{Page::BedMesh.title()}</h1>
        <ByHandCard />
        <div class="mesh" data-blank=move || !has_a_shape.get()>
            <Show when=move || has_a_shape.get() fallback=move || view! { <NothingToShow blank /> }>
                <ShapeCard shape=shown />
            </Show>
            <Show when=move || has_a_shape.get() || can_have_a_mesh.get()>
                <div class="mesh-side">
                    <Show when=move || has_a_shape.get()>
                        <FlatCard shape=shown />
                    </Show>
                    <Show when=move || can_have_a_mesh.get()>
                        <MeasureCard />
                        <ProfilesCard />
                    </Show>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn NothingToShow(blank: Memo<Option<MeshBlank>>) -> impl IntoView {
    let title = move || {
        blank
            .read()
            .as_ref()
            .map_or_default(|blank| blank.title.to_owned())
    };
    let words = move || {
        blank
            .read()
            .as_ref()
            .map_or_default(|blank| blank.words.clone())
    };

    view! { <Empty icon=Icon::BedMesh title words /> }
}

#[cfg(test)]
mod tests;
