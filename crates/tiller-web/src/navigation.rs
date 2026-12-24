use leptos::prelude::*;
use tiller_client::{MachineNote, Page};

use crate::{
    link::{Feed, expect_link},
    parts::{
        icon::{Glyph, Icon},
        menu::{Menu, MenuDeed, MenuItem},
    },
    routes::{Route, Router},
};

#[component]
pub fn Navigation() -> impl IntoView {
    let router = expect_context::<Router>();
    let link = expect_link();
    let warned = link.follow(Feed::Printer, MachineNote::mark);

    let has_lights = link.follow(Feed::Lights, |session| Page::Lights.is_offered(session));
    let is_shown = move |page: Page| page != Page::Lights || has_lights.get() || router.is_at(page);

    link.read_lights();

    let links = Page::ALL.map(|page| {
        view! {
            <a
                class="nav-link"
                class:is-in-the-menu=!Page::MOST_USED.contains(&page)
                hidden=move || !is_shown(page)
                href=Route::path_to(page)
                aria-current=move || router.is_at(page).then_some("page")
            >
                <Glyph icon=Icon::from(page) />
                <span>{page.title()}</span>
                {(page == Page::Machine).then(|| view! { <Mark warned /> })}
            </a>
        }
    });

    let others = move || {
        Page::ALL
            .into_iter()
            .filter(|page| !Page::MOST_USED.contains(page))
            .filter(move |page| is_shown(*page))
    };
    let items = move || {
        others()
            .map(|page| MenuItem {
                label: page.title().to_owned(),
                icon: Some(page.into()),
                does: MenuDeed::Go(Route::path_to(page)),
                is_current: router.is_at(page),
                refused: None,
            })
            .collect::<Vec<_>>()
    };
    let is_in_the_menu = move || others().any(|page| router.is_at(page));

    view! {
        <nav class="navigation" aria-label="Pages">
            {links}
            <div class="nav-more" data-current=is_in_the_menu>
                <Menu label="More pages" class="nav-link" items>
                    <Glyph icon=Icon::More />
                    <span>"More"</span>
                    <Mark warned />
                </Menu>
            </div>
        </nav>
    }
}

#[component]
fn Mark(warned: Memo<Option<String>>) -> impl IntoView {
    move || {
        warned.get().map(|warned| {
            view! {
                <span class="nav-mark" aria-hidden="true"></span>
                <span class="unseen">{format!(", {warned}")}</span>
            }
        })
    }
}
