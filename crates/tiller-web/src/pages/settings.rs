mod account;
mod checks;
mod desk;
mod notices;
mod presets;
mod theme_editor;
mod themes;
mod units;
mod users;

use leptos::prelude::*;
use tiller_client::Page;

pub use self::desk::{FormButtons, FormDesk};
use self::{
    account::AccountCard,
    checks::{ChecksCard, OwnTestsCard},
    notices::NoticesCard,
    presets::PresetsCard,
    themes::ThemesCard,
    units::UnitsCard,
    users::Users,
};
#[cfg(debug_assertions)]
pub use self::{
    checks::{CheckLine, OwnTestLine},
    notices::ReceiverLine,
    presets::{OfferedLine, PresetLine},
    theme_editor::ThemeSample,
    themes::ThemeList,
};
use crate::link::expect_link;

#[component]
pub fn Settings() -> impl IntoView {
    let link = expect_link();

    link.read_settings();
    link.read_receivers();
    link.look_for_presets_elsewhere();

    view! {
        <h1>{Page::Settings.title()}</h1>
        <div class="machine">
            <div class="machine-side">
                <AccountCard />
                <ThemesCard />
                <ChecksCard />
            </div>
            <div class="machine-side">
                <NoticesCard />
                <PresetsCard />
                <OwnTestsCard />
                <UnitsCard />
                <Users />
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests;
