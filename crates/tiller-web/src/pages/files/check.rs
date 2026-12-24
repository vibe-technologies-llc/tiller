use std::collections::BTreeSet;

use leptos::prelude::*;
use tiller_client::{FilePath, FindingGroup, Section, ShownCheck, ShownFinding, Topic};

use crate::{
    link::{Feed, Link, expect_link},
    parts::{
        button::{Button, Look},
        card::Card,
        icon::Glyph,
        toned,
    },
};

type Unfolded = RwSignal<BTreeSet<&'static str>>;

pub fn follow_the_check(link: Link, file: FilePath) -> Memo<Option<ShownCheck>> {
    link.follow(Feed::Topic(Topic::Checks), move |session| {
        ShownCheck::of(session, &file)
    })
}

#[component]
pub fn FileCheck(file: FilePath, #[prop(into)] is_there: Signal<bool>) -> impl IntoView {
    let shown = follow_the_check(expect_link(), file);
    let has_something = Memo::new(move |_| is_there.get() && shown.read().is_some());

    view! {
        <Show when=move || has_something.get()>
            <Card title=ShownCheck::TITLE>
                <CheckShown shown />
            </Card>
        </Show>
    }
}

#[component]
pub fn CheckShown(#[prop(into)] shown: Signal<Option<ShownCheck>>) -> impl IntoView {
    let unfolded = Unfolded::default();

    let head = Memo::new(move |_| {
        shown
            .read()
            .as_ref()
            .map(|shown| (shown.icon, shown.tone, shown.words.clone()))
    });
    let groups = Memo::new(move |_| {
        shown
            .read()
            .as_ref()
            .map_or_else(Vec::new, |shown| shown.groups.clone())
    });
    let not_listed = Memo::new(move |_| shown.read().as_ref()?.not_listed.clone());
    let looked_at = Memo::new(move |_| shown.read().as_ref()?.looked_at.clone());

    let said = move || {
        head.get().map(|(icon, tone, words)| {
            view! {
                <span class="check-icon" data-tone=toned(tone)>
                    <Glyph icon />
                </span>
                <span>{words}</span>
            }
        })
    };
    let listed = move || {
        groups
            .get()
            .into_iter()
            .map(|group| view! { <Group group unfolded /> })
            .collect_view()
    };

    view! {
        <p class="check-said" role="status">
            {said}
        </p>
        {listed}
        {move || not_listed.get().map(|words| view! { <p class="quiet">{words}</p> })}
        {move || looked_at.get().map(|section| view! { <LookedAt section unfolded /> })}
    }
}

#[component]
fn Group(group: FindingGroup, unfolded: Unfolded) -> impl IntoView {
    let FindingGroup {
        title, icon, tone, ..
    } = group;
    let heading = group.in_words();
    let has_a_fold = group.fold(false).is_some();
    let group = StoredValue::new(group);

    let is_unfolded = Memo::new(move |_| unfolded.read().contains(title));
    let list = move || {
        group.with_value(|group| {
            group
                .shown(is_unfolded.get())
                .iter()
                .cloned()
                .map(|finding| view! { <Finding finding /> })
                .collect_view()
        })
    };
    let label = move || group.with_value(|group| group.fold(is_unfolded.get()));
    let spoken = move || group.with_value(|group| group.fold_in_words(is_unfolded.get()));

    let fold = has_a_fold.then(|| {
        view! {
            <div class="fold">
                <Button
                    label=move || label().unwrap_or_default()
                    spoken=Signal::derive(spoken)
                    look=Look::Bare
                    expanded=move || Some(is_unfolded.get())
                    on_press=move |()| turn_over(unfolded, title)
                />
            </div>
        }
    });

    view! {
        <section class="findings">
            <h3 class="findings-title">
                <span class="check-icon" data-tone=toned(tone)>
                    <Glyph icon />
                </span>
                {heading}
            </h3>
            <ul>{list}</ul>
            {fold}
        </section>
    }
}

#[component]
fn Finding(finding: ShownFinding) -> impl IntoView {
    view! {
        <li>
            <p>{finding.title}</p>
            {finding.place.map(|place| view! { <p class="row-words figures">{place}</p> })}
            <p class="row-words">{finding.explanation}</p>
        </li>
    }
}

#[component]
fn LookedAt(section: Section, unfolded: Unfolded) -> impl IntoView {
    let title = section.title;
    let is_unfolded = Memo::new(move |_| unfolded.read().contains(title));

    let facts = StoredValue::new(section.facts);
    let list = move || {
        facts
            .get_value()
            .into_iter()
            .map(|(label, value)| {
                view! {
                    <div>
                        <dt>{label}</dt>
                        <dd>{value}</dd>
                    </div>
                }
            })
            .collect_view()
    };

    view! {
        <div class="fold">
            <Button
                label=title
                look=Look::Bare
                expanded=move || Some(is_unfolded.get())
                on_press=move |()| turn_over(unfolded, title)
            />
        </div>
        <Show when=move || is_unfolded.get()>
            <dl class="told">{list}</dl>
        </Show>
    }
}

fn turn_over(unfolded: Unfolded, title: &'static str) {
    unfolded.update(|unfolded| {
        if !unfolded.remove(title) {
            unfolded.insert(title);
        }
    });
}
