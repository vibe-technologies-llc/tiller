use leptos::prelude::*;
use tiller_client::{CloudflareSignIn, Line, Session, Summary, Topic, Trouble};

use crate::{
    browser::{every_second, hostname, load_again, since_the_epoch, uptime},
    controls::ActionButton,
    error::LinkError,
    link::{Feed, Standing, expect_link},
    parts::{
        button::{Button, Look},
        icon::{Glyph, Icon},
        toned,
    },
};

fn line(standing: Standing) -> Line {
    match standing {
        Standing::Connecting { after: None } => Line::Reaching,
        Standing::Connecting { .. } | Standing::Waiting { .. } => Line::Missed,
        Standing::Connected => Line::Up,
    }
}

#[component]
pub fn Banner(printer_name: Signal<String>) -> impl IntoView {
    let link = expect_link();
    let standing = link.standing();

    let with_klipper = link.follow(Feed::Printer, Session::trouble_with_klipper);
    let trouble = Memo::new(move |_| Trouble::over(line(standing.get()), with_klipper.get()));

    move || {
        trouble.get().map(|trouble| {
            let is_late = trouble == Trouble::Reaching;
            let (tone, icon) = (toned(trouble.tone()), trouble.icon());

            let inside = match &trouble {
                Trouble::Reaching => ().into_any(),
                Trouble::Away => view! { <Away /> }.into_any(),

                Trouble::Klipper(summary) => {
                    view! { <KlipperTrouble summary=summary.clone() /> }.into_any()
                }
            };

            view! {
                <section class="banner" class:is-late=is_late data-tone=tone>
                    <Glyph icon />
                    <h2>{move || trouble.headline(&printer_name.read())}</h2>
                    {inside}
                </section>
            }
        })
    }
}

#[component]
fn Away() -> impl IntoView {
    let link = expect_link();
    let standing = link.standing();
    let second = every_second();

    let problem = move || match standing.get() {
        Standing::Connecting { after: problem } => problem,
        Standing::Waiting { problem, .. } => Some(problem),
        Standing::Connected => None,
    };
    let until = move || match standing.get() {
        Standing::Waiting { until, .. } => Some(until),
        Standing::Connecting { .. } | Standing::Connected => None,
    };
    let next_attempt = move || {
        second.track();

        Trouble::next_attempt(until(), uptime())
    };
    let is_signed_out = Memo::new(move |_| problem() == Some(LinkError::SignInOver));
    let at_home = link.follow(Feed::Topic(Topic::Ways), |session| {
        let ways = session.ways();

        ways.page_at_home().filter(|_| ways.leads_away(&hostname()))
    });
    let already_trying = move || {
        matches!(standing.get(), Standing::Connecting { .. })
            .then(|| Trouble::ALREADY_TRYING.to_owned())
    };

    view! {
        <p class="figures">{move || problem().map(LinkError::sentence)} " " {next_attempt}</p>
        <Age />
        {move || {
            at_home
                .get()
                .map(|page| {
                    view! {
                        <p>
                            "At home the printer also answers at "
                            <a class="link" href=page.clone() rel="noreferrer">
                                {page.clone()}
                            </a> "."
                        </p>
                    }
                })
        }}
        <div class="banner-buttons">
            <Show when=move || is_signed_out.get()>
                <Button
                    label=CloudflareSignIn::SIGN_IN
                    icon=Icon::Key
                    look=Look::Primary
                    on_press=move |()| load_again()
                />
            </Show>
            <Button
                label=Trouble::TRY_NOW
                icon=Icon::Restart
                refused=already_trying
                on_press=move |()| link.check_now()
            />
        </div>
    }
}

#[component]
fn KlipperTrouble(summary: Summary) -> impl IntoView {
    let Summary {
        words,
        advice,
        remedies,
        ..
    } = summary;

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
        {(!words.is_empty()).then(|| view! { <pre class="banner-words">{words}</pre> })}
        {(!advice.is_empty()).then(|| view! { <p>{advice}</p> })}
        <Age />
        {(!remedies.is_empty()).then(|| view! { <div class="banner-buttons">{buttons}</div> })}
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
            let age = Trouble::age_of_what_is_shown(since, since_the_epoch());

            view! { <p class="banner-age">{age}</p> }
        })
    };

    view! { {words} }
}
