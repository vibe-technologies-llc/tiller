use std::time::Duration;

use leptos::prelude::*;
use tiller_client::{Phase, Summary, Tone, format};

use crate::{
    browser::{every_second, since_the_epoch, uptime},
    controls::ActionButton,
    error::LinkError,
    link::{Feed, Standing, expect_link},
    parts::{
        button::{Button, Look},
        icon::{Glyph, Icon},
        toned,
    },
};

#[derive(Clone, Debug, PartialEq)]
enum Trouble {
    Reaching,
    Away,
    Klipper(Summary),
}

#[component]
pub fn Banner(printer_name: Signal<String>) -> impl IntoView {
    let link = expect_link();
    let standing = link.standing();

    let summary = link.follow(Feed::Printer, |session| {
        let summary = session.summary();

        (summary.is_trouble && session.phase() != Phase::Opening).then_some(summary)
    });
    let trouble = Memo::new(move |_| match standing.get() {
        Standing::Connecting { after: None } => Some(Trouble::Reaching),
        Standing::Connecting { .. } | Standing::Waiting { .. } => Some(Trouble::Away),
        Standing::Connected => summary.get().map(Trouble::Klipper),
    });

    move || {
        trouble.get().map(|trouble| match trouble {
            Trouble::Reaching => view! { <Reaching printer_name /> }.into_any(),
            Trouble::Away => view! { <Away printer_name /> }.into_any(),
            Trouble::Klipper(summary) => view! { <KlipperTrouble summary /> }.into_any(),
        })
    }
}

#[component]
fn Reaching(printer_name: Signal<String>) -> impl IntoView {
    view! {
        <section class="banner is-late" data-tone=toned(Tone::Quiet)>
            <Glyph icon=Icon::Waiting />
            <h2>"Connecting to " {printer_name}</h2>
        </section>
    }
}

#[component]
fn Away(printer_name: Signal<String>) -> impl IntoView {
    let link = expect_link();
    let standing = link.standing();
    let second = every_second();

    let problem = move || match standing.get() {
        Standing::Connecting { after: problem } => problem,
        Standing::Waiting { problem, .. } => Some(problem),
        Standing::Connected => None,
    };
    let next_attempt = move || {
        second.track();

        match standing.get() {
            Standing::Waiting { until, .. } => {
                let wait = until.saturating_sub(uptime()).as_secs_f64().ceil();
                let wait = Duration::try_from_secs_f64(wait).unwrap_or_default();

                view! {
                    "Trying again in "
                    <span class="figures">{format::duration(wait)}</span>
                    "."
                }
                .into_any()
            }

            _ => "Trying again now.".into_any(),
        }
    };
    let already_trying = move || {
        matches!(standing.get(), Standing::Connecting { .. }).then(|| "Already trying".to_owned())
    };

    view! {
        <section class="banner" data-tone=toned(Tone::Warning)>
            <Glyph icon=Icon::Unplugged />
            <h2>"No connection to " {printer_name}</h2>
            <p>
                {move || problem().map(LinkError::sentence)} " "
                {next_attempt}
            </p>
            <Age />
            <div class="banner-buttons">
                <Button
                    label="Try now"
                    icon=Icon::Restart
                    refused=already_trying
                    on_press=move |()| link.check_now()
                />
            </div>
        </section>
    }
}

#[component]
fn KlipperTrouble(summary: Summary) -> impl IntoView {
    let Summary {
        tone,
        headline,
        words,
        advice,
        remedies,
        ..
    } = summary;
    let icon = if tone == Tone::Danger {
        Icon::Warning
    } else {
        Icon::Waiting
    };

    let buttons = remedies
        .iter()
        .enumerate()
        .map(|(index, action)| {
            let look = if index == 0 {
                Look::Primary
            } else {
                Look::Plain
            };

            view! { <ActionButton action=action.clone() look /> }
        })
        .collect_view();

    view! {
        <section class="banner" data-tone=toned(tone)>
            <Glyph icon />
            <h2>{headline}</h2>
            {(!words.is_empty()).then(|| view! { <pre class="banner-words">{words}</pre> })}
            {(!advice.is_empty()).then(|| view! { <p>{advice}</p> })}
            <Age />
            {(!remedies.is_empty()).then(|| view! { <div class="banner-buttons">{buttons}</div> })}
        </section>
    }
}

#[component]
fn Age() -> impl IntoView {
    let link = expect_link();
    let second = every_second();
    let old_since = link.follow(Feed::Printer, |session| session.known().old_since);

    let words = move || {
        second.track();

        old_since.get().map(|since| {
            let age = format::relative(since, since_the_epoch());

            view! {
                <p class="banner-age">
                    "Temperatures and job are as they were " {age} "."
                </p>
            }
        })
    };

    view! { {words} }
}
