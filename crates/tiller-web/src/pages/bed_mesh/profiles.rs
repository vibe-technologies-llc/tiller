use leptos::prelude::*;
use tiller_client::{Action, MeshDeed, MeshProfile, MeshProfiles};

use super::{flat::colour_of, the_bed};
use crate::{
    controls::{ActionButton, Controls},
    link::{Link, Outcome, Sent, expect_link},
    parts::{button::Look, card::Card, text_field::TextField},
};

pub fn follow_the_profiles(link: Link) -> Memo<MeshProfiles> {
    link.follow(the_bed(), MeshProfiles::of)
}

#[component]
pub fn ProfilesCard() -> impl IntoView {
    let kept = follow_the_profiles(expect_link());
    let nothing_kept = Memo::new(move |_| kept.read().nothing_kept);
    let unsaved = Memo::new(move |_| kept.read().unsaved.clone());

    let list = move || {
        if let Some(words) = nothing_kept.get() {
            return view! { <p class="quiet">{words}</p> }.into_any();
        }

        view! {
            <ul class="profiles" aria-label=MeshProfiles::TITLE>
                <For
                    each=move || kept.get().profiles
                    key=|profile| format!("{profile:?}")
                    let(profile)
                >
                    <ProfileRow profile />
                </For>
            </ul>
        }
        .into_any()
    };

    view! {
        <Card title=MeshProfiles::TITLE>
            {list}
            <SaveAs />
            {move || {
                unsaved
                    .get()
                    .map(|words| {
                        view! {
                            <div class="unsaved" role="status">
                                <p>{words}</p>
                                <ActionButton action=Action::SaveConfig />
                            </div>
                        }
                    })
            }}
        </Card>
    }
}

#[component]
fn ProfileRow(profile: MeshProfile) -> impl IntoView {
    let spoken = |action: &Action| format!("{} {}", action.label(), profile.name);
    let range = profile.range.map(|(grade, words)| {
        view! {
            <span class="profile-range figures" data-tone=colour_of(grade)>
                {words}
            </span>
        }
    });
    let loading = if profile.is_loaded {
        let unload = Action::Mesh(MeshDeed::Clear);

        view! {
            <span class="profile-loaded">{MeshProfiles::LOADED}</span>
            <ActionButton spoken=spoken(&unload) action=unload look=Look::Bare />
        }
        .into_any()
    } else {
        view! { <ActionButton spoken=spoken(&profile.load) action=profile.load /> }.into_any()
    };

    view! {
        <li class="profile">
            <span class="profile-text">
                <span class="profile-name" title=profile.name.clone()>
                    {profile.name.clone()}
                </span>
                {range}
            </span>
            {loading}
            <ActionButton spoken=spoken(&profile.remove) action=profile.remove look=Look::Bare />
        </li>
    }
}

#[component]
fn SaveAs() -> impl IntoView {
    let link = expect_link();
    let controls = expect_context::<Controls>();
    let name = RwSignal::new(String::new());
    let sent = RwSignal::new(None::<Sent>);

    let outcome = link.outcome(sent.into());
    let deed = Memo::new(move |_| MeshDeed::SaveAs {
        profile: name.get(),
    });
    let action = Signal::derive(move || Action::Mesh(deed.get()));
    let problem = Signal::derive(move || deed.read().problem_with_the_name());

    Effect::new(move |_| {
        if outcome.get() == Outcome::Done {
            name.set(String::new());
        }
    });

    view! {
        <div class="save-as">
            <TextField
                label=MeshDeed::SAVE_AS
                value=name
                problem
                on_type=move |text| name.set(text)
                on_enter=move |()| controls.press(&action.get_untracked(), sent)
            />
            <ActionButton action sent />
        </div>
    }
}
