use leptos::prelude::*;
use tiller_client::{CloudflareSignIn, Line, Parting, Summary, Topic, Trouble};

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

    let trouble = link.follow(Feed::Printer, move |session| {
        Trouble::over(line(standing.get()), session)
            .filter(|trouble| !(matches!(trouble, Trouble::Klipper(_)) && session.wants_a_key()))
    });

    move || {
        trouble.get().map(|trouble| {
            let is_late = trouble == Trouble::Reaching;
            let (tone, icon) = (toned(trouble.tone()), trouble.icon());

            let inside = match &trouble {
                Trouble::Reaching => ().into_any(),
                Trouble::Away => view! { <Away /> }.into_any(),

                Trouble::Parted { parting, is_gone } => {
                    view! { <Parted parting=*parting is_gone=*is_gone /> }.into_any()
                }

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
fn Parted(parting: Parting, is_gone: bool) -> impl IntoView {
    view! {
        <p>{parting.words()}</p>
        {is_gone
            .then(|| {
                view! {
                    <p class="figures">
                        <NextAttempt />
                    </p>
                    <div class="banner-buttons">
                        <TryNow />
                    </div>
                }
            })}
    }
}

#[component]
fn NextAttempt() -> impl IntoView {
    let standing = expect_link().standing();
    let second = every_second();

    let until = move || match standing.get() {
        Standing::Waiting { until, .. } => Some(until),
        Standing::Connecting { .. } | Standing::Connected => None,
    };

    move || {
        second.track();
        Trouble::next_attempt(until(), uptime())
    }
}

#[component]
fn TryNow() -> impl IntoView {
    let link = expect_link();
    let standing = link.standing();

    let already_trying = move || {
        matches!(standing.get(), Standing::Connecting { .. })
            .then(|| Trouble::ALREADY_TRYING.to_owned())
    };

    view! {
        <Button
            label=Trouble::TRY_NOW
            icon=Icon::Restart
            refused=already_trying
            on_press=move |()| link.check_now()
        />
    }
}

#[component]
fn Away() -> impl IntoView {
    let link = expect_link();
    let standing = link.standing();

    let problem = move || match standing.get() {
        Standing::Connecting { after: problem } => problem,
        Standing::Waiting { problem, .. } => Some(problem),
        Standing::Connected => None,
    };
    let is_signed_out = Memo::new(move |_| problem() == Some(LinkError::SignInOver));
    let at_home = link.follow(Feed::Topic(Topic::Ways), |session| {
        let ways = session.ways();

        ways.page_at_home().filter(|_| ways.leads_away(&hostname()))
    });

    view! {
        <p class="figures">{move || problem().map(LinkError::sentence)} " " <NextAttempt /></p>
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
            <TryNow />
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
