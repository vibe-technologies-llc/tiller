use leptos::prelude::*;
use tiller_client::{BedShape, MeshFace, SurfaceView};

use super::{legend::Legend, map::BedMap, numbers::NumbersTable, surface::BedSurface};
use crate::{
    link::expect_link,
    pages::dashboard::OldTag,
    parts::{card::Card, choice::Choice},
};

#[component]
pub fn ShapeCard(shape: Signal<BedShape>) -> impl IntoView {
    let is_old = expect_link().is_old();
    let face = RwSignal::new(MeshFace::default());
    let looked_at = RwSignal::new(SurfaceView::default());

    let names = MeshFace::ALL.map(|face| face.label().to_owned()).to_vec();
    let chosen = Signal::derive(move || {
        MeshFace::ALL
            .into_iter()
            .position(|known| known == face.get())
            .unwrap_or_default()
    });
    let picture = move || match face.get() {
        MeshFace::Surface => view! {
            <BedSurface shape looked_at />
            <Legend shape />
        }
        .into_any(),

        MeshFace::Map => view! {
            <BedMap shape />
            <Legend shape />
        }
        .into_any(),

        MeshFace::Numbers => view! { <NumbersTable shape /> }.into_any(),
    };

    view! {
        <Card title=BedShape::TITLE tools=move || view! { <OldTag is_old /> }>
            <Choice
                label=MeshFace::LABEL
                names
                chosen
                on_choose=move |index: usize| face.set(MeshFace::ALL[index])
                is_segmented=true
            />
            {picture}
        </Card>
    }
}
