use leptos::prelude::*;
use tiller_client::{Action, Measuring, MeshDeed, ProbeWay, Topic};

use crate::{
    controls::ActionButton,
    link::{Feed, Link, expect_link},
    parts::{button::Look, card::Card, choice::Choice, progress::Progress, text_field::TextField},
};

pub fn the_measuring() -> Feed {
    Feed::Topic(Topic::Mesh)
}

pub fn follow_the_measuring(link: Link) -> Memo<Option<Measuring>> {
    link.follow(the_measuring(), Measuring::of)
}

#[component]
pub fn MeasureCard() -> impl IntoView {
    let link = expect_link();
    let measuring = follow_the_measuring(link);
    let ways = link.follow(Feed::Printer, |session| ProbeWay::all_of(session.printer()));
    let refusal = link.follow(Feed::Printer, Measuring::refusal);
    let profile = RwSignal::new(MeshDeed::USUAL_PROFILE.to_owned());
    let way = RwSignal::new(ProbeWay::Usual);

    let deed = Memo::new(move |_| MeshDeed::Measure {
        profile: profile.get(),
        way: way.get(),
    });
    let action = Signal::derive(move || Action::Mesh(deed.get()));
    let problem = Signal::derive(move || deed.read().problem_with_the_name());

    let choice = move || {
        let ways = ways.get();

        (ways.len() > 1).then(|| {
            let names = ways.iter().map(|way| way.label().to_owned()).collect();
            let known = ways.clone();
            let chosen = Signal::derive(move || {
                known
                    .iter()
                    .position(|known| *known == way.get())
                    .unwrap_or_default()
            });

            view! {
                <Choice
                    label=ProbeWay::LABEL
                    names
                    chosen
                    on_choose=move |index: usize| way.set(ways[index])
                />
            }
        })
    };
    let progress = move || {
        let is_measuring = measuring.read().is_some();

        is_measuring.then(|| {
            let words = Signal::derive(move || {
                measuring
                    .read()
                    .as_ref()
                    .map_or_default(|measuring| measuring.words.clone())
            });
            let share = Signal::derive(move || {
                measuring
                    .read()
                    .as_ref()
                    .map_or_default(|measuring| measuring.share)
            });

            view! {
                <div class="measuring">
                    <p class="figures" role="status">
                        {words}
                    </p>
                    <Progress label=Measuring::NAME fraction=share shown=words />
                </div>
            }
        })
    };

    view! {
        <Card title=Measuring::TITLE>
            {move || refusal.get().map(|words| view! { <p class="quiet">{words}</p> })}
            <TextField
                label=MeshDeed::KEEP_AS
                value=profile
                problem
                on_type=move |text| profile.set(text)
            />
            {choice}
            <div class="cluster">
                <ActionButton action look=Look::Primary />
            </div>
            {progress}
        </Card>
    }
}
