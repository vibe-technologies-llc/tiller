use leptos::{prelude::*, task::spawn_local};
use tiller_client::{
    Notice, ShownThemes, ThemeChoice, ThemeDeed, ThemeForm, ThemeRow, file_name_of_a_theme,
    take_in_a_theme,
};
use tiller_theme::Theme;
use web_sys::HtmlInputElement;

use super::{desk::FormDesk, theme_editor::ThemeEditor, units::why_nothing_is_kept};
use crate::{
    appearance::Appearance,
    browser::{read_a_small_file, save_as_a_file},
    controls::Controls,
    link::{Feed, Link, expect_link},
    parts::{
        button::Button,
        card::Card,
        choice::Choice,
        icon::{Glyph, Icon},
        menu::{Menu, MenuDeed, MenuItem},
        say_once::SayOnce,
    },
};

#[component]
pub fn ThemesCard() -> impl IntoView {
    let link = expect_link();
    let appearance = expect_context::<Appearance>();
    let controls = expect_context::<Controls>();
    let desk = FormDesk::<ThemeForm>::new(link);

    let shown = follow_the_themes(link, appearance);
    let chosen = Memo::new(move |_| {
        let choice = appearance.look.read().choice();

        ThemeChoice::ALL
            .iter()
            .position(|one| *one == choice)
            .unwrap_or_default()
    });
    let refused = Memo::new(move |_| shown.read().refused.clone());

    let carry_out = move |(row, deed): (ThemeRow, ThemeDeed)| match deed {
        ThemeDeed::Change => desk.open(|_| ThemeForm::of(&row)),
        ThemeDeed::Copy => desk.open(|session| ThemeForm::like(session, &row)),
        ThemeDeed::Export => export(link, &row.theme),

        ThemeDeed::Delete => {
            if let Some(deletion) = &row.deletion {
                controls.press(deletion, RwSignal::new(None));
            }
        }
    };

    view! {
        <Card title=ShownThemes::TITLE>
            <Choice
                label=ThemeChoice::LABEL
                names=ThemeChoice::ALL.map(|choice| choice.label().to_owned()).to_vec()
                chosen
                on_choose=move |index: usize| {
                    if let Some(choice) = ThemeChoice::ALL.get(index) {
                        appearance.choose(*choice);
                    }
                }
                is_segmented=true
            />
            <p class="quiet">{move || shown.read().words}</p>
            <SayOnce reason=refused>
                <ThemeList
                    rows=Signal::derive(move || shown.read().rows.clone())
                    refused
                    on_pick=move |row: ThemeRow| pick(link, appearance, controls, &row)
                    on_deed=carry_out
                />
            </SayOnce>
            <Import />
        </Card>
        <ThemeEditor desk />
    }
}

pub fn follow_the_themes(link: Link, appearance: Appearance) -> Memo<ShownThemes> {
    link.follow(Feed::Printer, move |session| {
        ShownThemes::of(
            Some(session),
            &appearance.look.read(),
            appearance.is_dark_around.get(),
        )
    })
}

pub fn pick(link: Link, appearance: Appearance, controls: Controls, row: &ThemeRow) {
    let mut look = appearance.look.get_untracked();

    if let Some(for_all) = look.pick(&row.id, &row.theme) {
        controls.press(&for_all, RwSignal::new(None));
        return;
    }

    link.read(|session| look.follow(session.settings()));
    appearance.show(look);
}

fn export(link: Link, theme: &Theme) {
    match theme.to_toml() {
        Ok(text) => save_as_a_file(&file_name_of_a_theme(&theme.name), &text),

        Err(problem) => link.tell(Notice {
            title: ShownThemes::not_saved(theme),
            words: problem.to_string(),
        }),
    }
}

pub fn take_in(link: Link, file: &str) {
    match link.read(|session| take_in_a_theme(session, file.as_bytes())) {
        Ok(deed) => {
            link.press(&deed.action());
        }

        Err(words) => link.tell(Notice {
            title: ShownThemes::NOT_IMPORTED.to_owned(),
            words,
        }),
    }
}

