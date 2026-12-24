use leptos::prelude::*;
use tiller_client::{OfferedPreset, Preset, PresetForm, PresetRow};

use super::{
    desk::{FormButtons, FormDesk},
    units::why_nothing_is_kept,
};
use crate::{
    controls::{ActionButton, Controls},
    link::{Feed, Link, expect_link},
    pages::dashboard::follow_the_presets,
    parts::{
        button::{Button, IconButton},
        card::Card,
        dialog::Dialog,
        icon::Icon,
        text_field::TextField,
    },
};

#[component]
pub fn PresetsCard() -> impl IntoView {
    let link = expect_link();
    let controls = expect_context::<Controls>();
    let desk = FormDesk::<PresetForm>::new(link);
    let rows = follow_the_presets(link);
    let refused = link.follow(Feed::Printer, PresetForm::why_not);
    let unkept = why_nothing_is_kept(link);
    let nothing = link.follow(Feed::Printer, Preset::words_for_none);
    let is_empty = Memo::new(move |_| rows.read().is_empty());
    let is_open = desk.is_open();
    let title = desk.read(PresetForm::title);

    Effect::new(move |_| desk.close_once_kept());

    let shown = move |row: PresetRow| {
        let (id, preset, deletion) = (row.id.clone(), row.preset.clone(), row.deletion.clone());

        view! {
            <PresetLine
                row
                refused=unkept
                on_edit=move |()| desk.open(|session| PresetForm::of(session, &id, &preset))
                on_delete=move |()| controls.press(&deletion, RwSignal::new(None))
            />
        }
    };

    view! {
        <Card title=Preset::TITLE>
            <p class="quiet">{Preset::ABOUT}</p>
            <Show
                when=move || !is_empty.get()
                fallback=move || view! { <p>{move || nothing.get()}</p> }
            >
                <ul class="machine-rows">
                    <For each=move || rows.get() key=|row| format!("{row:?}") children=shown />
                </ul>
            </Show>
            <div class="cluster">
                <Button
                    label=PresetForm::NEW
                    icon=Icon::Plus
                    refused
                    on_press=move |()| desk.open(PresetForm::new)
                />
            </div>
            <OfferedPresets />
        </Card>
        <Show when=move || is_open.get()>
            <Dialog title=move || title.get().to_owned() on_close=move |()| desk.close()>
                <Fields desk />
            </Dialog>
        </Show>
    }
}

#[component]
pub fn PresetLine(
    row: PresetRow,
    #[prop(optional, into)] refused: Signal<Option<String>>,
    #[prop(into)] on_edit: Callback<()>,
    #[prop(into)] on_delete: Callback<()>,
) -> impl IntoView {
    let edit = format!("Change {}", row.name);
    let delete = format!("Delete {}", row.name);

    view! {
        <li>
            <span class="machine-row-text">
                <span class="machine-row-name">{row.name}</span>
                <span class="row-words number">{row.words}</span>
            </span>
            <span class="machine-row-deeds">
                <IconButton label=edit icon=Icon::Pencil refused on_press=on_edit />
                <IconButton label=delete icon=Icon::Bin refused on_press=on_delete />
            </span>
        </li>
    }
}

pub fn follow_what_is_offered(link: Link) -> Memo<Vec<OfferedPreset>> {
    link.follow(Feed::Printer, OfferedPreset::all)
}

#[component]
fn OfferedPresets() -> impl IntoView {
    let offered = follow_what_is_offered(expect_link());
    let is_there = Memo::new(move |_| !offered.read().is_empty());

    let all = move || {
        OfferedPreset::take_all(&offered.read()).map(|action| {
            view! {
                <div class="cluster">
                    <ActionButton action label=Signal::stored(OfferedPreset::TAKE_ALL.to_owned()) />
                </div>
            }
        })
    };

    view! {
        <Show when=move || is_there.get()>
            <h3>{OfferedPreset::TITLE}</h3>
            <ul class="machine-rows">
                <For each=move || offered.get() key=|one| format!("{one:?}") let(offered)>
                    <OfferedLine offered />
                </For>
            </ul>
            {all}
        </Show>
    }
}

#[component]
pub fn OfferedLine(offered: OfferedPreset) -> impl IntoView {
    let spoken = format!("Take {} over from {}", offered.name, offered.from);

    view! {
        <li>
            <span class="machine-row-text">
                <span class="machine-row-name">
                    {format!("{}, {}", offered.name, offered.from)}
                </span>
                <span class="row-words number">{offered.words}</span>
                {offered.note.map(|note| view! { <span class="row-words">{note}</span> })}
            </span>
            <span class="machine-row-deeds">
                <ActionButton
                    action=offered.press
                    label=Signal::stored(OfferedPreset::TAKE.to_owned())
                    spoken=Some(spoken)
                />
            </span>
        </li>
    }
}

#[component]
fn Fields(desk: FormDesk<PresetForm>) -> impl IntoView {
    let heaters = desk.form.with_untracked(|form| {
        form.as_ref()
            .map_or_default(|form| form.heaters().map(str::to_owned).collect::<Vec<_>>())
    });
    let unit = desk.read(PresetForm::unit).get_untracked();

    let targets = heaters
        .into_iter()
        .enumerate()
        .map(|(index, name)| {
            view! {
                <TextField
                    label=format!("{name}, {unit}")
                    placeholder=PresetForm::LEFT_ALONE
                    value=desk.read(move |form| form.target(index).to_owned())
                    problem=desk.read(move |form| form.target_problem(index))
                    on_type=move |text| desk.change(|form| form.type_target(index, text))
                    on_enter=move |()| desk.save(PresetForm::enter)
                    is_number=true
                />
            }
        })
        .collect_view();

    view! {
        <p>{PresetForm::ABOUT}</p>
        <TextField
            label=PresetForm::NAME
            placeholder=PresetForm::NAME_EXAMPLE
            value=desk.read(|form| form.name().to_owned())
            problem=desk.problem(PresetForm::problem)
            on_type=move |text| desk.change(|form| form.type_name(text))
            on_enter=move |()| desk.save(PresetForm::enter)
        />
        <div class="prices">{targets}</div>
        <FormButtons
            desk
            back=PresetForm::BACK
            save=PresetForm::SAVE
            enter=PresetForm::enter
        />
    }
}
