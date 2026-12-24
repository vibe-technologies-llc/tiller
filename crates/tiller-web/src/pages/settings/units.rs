use leptos::prelude::*;
use tiller_client::{Clock, Degrees, FirstDay, SettingsDeed, UnitChoice, Units};

use crate::{
    link::{Feed, Link, expect_link},
    parts::{card::Card, choice::Choice},
};

#[component]
pub fn UnitsCard() -> impl IntoView {
    let link = expect_link();
    let refused = why_nothing_is_kept(link);

    view! {
        <Card title=UnitChoice::TITLE>
            <p class="quiet">{UnitChoice::ABOUT}</p>
            <p class="field-problem">{refused}</p>
            <div class="units">
            <OneOf
                label=UnitChoice::DEGREES
                all=&Degrees::ALL
                name=Degrees::label
                now=|units| units.degrees
                choice=UnitChoice::Degrees
                refused
            />
            <OneOf
                label=UnitChoice::CLOCK
                all=&Clock::ALL
                name=Clock::label
                now=|units| units.clock
                choice=UnitChoice::Clock
                refused
            />
            <OneOf
                label=UnitChoice::WEEK
                all=&FirstDay::ALL
                name=FirstDay::label
                now=|units| units.week
                choice=UnitChoice::Week
                refused
            />
            </div>
        </Card>
    }
}

pub fn why_nothing_is_kept(link: Link) -> Memo<Option<String>> {
    link.follow(Feed::Printer, |session| {
        let reason = session.refuses_new_settings();

        reason.map(|reason| reason.to_string())
    })
}

#[component]
fn OneOf<T: Copy + PartialEq + Send + Sync + 'static>(
    label: &'static str,
    all: &'static [T],
    name: fn(T) -> &'static str,
    now: fn(Units) -> T,
    choice: fn(T) -> UnitChoice,
    refused: Memo<Option<String>>,
) -> impl IntoView {
    let link = expect_link();
    let units = link.units();

    let chosen = Memo::new(move |_| {
        let now = now(units.get());

        all.iter().position(|one| *one == now).unwrap_or_default()
    });
    let choose = move |index: usize| {
        if let Some(one) = all.get(index) {
            link.press(&SettingsDeed::Measure(choice(*one)).action());
        }
    };

    view! {
        <Choice
            label
            names=all.iter().map(|one| name(*one).to_owned()).collect()
            chosen
            refused
            on_choose=choose
        />
    }
}
