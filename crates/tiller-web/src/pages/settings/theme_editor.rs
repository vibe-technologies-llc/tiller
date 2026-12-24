use leptos::prelude::*;
use tiller_client::{CodeInk, ThemeForm};
use tiller_theme::{HEIGHTS, LINES, Theme, Token};

use super::desk::{FormButtons, FormDesk};
use crate::parts::{choice::Choice, dialog::Dialog, text_field::TextField};

const STATES: [(&str, &str); 5] = [
    ("Good", "good"),
    ("Warning", "warning"),
    ("Danger", "danger"),
    ("Heater", "heat"),
    ("Fan", "cool"),
];

#[component]
pub fn ThemeEditor(desk: FormDesk<ThemeForm>) -> impl IntoView {
    let is_open = desk.is_open();
    let title = desk.read(ThemeForm::title);

    Effect::new(move |_| desk.close_once_kept());

    view! {
        <Show when=move || is_open.get()>
            <Dialog title=move || title.get().to_owned() on_close=move |()| desk.close()>
                <Fields desk />
            </Dialog>
        </Show>
    }
}

#[component]
fn Fields(desk: FormDesk<ThemeForm>) -> impl IntoView {
    let scheme = desk.read(|form| {
        ThemeForm::SCHEMES
            .iter()
            .position(|(scheme, _)| *scheme == form.scheme())
            .unwrap_or_default()
    });
    let preview = desk.read(|form| Some(form.preview().clone()));
    let faint = desk.read(ThemeForm::faint);

    let groups = ThemeForm::GROUPS
        .map(|(name, tokens)| {
            let fields = tokens
                .iter()
                .map(|token| view! { <ColourField desk token=*token /> })
                .collect_view();

            view! {
                <fieldset class="prices">
                    <legend>{name}</legend>
                    {fields}
                </fieldset>
            }
        })
        .collect_view();

    view! {
        <p>{ThemeForm::ABOUT}</p>
        <TextField
            label=ThemeForm::NAME
            value=desk.read(|form| form.name().to_owned())
            problem=desk.problem(ThemeForm::problem)
            on_type=move |text| desk.change(|form| form.type_name(text))
            on_enter=move |()| desk.save(ThemeForm::enter)
        />
        <Choice
            label=ThemeForm::SCHEME
            names=ThemeForm::SCHEMES.map(|(_, name)| name.to_owned()).to_vec()
            chosen=scheme
            on_choose=move |index: usize| {
                if let Some((scheme, _)) = ThemeForm::SCHEMES.get(index) {
                    desk.change(|form| form.choose_scheme(*scheme));
                }
            }
        />
        <ThemeSample theme=preview />
        <p class="theme-faint" aria-live="polite">
            {faint}
        </p>
        {groups}
        <FormButtons desk back=ThemeForm::BACK save=ThemeForm::SAVE enter=ThemeForm::enter />
    }
}

#[component]
fn ColourField(desk: FormDesk<ThemeForm>, token: Token) -> impl IntoView {
    let label = ThemeForm::label(token);
    let picker = format!("Pick the colour: {label}");
    let colour = desk.read(move |form| form.colour(token).to_string());

    view! {
        <div class="colour-field">
            <input
                type="color"
                aria-label=picker
                prop:value=colour
                on:input=move |event| {
                    desk.change(|form| form.type_colour(token, event_target_value(&event)));
                }
            />
            <TextField
                label
                value=desk.read(move |form| form.text(token).to_owned())
                problem=desk.read(move |form| form.colour_problem(token).map(str::to_owned))
                on_type=move |text| desk.change(|form| form.type_colour(token, text))
                on_enter=move |()| desk.save(ThemeForm::enter)
            />
        </div>
    }
}

#[component]
pub fn ThemeSample(#[prop(into)] theme: Signal<Option<Theme>>) -> impl IntoView {
    let states = STATES
        .map(|(name, token)| {
            view! { <span style=format!("color:var(--{token})")>{name}</span> }
        })
        .collect_view();
    let lines = (0..LINES)
        .map(|line| view! { <i style=format!("background:var(--line-{line})")></i> })
        .collect_view();
    let code = CodeInk::SAMPLES
        .map(|line| {
            let words = line
                .iter()
                .map(|(ink, words)| {
                    let variable = ink.css_variable();

                    view! { <span style=format!("color:var({variable})")>{*words}</span> }
                })
                .collect_view();

            view! { <code>{words}</code> }
        })
        .collect_view();
    let heights = [
        (0, "-0.100"),
        (HEIGHTS / 2, "0.000"),
        (HEIGHTS - 1, "+0.100"),
    ]
    .map(|(shade, height)| {
        view! {
            <span style=format!(
                "background:var(--height-{shade});color:var(--height-ink)",
            )>{height}</span>
        }
    })
    .collect_view();

    view! {
        <div
            class="theme-sample"
            role="img"
            aria-label="How it looks"
            style=move || theme.read().as_ref().map(Theme::css_variables)
        >
            <div class="theme-sample-card">
                <p>"Words" <span class="quiet">" and quiet words"</span></p>
                <p class="theme-sample-states">{states}</p>
                <p class="theme-sample-row">
                    <span class="button primary">"Press"</span>
                    <span class="button">"Plain"</span>
                    <span class="stop">"Stop"</span>
                </p>
                <p class="theme-sample-row theme-sample-heights">{heights}</p>
                <p class="theme-sample-row theme-sample-code">{code}</p>
                <p class="theme-sample-row theme-sample-lines">{lines}</p>
            </div>
        </div>
    }
}
