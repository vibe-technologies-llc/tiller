mod chart;
mod print;
mod temperatures;

use leptos::prelude::*;
use tiller_client::Page;

use self::{print::PrintCard, temperatures::TemperaturesCard};

#[component]
pub fn Dashboard() -> impl IntoView {
    view! {
        <h1>{Page::Dashboard.title()}</h1>
        <div class="dashboard">
            <PrintCard />
            <TemperaturesCard />
        </div>
    }
}

#[component]
fn OldTag(is_old: Memo<bool>) -> impl IntoView {
    view! {
        <span class="old-tag" role="status">
            {move || is_old.get().then_some("Not up to date")}
        </span>
    }
}

#[cfg(test)]
mod tests;
