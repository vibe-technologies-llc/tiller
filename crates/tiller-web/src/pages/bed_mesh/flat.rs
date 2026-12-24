use leptos::prelude::*;
use tiller_client::{BedShape, Flatness, Grade, Tone};

use crate::parts::{
    card::Card,
    figures::Figures,
    icon::{Glyph, Icon},
    toned,
};

fn sign_of(grade: Grade) -> Icon {
    if grade == Grade::Good {
        Icon::Check
    } else {
        Icon::Warning
    }
}

#[component]
pub fn FlatCard(shape: Signal<BedShape>) -> impl IntoView {
    let flatness = Memo::new(move |_| shape.with(Flatness::of));
    let figures = Signal::derive(move || {
        flatness
            .read()
            .as_ref()
            .map_or_default(|flatness| flatness.figures.clone())
    });

    let words = move || {
        let flatness = flatness.get()?;
        let findings = flatness
            .findings
            .into_iter()
            .map(|finding| view! { <li>{finding}</li> })
            .collect_view();

        Some(view! {
            <div class="flatness" data-tone=toned(flatness.grade.tone())>
                <Glyph icon=sign_of(flatness.grade) />
                <h3>{flatness.headline}</h3>
                <ul>{findings}</ul>
                <p>{flatness.advice}</p>
            </div>
        })
    };

    view! {
        <Card title=Flatness::TITLE>
            <div role="status">{words}</div>
            <Figures figures />
            <p class="quiet">{Flatness::RULE}</p>
        </Card>
    }
}

pub fn colour_of(grade: Grade) -> &'static str {
    toned(match grade {
        Grade::Good => Tone::Quiet,
        grade => grade.tone(),
    })
}