#[component]
fn Import() -> impl IntoView {
    let link = expect_link();
    let chooser = NodeRef::<leptos::html::Input>::new();
    let refused = why_nothing_is_kept(link);

    let take = move |event| {
        let input: HtmlInputElement = event_target(&event);
        let file = input.files().and_then(|files| files.item(0));

        input.set_value("");

        if let Some(file) = file {
            spawn_local(async move {
                let text = read_a_small_file(file, Theme::LARGEST_FILE).await;

                take_in(link, &text.unwrap_or_default());
            });
        }
    };

    view! {
        <div class="cluster">
            <Button
                label=ShownThemes::IMPORT
                icon=Icon::Upload
                refused
                on_press=move |()| {
                    if let Some(chooser) = chooser.get_untracked() {
                        chooser.click();
                    }
                }
            />
            <input
                type="file"
                accept=".toml"
                hidden
                aria-hidden="true"
                tabindex="-1"
                node_ref=chooser
                on:change=take
            />
        </div>
    }
}

#[component]
pub fn ThemeList(
    #[prop(into)] rows: Signal<Vec<ThemeRow>>,
    #[prop(into)] refused: Signal<Option<String>>,
    #[prop(into)] on_pick: Callback<ThemeRow>,
    #[prop(into)] on_deed: Callback<(ThemeRow, ThemeDeed)>,
) -> impl IntoView {
    let ids = Memo::new(move |_| {
        rows.read()
            .iter()
            .map(|row| row.id.clone())
            .collect::<Vec<_>>()
    });

    view! {
        <ul class="themes" aria-label=ShownThemes::TITLE>
            <For each=move || ids.get() key=Clone::clone let(id)>
                <ThemeLine
                    row=Memo::new(move |_| rows.read().iter().find(|row| row.id == id).cloned())
                    refused
                    on_pick
                    on_deed
                />
            </For>
        </ul>
    }
}

#[component]
fn ThemeLine(
    row: Memo<Option<ThemeRow>>,
    refused: Signal<Option<String>>,
    on_pick: Callback<ThemeRow>,
    on_deed: Callback<(ThemeRow, ThemeDeed)>,
) -> impl IntoView {
    let is_picked = Memo::new(move |_| row.read().as_ref().is_some_and(|row| row.is_picked));
    let spoken = move || row.read().as_ref().map(ThemeRow::spoken);
    let name = move || row.read().as_ref().map(|row| row.name.clone());
    let more = move || row.read().as_ref().map_or_default(ThemeRow::deeds_label);
    let deeds = Memo::new(move |_| row.read().as_ref().map_or_default(ThemeRow::deeds));

    let swatch = move || {
        row.read().as_ref().map(|row| {
            row.swatch()
                .map(|colour| view! { <i style=format!("background:{colour}")></i> })
                .to_vec()
        })
    };
    let faint = move || {
        row.read()
            .as_ref()?
            .faint
            .map(|faint| view! { <span class="theme-faint">{faint}</span> })
    };

    view! {
        <li class="theme-row">
            <button
                type="button"
                class="theme-pick"
                aria-label=spoken
                aria-pressed=move || if is_picked.get() { "true" } else { "false" }
                aria-disabled=move || refused.read().is_some().then_some("true")
                on:click=move |_| {
                    if refused.read_untracked().is_none() && let Some(row) = row.get_untracked() {
                        on_pick.run(row);
                    }
                }
            >
                <span class="theme-swatch" aria-hidden="true">
                    {swatch}
                </span>
                <span class="machine-row-text">
                    <span class="machine-row-name">{name}</span>
                    <span class="row-words">
                        {move || row.read().as_ref().map(|row| row.words.clone())}
                    </span>
                    {faint}
                </span>
                <Show when=move || is_picked.get()>
                    <Glyph icon=Icon::Check />
                </Show>
            </button>
            <Menu
                label=Signal::derive(more)
                class="icon-button"
                items=Signal::derive(move || items_of(&deeds.read()))
                on_choose=move |index: usize| {
                    let deed = deeds.read_untracked().get(index).copied();

                    if let Some(chosen) = row.get_untracked().zip(deed) {
                        on_deed.run(chosen);
                    }
                }
            >
                <Glyph icon=Icon::Deeds />
                <span class="unseen">{more}</span>
            </Menu>
        </li>
    }
}

fn items_of(deeds: &[ThemeDeed]) -> Vec<MenuItem> {
    deeds
        .iter()
        .enumerate()
        .map(|(index, deed)| MenuItem {
            label: deed.label().to_owned(),
            icon: Some(deed.icon()),
            does: MenuDeed::Choose(index),
            is_current: false,
            refused: None,
        })
        .collect()
}
