use leptos::prelude::*;
use tiller_client::{Endstops, MachineDeed};

use crate::{
    browser::seconds_east,
    controls::ActionButton,
    link::{Feed, expect_link},
    parts::card::Card,
};

#[component]
pub fn EndstopsCard() -> impl IntoView {
    let asked = expect_link().follow(Feed::Printer, |session| Endstops::of(session, seconds_east));

    view! {
        <Card title=Endstops::TITLE>
            <EndstopList asked />
            <div class="cluster">
                <ActionButton action=MachineDeed::AskEndstops.action() />
            </div>
        </Card>
    }
}

#[component]
pub fn EndstopList(#[prop(into)] asked: Signal<Option<Endstops>>) -> impl IntoView {
    let rows = move || {
        asked.get().map(|asked| {
            let is_empty = asked.rows.is_empty();
            let rows = asked
                .rows
                .into_iter()
                .map(|row| {
                    view! {
                        <div>
                            <dt>{row.name}</dt>
                            <dd data-triggered=row.is_triggered>{row.state}</dd>
                        </div>
                    }
                })
                .collect_view();

            view! {
                <dl class="told endstops">{rows}</dl>
                {is_empty.then(|| view! { <p>{Endstops::NONE}</p> })}
                <p class="quiet">{asked.asked}</p>
            }
        })
    };

    view! {
        <p class="quiet">{Endstops::INVITATION}</p>
        <div class="endstops-asked" role="status">
            {rows}
        </div>
    }
}
