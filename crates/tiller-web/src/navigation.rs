use leptos::prelude::*;
use tiller_client::{MachineNote, Page};

use crate::{
    in_hand::{InHand, Target},
    link::{Feed, expect_link},
    parts::{
        fresh_id,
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
    let is_shown = move |page: Page| is_listed(router, has_lights, page);

    link.read_lights();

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
            <PageGroups warned has_lights />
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

fn is_listed(router: Router, has_lights: Memo<bool>, page: Page) -> bool {
    page != Page::Lights || has_lights.get() || router.is_at(page)
}

#[component]
fn PageGroups(warned: Memo<Option<String>>, has_lights: Memo<bool>) -> impl IntoView {
    let router = expect_context::<Router>();
    let in_hand = expect_context::<InHand>();
    let is_shown = move |page: Page| is_listed(router, has_lights, page);

    Page::GROUPS
        .map(|(name, pages)| {
            let heading_id = fresh_id("group");
            let labelled_by = heading_id.clone();

            let links = pages
                .iter()
                .map(|&page| {
                    let takes = matches!(page, Page::Queue | Page::Files);
                    let target = Target::Link(page);

                    view! {
                        <a
                            class="nav-link"
                            class:is-in-the-menu=!Page::MOST_USED.contains(&page)
                            hidden=move || !is_shown(page)
                            href=Route::path_to(page)
                            data-link=takes.then(|| page.slug())
                            data-drop=move || takes.then(|| in_hand.mark(&target)).flatten()
                            aria-current=move || router.is_at(page).then_some("page")
                        >
                            <Glyph icon=Icon::from(page) />
                            <span>{page.title()}</span>
                            {(page == Page::Machine).then(|| view! { <Mark warned /> })}
                        </a>
                    }
                })
                .collect_view();

            view! {
                <div
                    class="nav-group"
                    role="group"
                    aria-labelledby=labelled_by
                    hidden=move || !has_a_page(pages, is_shown)
                >
                    <span class="nav-heading" id=heading_id>
                        {name}
                    </span>
                    {links}
                </div>
            }
        })
        .collect_view()
}

fn has_a_page(pages: &[Page], is_shown: impl Fn(Page) -> bool) -> bool {
    pages.iter().any(|&page| is_shown(page))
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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::bench::Bench;

    fn drawn() -> String {
        let bench = Bench::with(json!({}));
        let _it_may_be_there_already = any_spawner::Executor::init_futures_executor();

        provide_context(bench.link);
        provide_context(Router::that_stays_at_home());
        provide_context(InHand::new(bench.link));

        let warned = Memo::new(|_| None);
        let has_lights = Memo::new(|_| false);

        view! { <PageGroups warned has_lights /> }.to_html()
    }

    #[test]
    fn the_pages_stand_in_four_named_groups_that_a_screen_reader_is_told() {
        let html = drawn();
        let groups = html
            .split("<div role=\"group\"")
            .skip(1)
            .collect::<Vec<_>>();

        assert_eq!(groups.len(), Page::GROUPS.len(), "{html}");

        for (group, (name, pages)) in groups.into_iter().zip(Page::GROUPS) {
            let id = group
                .split_once("aria-labelledby=\"")
                .and_then(|(_, rest)| rest.split_once('"'))
                .map(|(id, _)| id)
                .unwrap();

            let heading = format!("id=\"{id}\" class=\"nav-heading\">{name}<");

            assert!(group.contains(&heading), "{group}");

            for page in pages {
                assert!(
                    group.contains(&format!("<span>{}<", page.title())),
                    "{name}: {group}"
                );
            }
        }
    }

    #[test]
    fn a_group_without_a_page_to_show_is_not_drawn() {
        let without_the_watching =
            |page: Page| !matches!(page, Page::Cameras | Page::Timelapse | Page::Lights);
        let shown = Page::GROUPS
            .iter()
            .filter(|(_, pages)| has_a_page(pages, without_the_watching))
            .map(|(name, _)| *name)
            .collect::<Vec<_>>();

        assert_eq!(shown, ["Print", "Tools", "Printer"]);
    }
}
